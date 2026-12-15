use super::super::transport::assemble_mcp_http_router;

struct Running {
    addr: std::net::SocketAddr,
    _dir: tempfile::TempDir,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn start(token: Option<&str>) -> Running {
    let dir = tempfile::TempDir::new().expect("tempdir");
    let app = assemble_mcp_http_router(
        dir.path().to_path_buf(),
        None,
        tokio_util::sync::CancellationToken::new(),
        "127.0.0.1",
        &[],
        token,
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("local addr");
    let task = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    tokio::task::yield_now().await;
    Running {
        addr,
        _dir: dir,
        task,
    }
}

fn get_mcp(host: &str, authorization: Option<&str>) -> String {
    let mut req = format!("GET /mcp HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n");
    if let Some(authorization) = authorization {
        req.push_str("Authorization: ");
        req.push_str(authorization);
        req.push_str("\r\n");
    }
    req.push_str("\r\n");
    req
}

async fn exchange(addr: std::net::SocketAddr, request: &str) -> Vec<u8> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut stream = tokio::net::TcpStream::connect(addr).await.expect("connect");
    stream.write_all(request.as_bytes()).await.expect("write");
    let mut buf = Vec::new();
    let _ = tokio::time::timeout(
        std::time::Duration::from_secs(3),
        stream.read_to_end(&mut buf),
    )
    .await;
    buf
}

fn split_http(raw: &[u8]) -> (String, Vec<u8>) {
    match raw.windows(4).position(|w| w == b"\r\n\r\n") {
        Some(i) => (
            String::from_utf8_lossy(&raw[..i]).into_owned(),
            raw[i + 4..].to_vec(),
        ),
        None => (String::from_utf8_lossy(raw).into_owned(), Vec::new()),
    }
}

fn header_value<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    for line in head.lines() {
        let line = line.trim_end_matches('\r');
        if let Some((key, value)) = line.split_once(':')
            && key.eq_ignore_ascii_case(name)
        {
            return Some(value.trim());
        }
    }
    None
}

#[tokio::test]
async fn mcp_http_rejects_a_request_without_the_bearer() {
    let token = "test-bearer-token";
    let running = start(Some(token)).await;
    let raw = exchange(running.addr, &get_mcp("127.0.0.1", None)).await;
    let (head, body) = split_http(&raw);
    assert!(
        head.starts_with("HTTP/1.1 401"),
        "missing bearer must be 401, got {head}\nbody {body:?}"
    );
    assert_eq!(body, b"Unauthorized\n");
    assert_eq!(body.len(), 13);
    assert_eq!(
        header_value(&head, "content-type"),
        Some("text/plain; charset=utf-8")
    );
    assert_eq!(header_value(&head, "cache-control"), Some("no-store"));
    let www = header_value(&head, "www-authenticate").unwrap_or("");
    assert_eq!(www, "Bearer realm=\"patchloom\"");
    assert!(
        !www.contains("invalid_token"),
        "missing token must not set error=invalid_token: {www}"
    );
    assert!(
        !raw.windows(token.len()).any(|w| w == token.as_bytes()),
        "401 body must not contain the token"
    );
}

#[tokio::test]
async fn mcp_http_rejects_a_wrong_bearer() {
    let token = "test-bearer-token";
    let running = start(Some(token)).await;
    let raw = exchange(
        running.addr,
        &get_mcp("127.0.0.1", Some("Bearer wrong-token-value")),
    )
    .await;
    let (head, body) = split_http(&raw);
    assert!(
        head.starts_with("HTTP/1.1 401"),
        "wrong bearer must be 401, got {head}"
    );
    assert_eq!(body, b"Unauthorized\n");
    let www = header_value(&head, "www-authenticate").unwrap_or("");
    assert_eq!(www, "Bearer realm=\"patchloom\", error=\"invalid_token\"");
    assert!(
        !raw.windows(token.len()).any(|w| w == token.as_bytes()),
        "401 must not echo the configured token"
    );
    assert!(
        !raw.windows(b"wrong-token-value".len())
            .any(|w| w == b"wrong-token-value"),
        "401 must not echo the presented token"
    );
}

