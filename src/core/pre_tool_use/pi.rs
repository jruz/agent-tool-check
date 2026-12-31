use serde::Deserialize;
use serde_json::Value;
use thiserror::Error;

use super::{denial, filters};
use crate::core::agent::Agent;
use crate::libs::response;

#[derive(Error, Debug)]
pub enum Error {
    #[error("invalid Pank PreToolUse request: {0}")]
    Invalid(&'static str),
    #[error("failed to parse {0} PreToolUse JSON: {1}")]
    Json(&'static str, serde_json::Error),
    #[error("failed to serialize {0} PreToolUse response: {1}")]
    Serialize(&'static str, serde_json::Error),
}

#[derive(Deserialize)]
#[serde(tag = "toolName", rename_all = "lowercase")]
enum HookInput {
    Bash {
        input: BashInput,
    },
    Grep {
        input: GrepInput,
    },
    Read {
        input: ReadInput,
    },
    #[serde(other)]
    Unsupported,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Metadata {
    cwd: Option<String>,
    input: Value,
    session_id: Option<String>,
    tool_call_id: Option<String>,
    tool_name: String,
}

#[derive(Deserialize)]
struct BashInput {
    command: String,
}

#[derive(Deserialize)]
struct ReadInput {
    path: String,
}

#[derive(Deserialize)]
struct GrepInput {
    path: Option<String>,
}

pub fn run(agent: Agent, stdin: &str) -> Result<Option<denial::Block>, Error> {
    let name = if agent == Agent::Pank { "Pank" } else { "Pi" };
    let hook: HookInput = serde_json::from_str(stdin).map_err(|err| Error::Json(name, err))?;
    if agent == Agent::Pank {
        validate_pank(stdin, &hook)?;
    }
    let result = match hook {
        HookInput::Bash { input } => filters::bash::run(&input.command),
        HookInput::Read { input } => filters::secrets::run(&input.path),
        HookInput::Grep { input } => match input.path {
            Some(path) => filters::secrets::run(&path),
            None => Ok(()),
        },
        HookInput::Unsupported => Ok(()),
    };
    let Err(reason) = result else { return Ok(None) };
    let response_reason = reason.clone();
    let text = response::pre_tool_use_pi_block(response_reason)
        .map_err(|err| Error::Serialize(name, err))?;
    let context = serde_json::from_str::<Metadata>(stdin)
        .map(denial_context)
        .map_err(|err| err.to_string());
    let block = denial::Block {
        context,
        reason,
        text,
    };
    let block = Some(block);
    Ok(block)
}

fn validate_pank(stdin: &str, hook: &HookInput) -> Result<(), Error> {
    let value: Value = serde_json::from_str(stdin).map_err(|err| Error::Json("Pank", err))?;
    let name = value.get("toolName").and_then(Value::as_str);
    if name.is_none_or(|name| name.trim().is_empty()) {
        let error = Error::Invalid("expected a non-empty toolName");
        return Err(error);
    }
    if !value.get("input").is_some_and(Value::is_object) {
        let error = Error::Invalid("expected an input object");
        return Err(error);
    }
    match hook {
        HookInput::Bash { input } => required(&input.command, "expected a non-empty command"),
        HookInput::Read { input } => required(&input.path, "expected a non-empty path"),
        HookInput::Grep { .. } | HookInput::Unsupported => Ok(()),
    }
}

fn required(value: &str, reason: &'static str) -> Result<(), Error> {
    if value.trim().is_empty() {
        let error = Error::Invalid(reason);
        return Err(error);
    }
    Ok(())
}

fn denial_context(metadata: Metadata) -> denial::Context {
    denial::Context {
        project: metadata.cwd,
        session: metadata.session_id,
        call_id: metadata.tool_call_id,
        tool: metadata.tool_name,
        input: metadata.input,
    }
}
