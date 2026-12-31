use std::collections::HashMap;

#[derive(Debug, thiserror::Error)]
#[error("{reason}")]
pub struct Error {
    pub attributes: HashMap<String, String>,
    pub reason: String,
    pub response: Option<Result<String, serde_json::Error>>,
}
