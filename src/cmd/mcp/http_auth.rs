//! Bearer gate for Streamable HTTP.
//!
//! The layer is installed only when a token is configured. Loopback with no
//! token still starts. TLS is not a substitute for the token.

use crate::exit::InvalidInputError;

/// Flag wins. `from_env` is ignored when `flag` is `Some`, including when the
/// flag value is later rejected as empty.
#[cfg(feature = "mcp-http")]
pub(crate) fn resolve_bearer_token(
    flag: Option<String>,
    from_env: Option<std::ffi::OsString>,
) -> Result<Option<String>, InvalidInputError> {
    let raw = if let Some(flag) = flag {
        flag
    } else if let Some(os) = from_env {
        os.into_string().map_err(|_| InvalidInputError {
            msg: "PATCHLOOM_MCP_BEARER_TOKEN is not valid UTF-8".to_string(),
        })?
    } else {
        return Ok(None);
    };
    normalize_bearer_token(raw).map(Some)
}

/// Empty or all-whitespace is `invalid_input`, not "no token".
#[cfg(feature = "mcp-http")]
pub(crate) fn normalize_bearer_token(raw: String) -> Result<String, InvalidInputError> {
    let token = raw.trim();
    if token.is_empty() {
        return Err(InvalidInputError {
            msg: "bearer token is empty or whitespace".to_string(),
        });
    }
    Ok(token.to_string())
}

/// SHA-256 of the token. Callers compare the 32 bytes, not the secret.
#[cfg(feature = "mcp-http")]
pub(crate) fn bearer_digest(token: &str) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(token.as_bytes());
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

/// True when `presented` hashes to `expected`.
///
/// XOR the 32 digest bytes. Do not compare the token or the digest with `==`.
#[cfg(feature = "mcp-http")]
fn bearer_matches(presented: &str, expected: &[u8; 32]) -> bool {
    let got = bearer_digest(presented);
    let mut diff: u8 = 0;
    for (left, right) in got.iter().zip(expected.iter()) {
        diff |= left ^ right;
    }
    diff == 0
}

/// `Authorization` credential after a `Bearer` scheme, or `None` when the
/// header is not a bearer token.
#[cfg(feature = "mcp-http")]
fn presented_bearer(value: &str) -> Option<String> {
    let value = value.trim();
    let (scheme, rest) = value.split_once(char::is_whitespace)?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let token = rest.trim();
    if token.is_empty() {
        return None;
    }
    Some(token.to_string())
}

#[cfg(feature = "mcp-http")]
enum BearerGate {
    Missing,
    Invalid,
    Allow,
}

#[cfg(feature = "mcp-http")]
fn bearer_gate(headers: &axum::http::HeaderMap, expected: &[u8; 32]) -> BearerGate {
    let Some(value) = headers.get(axum::http::header::AUTHORIZATION) else {
        return BearerGate::Missing;
    };
    let Ok(value) = value.to_str() else {
        return BearerGate::Invalid;
    };
    let Some(presented) = presented_bearer(value) else {
        return BearerGate::Invalid;
    };
    if bearer_matches(&presented, expected) {
        BearerGate::Allow
    } else {
        BearerGate::Invalid
    }
}

#[cfg(feature = "mcp-http")]
fn unauthorized(invalid_token: bool) -> axum::response::Response {
    let challenge = if invalid_token {
        axum::http::HeaderValue::from_static("Bearer realm=\"patchloom\", error=\"invalid_token\"")
    } else {
        axum::http::HeaderValue::from_static("Bearer realm=\"patchloom\"")
    };
    let mut response = axum::response::Response::new(axum::body::Body::from("Unauthorized\n"));
    *response.status_mut() = axum::http::StatusCode::UNAUTHORIZED;
    let headers = response.headers_mut();
    headers.insert(
        axum::http::header::CONTENT_TYPE,
        axum::http::HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    headers.insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    headers.insert(axum::http::header::WWW_AUTHENTICATE, challenge);
    response
}

#[cfg(feature = "mcp-http")]
async fn require_bearer(
    axum::extract::State(expected): axum::extract::State<[u8; 32]>,
    request: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    match bearer_gate(request.headers(), &expected) {
        BearerGate::Allow => next.run(request).await,
        BearerGate::Missing => unauthorized(false),
        BearerGate::Invalid => unauthorized(true),
    }
}

/// Install the bearer layer when `token` is set. No token leaves the router
/// unchanged so loopback without a token still serves. `allow_unauthenticated`
/// is not an input: a configured token stays required.
#[cfg(feature = "mcp-http")]
pub(crate) fn apply_bearer_layer(router: axum::Router, token: Option<&str>) -> axum::Router {
    let Some(token) = token else {
        return router;
    };
    let expected = bearer_digest(token);
    router.layer(axum::middleware::from_fn_with_state(
        expected,
        require_bearer,
    ))
}

#[cfg(all(test, feature = "mcp-http"))]
#[path = "http_auth_tests.rs"]
mod tests;
