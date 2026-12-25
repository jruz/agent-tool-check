use serde::Deserialize;
use serde_json::Value;
use thiserror::Error;

use super::{denial, filters};
use crate::libs::response;

#[derive(Error, Debug)]
pub enum Error {
    #[error("failed to parse Agy PreToolUse JSON: {0}")]
    Json(serde_json::Error),
    #[error("failed to serialize Agy PreToolUse response: {0}")]
    Serialize(serde_json::Error),
}

#[derive(Deserialize)]
struct HookInput {
    #[serde(rename = "toolCall")]
    tool_call: ToolCall,
}

#[derive(Deserialize)]
struct ToolCall {
    args: Value,
    name: String,
}

#[derive(Deserialize)]
struct Metadata {
    #[serde(rename = "conversationId")]
    conversation_id: Option<String>,
    cwd: Option<String>,
    #[serde(rename = "toolCall")]
    tool_call: ToolCallMetadata,
}

#[derive(Deserialize)]
struct ToolCallMetadata {
    id: Option<String>,
}

#[derive(Deserialize)]
struct RunCommandInput {
    #[serde(rename = "CommandLine")]
    command_line: String,
}

#[derive(Deserialize)]
struct ReadFileInput {
    #[serde(rename = "Path")]
    path: String,
}

pub fn run(stdin: &str) -> Result<Option<denial::Block>, Error> {
    let input = parse_input(stdin)?;
    let tool_call = input.tool_call;
    let result = match tool_call.name.as_str() {
        "run_command" => run_command(&tool_call.args),
        "read_file" => read_file(&tool_call.args),
        _ => Ok(None),
    }?;
    let block = result.map(|(text, reason)| {
        let context = serde_json::from_str::<Metadata>(stdin)
            .map(|metadata| denial::Context {
                project: metadata.cwd,
                session: metadata.conversation_id,
                call_id: metadata.tool_call.id,
                tool: tool_call.name,
                input: tool_call.args,
            })
            .map_err(|err| err.to_string());
        denial::Block {
            context,
            reason,
            text,
        }
    });
    Ok(block)
}

fn parse_input(stdin: &str) -> Result<HookInput, Error> {
    serde_json::from_str(stdin).map_err(Error::Json)
}

fn run_command(args: &Value) -> Result<Option<(String, String)>, Error> {
    let command = RunCommandInput::deserialize(args).map_err(Error::Json)?;
    let result = filters::bash::run(&command.command_line);
    build_response(result)
}

fn read_file(args: &Value) -> Result<Option<(String, String)>, Error> {
    let file = ReadFileInput::deserialize(args).map_err(Error::Json)?;
    let result = filters::secrets::run(&file.path);
    build_response(result)
}

fn build_response(result: Result<(), String>) -> Result<Option<(String, String)>, Error> {
    let Err(reason) = result else { return Ok(None) };
    let response_reason = reason.clone();
    let text = response::pre_tool_use_agy_block(response_reason).map_err(Error::Serialize)?;
    let block = Some((text, reason));
    Ok(block)
}
