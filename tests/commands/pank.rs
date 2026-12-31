use crate::utils::hook_json::{run_pre_tool_use_json, stdout_json};
use serde_json::Value;

fn block_reason(request: &str) -> String {
    let output = run_pre_tool_use_json("pank", request);
    assert!(output.status.success());
    let response = stdout_json(&output).expect("expected a Pank block");
    assert_eq!(response.get("block"), Some(&Value::Bool(true)));
    response
        .get("reason")
        .and_then(Value::as_str)
        .expect("expected a reason")
        .to_owned()
}

#[test]
fn blocks_unsafe_bash_and_read_with_pi_reasons() {
    let bash = block_reason(r#"{"toolName":"bash","input":{"command":"cat .env","timeout":1}}"#);
    assert_eq!(bash, "Never access .env files directly");
    let read = block_reason(r#"{"toolName":"read","input":{"path":".env"}}"#);
    assert_eq!(read, "Access to sensitive file blocked");
}

#[test]
fn checks_grep_path_without_requiring_a_pattern() {
    let reason = block_reason(r#"{"toolName":"grep","input":{"path":".env"}}"#);
    assert_eq!(reason, "Access to sensitive file blocked");
}

#[test]
fn allows_safe_and_unknown_tools_and_ignores_extra_arguments() {
    for request in [
        r#"{"toolName":"bash","input":{"command":"git status","path":".env"}}"#,
        r#"{"toolName":"read","input":{"path":"README.md"}}"#,
        r#"{"toolName":"grep","input":{}}"#,
        r#"{"toolName":"grep","input":{"path":"src","pattern":42}}"#,
        r#"{"toolName":"custom","input":{"command":"cat .env"}}"#,
    ] {
        let output = run_pre_tool_use_json("pank", request);
        assert!(output.status.success());
        assert!(output.stdout.is_empty(), "{request}");
        assert!(output.stderr.is_empty(), "{request}");
    }
}

#[test]
fn explicitly_blocks_malformed_requests_and_missing_arguments() {
    for (request, detail) in [
        ("{", "JSON"),
        (r#"{"input":{}}"#, "toolName"),
        (r#"{"toolName":"bash"}"#, "input"),
        (r#"{"toolName":"bash","input":{}}"#, "command"),
        (r#"{"toolName":"read","input":{}}"#, "path"),
        (r#"{"toolName":"read","input":{"path":" "}}"#, "path"),
        (r#"{"toolName":"grep","input":{"path":42}}"#, "string"),
    ] {
        let reason = block_reason(request);
        assert!(reason.contains("Pank"), "{reason}");
        assert!(reason.contains(detail), "{reason}");
    }
}

#[test]
fn validates_nushell_commits_inside_closures_and_pipelines() {
    for command in [
        r#"nu -c 'git commit -m "[fix] Example: Invalid"'"#,
        r#"nu --commands 'with-env {PATH: $env.PATH} { ^git commit -m "[style] Example: Invalid" }'"#,
        r#"nu -c 'print ok; ^git commit -m "bad" | complete'"#,
        r#"nu -c 'let output = (^git commit -m "bad")'"#,
    ] {
        let request =
            serde_json::json!({"toolName":"bash","input":{"command":command}}).to_string();
        let reason = block_reason(&request);
        assert!(
            reason.contains("Invalid commit title"),
            "{command}: {reason}"
        );
    }
}

#[test]
fn allows_valid_nushell_commits_and_literal_text() {
    for command in [
        r#"nu -c 'with-env {PATH: $env.PATH} { ^git commit -m "[bugs] Example: Valid" }'"#,
        r#"nu -c 'print "git commit -m invalid"'"#,
    ] {
        let request =
            serde_json::json!({"toolName":"bash","input":{"command":command}}).to_string();
        let output = run_pre_tool_use_json("pank", &request);
        assert!(output.status.success());
        assert!(output.stdout.is_empty(), "{command}");
    }
}
