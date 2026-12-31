use clap::ValueEnum;

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub enum Agent {
    Agy,
    Claude,
    Codex,
    Pank,
    Pi,
}

pub fn as_str(agent: Agent) -> &'static str {
    match agent {
        Agent::Agy => "agy",
        Agent::Claude => "claude",
        Agent::Codex => "codex",
        Agent::Pank => "pank",
        Agent::Pi => "pi",
    }
}
