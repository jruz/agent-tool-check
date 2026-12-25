use clap::ValueEnum;

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub enum Agent {
    Agy,
    Claude,
    Codex,
    Pi,
}

pub fn as_str(agent: Agent) -> &'static str {
    match agent {
        Agent::Agy => "agy",
        Agent::Claude => "claude",
        Agent::Codex => "codex",
        Agent::Pi => "pi",
    }
}
