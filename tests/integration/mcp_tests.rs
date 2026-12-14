use super::*;

#[test]
fn test_mcp_setup_host_mcp_json_keys() {
    let doc = fs::read_to_string(repo_root().join("docs/getting-started/mcp-setup.md")).unwrap();
    let samples = [
        (
            "### VS Code (.vscode/mcp.json)",
            "### Cursor (.cursor/mcp.json)",
            "servers",
            "mcpServers",
        ),
        (
            "### Cursor (.cursor/mcp.json)",
            "### Generic stdio MCP",
            "mcpServers",
            "servers",
        ),
        (
            "#### Cursor (",
            "#### Claude Desktop",
            "mcpServers",
            "servers",
        ),
    ];
    for (start, end, required, forbidden) in samples {
        let at = doc
            .find(start)
            .unwrap_or_else(|| panic!("missing start heading: {start}"));
        let rest = &doc[at..];
        let end_at = rest
            .find(end)
            .unwrap_or_else(|| panic!("missing end heading {end} after {start}"));
        let slice = &rest[..end_at];
        assert!(
            slice.contains("```json\n"),
            "json fence missing between {start} and {end}"
        );
        let body = super::extract_markdown_code_block_after(slice, start, "json");
        let value: serde_json::Value = serde_json::from_str(&body)
            .unwrap_or_else(|err| panic!("invalid json between {start} and {end}: {err}"));
        let obj = value
            .as_object()
            .unwrap_or_else(|| panic!("sample between {start} and {end} is not an object"));
        assert_eq!(obj.len(), 1, "one top-level key between {start} and {end}");
        assert!(obj.contains_key(required), "{start} must use {required}");
        assert!(
            !obj.contains_key(forbidden),
            "{start} must not use {forbidden}"
        );
        let server = obj
            .get(required)
            .and_then(|entry| entry.get("patchloom"))
            .unwrap_or_else(|| panic!("{start} missing patchloom under {required}"));
        assert_eq!(
            server.get("command").and_then(|v| v.as_str()),
            Some("patchloom")
        );
        assert_eq!(
            server
                .get("args")
                .and_then(|args| args.get(0))
                .and_then(|arg| arg.as_str()),
            Some("mcp-server")
        );
        assert_eq!(
            server
                .pointer("/env/PATCHLOOM_MCP_SURFACE")
                .and_then(|v| v.as_str()),
            Some("core")
        );
    }
}

#[test]
fn test_mcp_setup_sole_non_text_kinds() {
    let doc = fs::read_to_string(repo_root().join("docs/getting-started/mcp-setup.md")).unwrap();
    for tool in ["search_files", "replace_text", "fix_whitespace"] {
        let row = doc
            .lines()
            .find(|line| line.starts_with(&format!("| `{tool}` |")))
            .unwrap_or_else(|| panic!("missing {tool} row"));
        assert!(
            row.contains("binary") && row.contains("invalid_encoding"),
            "{tool} row must name binary and invalid_encoding: {row}"
        );
        assert!(
            !row.to_ascii_lowercase()
                .contains("one explicit non-text path fails with `invalid_input`"),
            "{tool} row must not say one explicit non-text path fails with invalid_input: {row}"
        );
    }
}

#[test]
fn test_mcp_setup_logging_samples_use_each_client_key() {
    let doc = fs::read_to_string(repo_root().join("docs/getting-started/mcp-setup.md")).unwrap();
    let logging_at = doc
        .find("### Configuring logging in your MCP client")
        .expect("logging section");
    let logging = &doc[logging_at..];
    let end = logging.find("\n## ").unwrap_or(logging.len());
    let logging = &logging[..end];

    let vscode_at = logging
        .find("#### VS Code logging")
        .expect("VS Code logging heading");
    let vscode = &logging[vscode_at..];
    assert!(
        vscode.contains("\"servers\""),
        "VS Code logging sample must use servers"
    );
    assert!(
        !vscode.contains("mcpServers"),
        "VS Code logging sample must not use mcpServers"
    );

    for heading in ["#### Claude Desktop logging", "#### Cursor logging"] {
        let at = logging
            .find(heading)
            .unwrap_or_else(|| panic!("missing {heading}"));
        let slice = &logging[at..];
        let next = slice[heading.len()..]
            .find("\n#### ")
            .map(|i| heading.len() + i)
            .unwrap_or(slice.len());
        let slice = &slice[..next];
        assert!(
            slice.contains("mcpServers"),
            "{heading} must use mcpServers"
        );
    }
}