#[tokio::test]
async fn mcp_http_bearer_reaches_accept_check() {
    let running = start(Some("test-bearer-token")).await;
    let raw = exchange(
        running.addr,
        &get_mcp("127.0.0.1", Some("Bearer test-bearer-token")),
    )
    .await;
    let (head, body) = split_http(&raw);
    assert!(
        head.starts_with("HTTP/1.1 406"),
        "right bearer must reach the Accept check, got {head} body {body:?}"
    );
    let text = String::from_utf8_lossy(&body);
    assert!(
        text.contains("text/event-stream"),
        "406 must be the MCP Accept check: {text}"
    );
}

#[tokio::test]
async fn mcp_http_bearer_bad_host_is_403() {
    let running = start(Some("test-bearer-token")).await;
    let raw = exchange(
        running.addr,
        &get_mcp("evil.example", Some("Bearer test-bearer-token")),
    )
    .await;
    let (head, _) = split_http(&raw);
    assert!(
        head.starts_with("HTTP/1.1 403"),
        "bad Host with a valid bearer must stay 403, got {head}"
    );
}

#[tokio::test]
async fn mcp_http_without_token_still_reaches_handler() {
    let running = start(None).await;
    let raw = exchange(running.addr, &get_mcp("127.0.0.1", None)).await;
    let (head, _) = split_http(&raw);
    assert!(
        head.starts_with("HTTP/1.1 406"),
        "no configured token must not add a bearer layer, got {head}"
    );
}

#[test]
fn bearer_token_trim_matches_header_credential() {
    let stored = super::resolve_bearer_token(Some(" secret \n".to_string()), None)
        .unwrap()
        .unwrap();
    assert_eq!(stored, "secret");
    assert!(super::bearer_matches(
        "secret",
        &super::bearer_digest(&stored)
    ));
}

#[test]
fn empty_bearer_is_invalid_input() {
    for raw in ["", "   ", "\t"] {
        let err = super::resolve_bearer_token(Some(raw.to_string()), None).unwrap_err();
        assert!(err.msg.contains("empty or whitespace"), "{}", err.msg);
        let wrapped = anyhow::Error::new(err);
        assert_eq!(
            crate::fallback::error_kind_str(&wrapped),
            Some("invalid_input")
        );
    }
}

#[test]
fn absent_bearer_is_no_token() {
    let got = super::resolve_bearer_token(None, None).unwrap();
    assert!(got.is_none());
}

#[test]
fn flag_wins_over_env_value() {
    let got = super::resolve_bearer_token(
        Some("flag-token".to_string()),
        Some(std::ffi::OsString::from("env-token")),
    )
    .unwrap();
    assert_eq!(got.as_deref(), Some("flag-token"));
}

#[test]
fn env_token_used_when_flag_absent() {
    let got =
        super::resolve_bearer_token(None, Some(std::ffi::OsString::from("env-token"))).unwrap();
    assert_eq!(got.as_deref(), Some("env-token"));
}

#[cfg(windows)]
#[test]
fn env_non_utf8_is_invalid_input() {
    use std::os::windows::ffi::OsStringExt;
    let os = std::ffi::OsString::from_wide(&[0xD800]);
    let err = super::resolve_bearer_token(None, Some(os)).unwrap_err();
    let wrapped = anyhow::Error::new(err);
    assert_eq!(
        crate::fallback::error_kind_str(&wrapped),
        Some("invalid_input")
    );
}

#[cfg(unix)]
#[test]
fn env_non_utf8_is_invalid_input() {
    use std::os::unix::ffi::OsStringExt;
    let os = std::ffi::OsString::from_vec(vec![0xff]);
    let err = super::resolve_bearer_token(None, Some(os)).unwrap_err();
    let wrapped = anyhow::Error::new(err);
    assert_eq!(
        crate::fallback::error_kind_str(&wrapped),
        Some("invalid_input")
    );
}

