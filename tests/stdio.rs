//! The real `trib mcp` process: standard output carries only JSON-RPC (SPEC section 13).

use std::io::Write;
use std::process::{Command, Stdio};

fn trib(data: &std::path::Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_trib"));
    for (name, _) in std::env::vars().filter(|(n, _)| n.starts_with("TRIB_")) {
        cmd.env_remove(name);
    }
    cmd.env("TRIB_DATA_DIR", data);
    cmd
}

#[test]
fn stdout_carries_only_json_rpc_and_an_unknown_user_is_refused() {
    let data = std::env::temp_dir().join(format!("pm-modes-bin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);

    let refused = trib(&data)
        .args(["mcp", "--user", "nobody"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(refused.status.code(), Some(2));
    assert!(refused.stdout.is_empty());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("nobody"));

    let mut child = trib(&data)
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let messages = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_spaces","arguments":{}}}"#,
    ];
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = std::io::BufReader::new(child.stdout.take().unwrap());
    let mut answers = String::new();
    for message in messages {
        writeln!(stdin, "{message}").unwrap();
        if message.contains("\"id\"") {
            std::io::BufRead::read_line(&mut stdout, &mut answers).unwrap();
        }
    }
    // Closing the input ends the session, and the process with it.
    drop(stdin);
    std::io::Read::read_to_string(&mut stdout, &mut answers).unwrap();
    assert!(child.wait().unwrap().success());

    assert_eq!(answers.lines().count(), 3, "{answers}");
    for line in answers.lines() {
        let value: serde_json::Value = serde_json::from_str(line).expect(line);
        assert_eq!(value["jsonrpc"], "2.0", "{line}");
    }
    assert!(answers.contains("create_page"));
    let _ = std::fs::remove_dir_all(&data);
}