#[test]
fn test_mcp_setup_documents_search_files_modes() {
    let doc = fs::read_to_string(repo_root().join("docs/getting-started/mcp-setup.md")).unwrap();
    assert!(doc.contains("literal, case-insensitive, count, file-only (`files_with_matches` / `files_without_match`), multiline, invert-match, and assert-count modes"));
}

#[test]
fn test_mcp_setup_documents_surface_core_honesty() {
    let doc = fs::read_to_string(repo_root().join("docs/getting-started/mcp-setup.md")).unwrap();
    assert!(
        doc.contains("PATCHLOOM_MCP_SURFACE"),
        "mcp-setup must document surface env"
    );
    assert!(
        doc.contains("match the active surface"),
        "mcp-setup must document surface-aware instructions"
    );
    assert!(
        doc.contains("not a capability sandbox for the plan catalog"),
        "mcp-setup must clarify execute_plan is not sandboxed by core surface"
    );
}

/// MCP execute_plan must not be documented as running format/validate like CLI tx.
#[test]
fn test_mcp_setup_execute_plan_strips_lifecycle() {
    let doc = fs::read_to_string(repo_root().join("docs/getting-started/mcp-setup.md")).unwrap();
    assert!(
        doc.contains("MCP `execute_plan` strips `format`/`validate`")
            || doc.contains("strips `format` and `validate`"),
        "mcp-setup must state that MCP strips format/validate"
    );
    assert!(
        !doc.contains("format` steps, `validate` steps: same as CLI"),
        "mcp-setup must not say MCP plans run format/validate like CLI tx"
    );
}

/// doc_update filters via the selector string, not a predicate field.
#[test]
fn test_mcp_setup_doc_update_selector_not_predicate_field() {
    let doc = fs::read_to_string(repo_root().join("docs/getting-started/mcp-setup.md")).unwrap();
    assert!(
        !doc.contains("| `doc_update` | Update array elements matching a predicate |"),
        "doc_update must not be described as taking a predicate field"
    );
    let update_idx = doc
        .find("`doc_update`")
        .expect("mcp-setup must list doc_update");
    let row = doc[update_idx..].lines().next().unwrap_or("");
    assert!(
        row.contains("selector") && (row.contains("wildcard") || row.contains("wildcards")),
        "doc_update row must mention selector predicates/wildcards: {row}"
    );
    assert!(
        row.contains("doc_delete_where"),
        "doc_update row must point at doc_delete_where for the predicate tool: {row}"
    );
}

/// #2060: setup docs must list package version + protocol_version on server_info
/// (not only cwd/surface), matching the tool payload and agent-rules.
#[test]
fn test_mcp_setup_documents_server_info_version_fields() {
    let doc = fs::read_to_string(repo_root().join("docs/getting-started/mcp-setup.md")).unwrap();
    assert!(
        doc.contains("protocol_version"),
        "mcp-setup must document server_info protocol_version after #2060"
    );
    assert!(
        doc.contains("package `version`") || doc.contains("package \"version\""),
        "mcp-setup must document server_info package version after #2060"
    );
    assert!(
        doc.contains("tool_count"),
        "mcp-setup must keep documenting server_info tool_count"
    );
}

/// Invalid `PATCHLOOM_MCP_SURFACE` must fail closed at process start (#1994).
#[cfg(feature = "mcp")]
#[test]
fn test_mcp_surface_invalid_env_fails_closed() {
    if !has_mcp_support() {
        return;
    }
    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["mcp-server"])
        .env("PATCHLOOM_MCP_SURFACE", "tiny")
        .assert()
        .failure()
        .stderr(predicates::str::contains("PATCHLOOM_MCP_SURFACE"));
}