#[cfg(windows)]
#[test]
fn flag_ignores_non_utf8_env() {
    use std::os::windows::ffi::OsStringExt;
    let os = std::ffi::OsString::from_wide(&[0xD800]);
    let got = super::resolve_bearer_token(Some("flag-token".to_string()), Some(os)).unwrap();
    assert_eq!(got.as_deref(), Some("flag-token"));
}

#[cfg(unix)]
#[test]
fn flag_ignores_non_utf8_env() {
    use std::os::unix::ffi::OsStringExt;
    let os = std::ffi::OsString::from_vec(vec![0xff]);
    let got = super::resolve_bearer_token(Some("flag-token".to_string()), Some(os)).unwrap();
    assert_eq!(got.as_deref(), Some("flag-token"));
}

#[test]
fn bearer_env_is_read_only_in_http_dispatch() {
    let dispatch = include_str!("../mod.rs");
    let mcp_mod = include_str!("mod.rs");
    let transport = include_str!("transport.rs");
    let auth = include_str!("http_auth.rs");
    assert!(
        mcp_mod.contains(
            "pub(crate) use transport::{McpHttpListen, resolve_bearer_token, run_mcp_http_server}"
        ),
        "resolve_bearer_token must be re-exported next to McpHttpListen"
    );
    assert!(
        !transport.contains("PATCHLOOM_MCP_BEARER_TOKEN"),
        "run_mcp_http_server must not read the bearer env"
    );
    assert!(
        !transport.contains("var_os"),
        "transport must not call var_os"
    );
    let start = dispatch.find("if http {").expect("http branch");
    let rest = &dispatch[start..];
    let end = rest.find("mcp::run_mcp_server").expect("stdio arm");
    let arm = &rest[..end];
    assert!(
        arm.contains("std::env::var_os(\"PATCHLOOM_MCP_BEARER_TOKEN\")"),
        "HTTP dispatch must read the bearer env with var_os"
    );
    assert!(
        arm.contains("resolve_bearer_token(Some(flag), None)"),
        "the flag must not pass the env into resolve_bearer_token"
    );
    let ret = arm
        .find("return mcp::run_mcp_http_server(")
        .expect("return");
    let tail = &arm[ret..];
    let semi = tail.find(';').expect("semicolon");
    assert!(
        !tail[..semi].contains('?'),
        "run_mcp_http_server must be returned without ?"
    );
    let server = transport
        .find("pub(crate) fn run_mcp_http_server")
        .expect("run_mcp_http_server");
    let server_rest = &transport[server..];
    let server_end = server_rest
        .find("pub(crate) fn run_mcp_server")
        .expect("run_mcp_server");
    let server_body = &server_rest[..server_end];
    let norm = server_body
        .find("normalize_bearer_token")
        .expect("normalize");
    let check = server_body
        .find("check_unauthenticated_http_bind(")
        .expect("check");
    let assemble = server_body
        .find("assemble_mcp_http_router(")
        .expect("assemble");
    assert!(
        norm < check && check < assemble,
        "blank tokens are invalid_input before the bind check"
    );
    assert!(
        server_body.contains("bearer_token.as_deref()"),
        "a token must be passed into the non-loopback check"
    );
    let tls = server_body.find("tls_cert").expect("tls");
    assert!(
        check < tls,
        "TLS must not be consulted before the unauthenticated bind check"
    );
    assert!(
        auth.contains("Sha256::digest(token.as_bytes())"),
        "bearer_digest must hash the token bytes"
    );
    assert!(
        auth.contains("diff == 0"),
        "digest compare must use an accumulator"
    );
    assert!(!auth.contains("sha256_hex"));
    assert!(!auth.contains("token =="));
    assert!(!auth.contains("== token"));
    assert!(!auth.contains("digest =="));
    assert!(!auth.contains("subtle"));
    let layer = auth.find("fn apply_bearer_layer").expect("layer");
    let layer_body = &auth[layer..];
    let layer_end = layer_body.find("\n#[cfg").unwrap_or(layer_body.len());
    assert!(
        !layer_body[..layer_end].contains("allow_unauthenticated"),
        "allow-unauthenticated must not remove the bearer layer"
    );
}