/// Subprocess path: `from_env` + list_tools (unit tests inject surface without env).
#[cfg(feature = "mcp")]
#[tokio::test]
async fn test_mcp_surface_core_env_lists_twelve_tools() {
    if !has_mcp_support() {
        return;
    }
    let dir = TempDir::new().unwrap();
    let client = spawn_mcp_client_with_env(dir.path(), &[("PATCHLOOM_MCP_SURFACE", "core")]).await;
    let tools = client.peer().list_all_tools().await.unwrap();
    let names: std::collections::BTreeSet<_> =
        tools.iter().map(|t| t.name.as_ref().to_string()).collect();
    assert_eq!(names.len(), 12, "core pack is 12 tools, got {names:?}");
    for required in [
        "read_file",
        "search_files",
        "list_files",
        "replace_text",
        "batch_replace",
        "doc_get",
        "doc_set",
        "doc_query",
        "md_replace_section",
        "execute_plan",
        "operation_schema",
        "server_info",
    ] {
        assert!(names.contains(required), "missing core tool {required}");
    }
    assert!(!names.contains("create_file"));
    assert!(!names.contains("ast_list"));

    let info = client.peer_info().expect("peer info");
    let instructions = info.instructions.as_deref().unwrap_or("");
    assert!(
        instructions.contains("PATCHLOOM_MCP_SURFACE=core"),
        "handshake instructions must name core surface"
    );
    assert!(
        !instructions.contains("create_file"),
        "core instructions must not advertise create_file"
    );

    let params = rmcp::model::CallToolRequestParams::new("server_info");
    let result = client.peer().call_tool(params).await.unwrap();
    let text = match result.content.first().unwrap() {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("expected text"),
    };
    let v: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(v["surface"], "core");
    assert_eq!(v["tool_count"], 12);
    client.cancel().await.unwrap();
}

#[test]
fn test_mcp_setup_documents_text_file_skip_semantics() {
    let doc = fs::read_to_string(repo_root().join("docs/getting-started/mcp-setup.md")).unwrap();
    assert!(doc.contains("Binary and invalid UTF-8 files are skipped"));
}

#[cfg(feature = "mcp-http")]
#[test]
fn test_mcp_http_port_requires_http_flag() {
    if !has_mcp_http_support() {
        return;
    }
    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["mcp-server", "--port", "3000"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("--http"));
}

#[cfg(feature = "mcp-http")]
#[test]
fn test_mcp_http_host_requires_http_flag() {
    if !has_mcp_http_support() {
        return;
    }
    Command::cargo_bin("patchloom")
        .unwrap()
        .args(["mcp-server", "--host", "0.0.0.0"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("--http"));
}

/// Unauthenticated `--host 0.0.0.0` must fail closed before bind.
#[cfg(feature = "mcp-http")]
#[test]
fn test_mcp_http_non_loopback_refused_without_allow_flag() {
    if !has_mcp_http_support() {
        return;
    }
    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .env_remove("PATCHLOOM_MCP_BEARER_TOKEN")
        .args(["--json", "mcp-server", "--http", "--host", "0.0.0.0"])
        .output()
        .unwrap();
    assert!(
        !output.status.success(),
        "non-loopback HTTP must fail without --allow-unauthenticated"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}{stderr}");
    assert!(
        !combined.contains("listening"),
        "must refuse before bind, got: {combined}"
    );
    let v: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap_or_else(|e| {
        panic!("expected JSON invalid_input on stdout: {e}; stdout={stdout} stderr={stderr}")
    });
    assert_eq!(v["error_kind"], "invalid_input", "{v}");
    let msg = v["error"].as_str().unwrap_or_default();
    assert!(
        msg.contains("--allow-unauthenticated"),
        "error must name the opt-in flag: {msg}"
    );
    assert!(
        msg.contains("no authentication") || msg.contains("unauthenticated"),
        "error must say HTTP has no auth: {msg}"
    );
}

/// Loopback `--http` still starts without `--allow-unauthenticated`.
#[cfg(feature = "mcp-http")]
#[tokio::test]
async fn test_mcp_http_loopback_starts_without_allow_flag() {
    if !has_mcp_http_support() {
        return;
    }
    let dir = TempDir::new().unwrap();
    let bin = assert_cmd::cargo::cargo_bin("patchloom");
    let mut child = tokio::process::Command::new(&bin)
        .env_remove("PATCHLOOM_MCP_BEARER_TOKEN")
        .args(["mcp-server", "--http", "--host", "127.0.0.1", "--port", "0"])
        .current_dir(dir.path())
        .stderr(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stdin(std::process::Stdio::null())
        .spawn()
        .expect("failed to spawn loopback mcp-server --http");

    let stderr = child.stderr.take().unwrap();
    let mut reader = tokio::io::BufReader::new(stderr);
    let mut line = String::new();
    tokio::io::AsyncBufReadExt::read_line(&mut reader, &mut line)
        .await
        .expect("failed to read loopback HTTP banner");
    assert!(
        line.contains("MCP HTTP server listening"),
        "loopback --http must start without --allow-unauthenticated: {line}"
    );
    assert!(
        line.contains("127.0.0.1"),
        "banner should show loopback bind: {line}"
    );
    child.kill().await.ok();
}

/// `--quiet` and `--json` must not print the HTTP listening banner.
#[cfg(feature = "mcp-http")]
#[tokio::test]
async fn test_mcp_http_quiet_suppresses_banner() {
    if !has_mcp_http_support() {
        return;
    }
    let dir = TempDir::new().unwrap();
    let bin = assert_cmd::cargo::cargo_bin("patchloom");
    let mut child = tokio::process::Command::new(&bin)
        .env_remove("PATCHLOOM_MCP_BEARER_TOKEN")
        .args([
            "--quiet",
            "mcp-server",
            "--http",
            "--host",
            "127.0.0.1",
            "--port",
            "0",
        ])
        .current_dir(dir.path())
        .stderr(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stdin(std::process::Stdio::null())
        .spawn()
        .expect("failed to spawn quiet mcp-server --http");

    let stderr = child.stderr.take().unwrap();
    let collector = tokio::spawn(async move {
        let mut reader = tokio::io::BufReader::new(stderr);
        let mut all = String::new();
        let mut line = String::new();
        loop {
            line.clear();
            match tokio::io::AsyncBufReadExt::read_line(&mut reader, &mut line).await {
                Ok(0) => break,
                Ok(_) => all.push_str(&line),
                Err(_) => break,
            }
        }
        all
    });
    tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
    assert!(
        child.try_wait().expect("try_wait").is_none(),
        "quiet --http server should still be running"
    );
    child.kill().await.ok();
    let stderr = collector.await.expect("stderr collector");
    assert!(
        !stderr.contains("listening"),
        "--quiet must not print the listening banner: {stderr}"
    );
}

/// Occupied bind is a typed `invalid_input` under `--json`, not a bare anyhow.
#[cfg(feature = "mcp-http")]
#[test]
fn test_mcp_http_bind_failure_is_invalid_input_json() {
    if !has_mcp_http_support() {
        return;
    }
    let holder = std::net::TcpListener::bind("127.0.0.1:0").expect("hold a port");
    let port = holder.local_addr().expect("local_addr").port();
    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .env_remove("PATCHLOOM_MCP_BEARER_TOKEN")
        .args([
            "--json",
            "mcp-server",
            "--http",
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let v: serde_json::Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("expected JSON invalid_input on stdout: {e}; stdout={stdout}"));
    assert_eq!(v["ok"], false, "{v}");
    assert_eq!(v["error_kind"], "invalid_input", "{v}");
    let msg = v["error"].as_str().unwrap_or_default();
    assert!(
        msg.contains("failed to bind"),
        "error must name the bind failure: {msg}"
    );
    drop(holder);
}

/// mcp-setup must not present `--host 0.0.0.0` as a one-line default.
#[test]
fn test_mcp_setup_does_not_advertise_bare_all_interfaces_http() {
    let doc = fs::read_to_string(repo_root().join("docs/getting-started/mcp-setup.md")).unwrap();
    assert!(
        doc.contains("--allow-unauthenticated"),
        "mcp-setup must document --allow-unauthenticated"
    );
    assert!(
        doc.contains("--allowed-host"),
        "mcp-setup must document --allowed-host for Host allowlist extras"
    );
    assert!(
        doc.contains("127.0.0.1"),
        "mcp-setup must show loopback first"
    );
    for line in doc.lines() {
        let trimmed = line.trim();
        // Command examples only. Prose may mention 0.0.0.0 to warn against it.
        if trimmed.starts_with("patchloom ") && trimmed.contains("--host 0.0.0.0") {
            assert!(
                trimmed.contains("--allow-unauthenticated")
                    || trimmed.contains("--bearer-token")
                    || trimmed.ends_with('\\'),
                "0.0.0.0 command must include --allow-unauthenticated or --bearer-token (or continue): {trimmed}"
            );
        }
    }
    let idx = doc
        .find("patchloom mcp-server --http --host 0.0.0.0")
        .expect("all-interfaces example should still exist with the flag");
    let window = &doc[idx..idx.saturating_add(200).min(doc.len())];
    assert!(
        window.contains("--allow-unauthenticated"),
        "0.0.0.0 command example must include --allow-unauthenticated nearby"
    );
    assert!(
        doc.lines().any(|line| {
            let trimmed = line.trim();
            trimmed.contains("--host 0.0.0.0")
                && trimmed.contains("--bearer-token")
                && trimmed.contains("--allowed-host")
        }),
        "mcp-setup must keep an all-interfaces bearer example with --allowed-host"
    );
    assert!(
        doc.contains("Authorization: Bearer"),
        "mcp-setup must document Authorization: Bearer"
    );
    assert!(
        !doc.contains("There is no bearer token"),
        "mcp-setup must not say there is no bearer token"
    );
}

#[cfg(feature = "mcp-http")]
#[test]
fn test_mcp_http_tls_cert_requires_tls_key() {
    if !has_mcp_http_support() {
        return;
    }
    Command::cargo_bin("patchloom")
        .unwrap()
        .env_remove("PATCHLOOM_MCP_BEARER_TOKEN")
        .args(["mcp-server", "--http", "--tls-cert", "cert.pem"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("--tls-key"));
}

#[cfg(feature = "mcp-http")]
#[test]
fn test_mcp_http_tls_key_requires_tls_cert() {
    if !has_mcp_http_support() {
        return;
    }
    Command::cargo_bin("patchloom")
        .unwrap()
        .env_remove("PATCHLOOM_MCP_BEARER_TOKEN")
        .args(["mcp-server", "--http", "--tls-key", "key.pem"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("--tls-cert"));
}

/// Verify that invalid TLS cert content produces a clear error.
#[cfg(feature = "mcp-http")]
#[test]
fn test_mcp_http_invalid_tls_cert_fails_with_error() {
    if !has_mcp_http_support() {
        return;
    }
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("bad-cert.pem"), "not a certificate\n").unwrap();
    fs::write(dir.path().join("bad-key.pem"), "not a key\n").unwrap();
    Command::cargo_bin("patchloom")
        .unwrap()
        .env_remove("PATCHLOOM_MCP_BEARER_TOKEN")
        .args([
            "mcp-server",
            "--http",
            "--tls-cert",
            dir.path().join("bad-cert.pem").to_str().unwrap(),
            "--tls-key",
            dir.path().join("bad-key.pem").to_str().unwrap(),
        ])
        .assert()
        .failure()
        .stderr(predicates::str::contains("TLS"));
}

/// Verify that search_files works over HTTPS (TLS) transport with --port 0.
/// This exercises the TLS server setup (axum_server::bind_rustls) and the
/// ephemeral port banner fix (#867).
#[cfg(feature = "mcp-http")]
#[tokio::test]
async fn test_mcp_https_search_files_round_trip() {
    if !has_mcp_http_support() {
        return;
    }

    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("hello.txt"), "hello tls world\n").unwrap();

    // Generate a self-signed certificate with rcgen.
    let ca = rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_string()])
        .expect("self-signed cert");

    let cert_pem = ca.cert.pem();
    let key_pem = ca.signing_key.serialize_pem();

    let cert_path = dir.path().join("cert.pem");
    let key_path = dir.path().join("key.pem");
    fs::write(&cert_path, &cert_pem).unwrap();
    fs::write(&key_path, &key_pem).unwrap();

    let bin = assert_cmd::cargo::cargo_bin("patchloom");
    let mut child = tokio::process::Command::new(&bin)
        .env_remove("PATCHLOOM_MCP_BEARER_TOKEN")
        .args([
            "mcp-server",
            "--http",
            "--port",
            "0",
            "--tls-cert",
            cert_path.to_str().unwrap(),
            "--tls-key",
            key_path.to_str().unwrap(),
        ])
        .current_dir(dir.path())
        .stderr(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stdin(std::process::Stdio::null())
        .spawn()
        .expect("failed to spawn mcp-server --http --tls-*");

    // Read stderr to discover the actual bound port.
    let stderr = child.stderr.take().unwrap();
    let mut reader = tokio::io::BufReader::new(stderr);
    let mut line = String::new();
    tokio::io::AsyncBufReadExt::read_line(&mut reader, &mut line)
        .await
        .expect("failed to read HTTPS server banner");

    // Parse "MCP HTTPS server listening on https://127.0.0.1:PORT/mcp"
    let url = line.trim().rsplit("on ").next().expect("no URL in banner");
    assert!(
        url.starts_with("https://"),
        "expected https:// URL in banner: {line}"
    );
    // Verify the banner shows a real port, not 0.
    assert!(
        !url.contains(":0/"),
        "banner should show real ephemeral port, not :0: {url}"
    );

    // Build a reqwest client that trusts the self-signed CA.
    let ca_cert = reqwest::tls::Certificate::from_pem(cert_pem.as_bytes()).expect("parse CA cert");
    let http_client = reqwest::Client::builder()
        .pool_max_idle_per_host(0)
        .add_root_certificate(ca_cert)
        .build()
        .expect("build reqwest client");

    // Connect an MCP client over Streamable HTTPS.
    // Retry the TLS connection: axum_server prints the banner when the TCP
    // listener binds, but the TLS acceptor may not be fully initialized yet.
    // On macOS this race is hit consistently; on Linux it rarely occurs.
    use rmcp::ServiceExt;
    let mut client_opt = None;
    for attempt in 0..10 {
        let config =
            rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig::with_uri(
                url,
            );
        let transport = rmcp::transport::StreamableHttpClientTransport::with_client(
            http_client.clone(),
            config,
        );
        match ().serve(transport).await {
            Ok(c) => {
                client_opt = Some(c);
                break;
            }
            Err(_) if attempt < 9 => {
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
            Err(e) => panic!("HTTPS client connect failed after 10 attempts: {e}"),
        }
    }
    let client: rmcp::service::RunningService<rmcp::RoleClient, ()> = client_opt.unwrap();

    // List tools.
    let tools = client.peer().list_all_tools().await.unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
    assert!(
        names.contains(&"search_files"),
        "search_files tool should be listed over HTTPS"
    );

    // Call search_files.
    let params = rmcp::model::CallToolRequestParams::new("search_files".to_string())
        .with_arguments(
            serde_json::from_value(serde_json::json!({"pattern": "tls", "paths": ["."]})).unwrap(),
        );
    let result = client.peer().call_tool(params).await.unwrap();
    assert!(
        !result.is_error.unwrap_or(false),
        "search_files should succeed over HTTPS"
    );
    let text = result
        .content
        .first()
        .and_then(|c| match c {
            rmcp::model::ContentBlock::Text(t) => Some(t.text.clone()),
            _ => None,
        })
        .unwrap_or_default();
    assert!(
        text.contains("hello tls world"),
        "search result should contain match: {text}"
    );

    client.cancel().await.unwrap();
    child.kill().await.ok();
}

/// Env token on loopback: missing `Authorization` is 401, and the right
/// bearer still reaches the MCP Accept check. `--allow-unauthenticated`
/// does not remove the layer.
#[cfg(feature = "mcp-http")]
#[tokio::test]
async fn test_mcp_http_bearer_smoke() {
    if !has_mcp_http_support() {
        return;
    }
    let dir = TempDir::new().unwrap();
    let bin = assert_cmd::cargo::cargo_bin("patchloom");
    let mut child = tokio::process::Command::new(&bin)
        .args([
            "mcp-server",
            "--http",
            "--host",
            "127.0.0.1",
            "--port",
            "0",
            "--allow-unauthenticated",
        ])
        .env("PATCHLOOM_MCP_BEARER_TOKEN", "smoke-token")
        .current_dir(dir.path())
        .stderr(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stdin(std::process::Stdio::null())
        .spawn()
        .expect("failed to spawn mcp-server --http bearer smoke");

    let stderr = child.stderr.take().unwrap();
    let mut reader = tokio::io::BufReader::new(stderr);
    let mut line = String::new();
    tokio::io::AsyncBufReadExt::read_line(&mut reader, &mut line)
        .await
        .expect("failed to read bearer HTTP banner");
    let url = line.trim().rsplit("on ").next().unwrap_or("");
    let hostport = url
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or("");
    let addr: std::net::SocketAddr = hostport
        .parse()
        .unwrap_or_else(|_| panic!("banner socket: {line}"));

    let missing = mcp_http_exchange(
        &addr,
        "GET /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
    )
    .await;
    let missing_text = String::from_utf8_lossy(&missing);
    assert!(
        missing_text.starts_with("HTTP/1.1 401"),
        "env bearer must reject a request with no Authorization: {missing_text}"
    );
    assert!(
        missing_text.contains("Bearer realm=\"patchloom\""),
        "401 must challenge bearer: {missing_text}"
    );
    assert!(
        !missing_text.contains("smoke-token"),
        "401 must not contain the token"
    );

    let accepted = mcp_http_exchange(
        &addr,
        "GET /mcp HTTP/1.1\r\nHost: 127.0.0.1\r\nAuthorization: Bearer smoke-token\r\nConnection: close\r\n\r\n",
    )
    .await;
    let accepted_text = String::from_utf8_lossy(&accepted);
    assert!(
        accepted_text.starts_with("HTTP/1.1 406"),
        "right bearer must reach the handler, got {accepted_text}"
    );

    child.kill().await.ok();
}

/// A blank `--bearer-token` is `invalid_input` and does not listen.
#[cfg(feature = "mcp-http")]
#[test]
fn test_mcp_http_blank_bearer_is_invalid_input() {
    if !has_mcp_http_support() {
        return;
    }
    let output = Command::cargo_bin("patchloom")
        .unwrap()
        .env_remove("PATCHLOOM_MCP_BEARER_TOKEN")
        .args(["--json", "mcp-server", "--http", "--bearer-token", "   "])
        .output()
        .unwrap();
    assert!(!output.status.success(), "blank bearer must fail");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}{stderr}");
    assert!(
        !combined.contains("listening"),
        "blank bearer must not listen: {combined}"
    );
    let v: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap_or_else(|e| {
        panic!("expected JSON invalid_input: {e}; stdout={stdout} stderr={stderr}")
    });
    assert_eq!(v["error_kind"], "invalid_input", "{v}");
}

#[cfg(feature = "mcp-http")]
async fn mcp_http_exchange(addr: &std::net::SocketAddr, request: &str) -> Vec<u8> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut stream = tokio::net::TcpStream::connect(*addr)
        .await
        .expect("connect");
    stream.write_all(request.as_bytes()).await.expect("write");
    let mut buf = Vec::new();
    let _ = tokio::time::timeout(
        std::time::Duration::from_secs(3),
        stream.read_to_end(&mut buf),
    )
    .await;
    buf
}
