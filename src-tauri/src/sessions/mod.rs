//! What each AI session is doing, read from the files the tools keep locally.
//! Read-only: prompts, answers and commands are never kept nor sent to the window.

mod claude;
mod codex;
mod follow;
mod mcp;

use std::path::PathBuf;

use serde::Serialize;

use crate::control::limits::{self, Limits};
use crate::metrics::{AgentKind, ProcessSample, Usage, usage_by_root};
use claude::ClaudeSessions;
use codex::CodexSessions;
pub use mcp::{McpServer, McpStatus};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionState {
    Working,
    /// Stopped until the user answers or approves something.
    Waiting,
    Idle,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub kind: AgentKind,
    pub pid: u32,
    pub state: SessionState,
    /// Milliseconds since the Unix epoch.
    pub state_since: Option<u64>,
    pub directory: String,
    pub title: Option<String>,
    pub branch: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub tool: Option<String>,
    pub context_tokens: Option<u64>,
    pub context_window: Option<u64>,
    pub output_tokens: u64,
    pub limit_percent: Option<f32>,
    pub skills: Vec<String>,
    pub subagents_active: u32,
    pub subagents_total: u32,
    /// `None` when the tool does not record its MCP servers.
    pub mcp: Option<Vec<McpServer>>,
    pub usage: Usage,
    pub limits: Limits,
}

#[cfg(test)]
impl Session {
    pub fn sample(id: &str, state: SessionState, directory: &str) -> Self {
        Self {
            id: id.into(),
            kind: AgentKind::Claude,
            pid: 1,
            state,
            state_since: None,
            directory: directory.into(),
            title: None,
            branch: None,
            model: None,
            effort: None,
            tool: None,
            context_tokens: None,
            context_window: None,
            output_tokens: 0,
            limit_percent: None,
            skills: Vec::new(),
            subagents_active: 0,
            subagents_total: 0,
            mcp: None,
            usage: Usage::default(),
            limits: Limits::default(),
        }
    }
}

pub struct SessionReader {
    claude: ClaudeSessions,
    codex: CodexSessions,
}

impl Default for SessionReader {
    fn default() -> Self {
        let home = std::env::var_os("HOME").map_or_else(PathBuf::new, PathBuf::from);
        Self {
            claude: ClaudeSessions::new(&home),
            codex: CodexSessions::new(&home),
        }
    }
}

impl SessionReader {
    pub fn poll(&mut self, processes: &[ProcessSample]) -> Vec<Session> {
        let pids = |kind| -> Vec<u32> {
            processes
                .iter()
                .filter(|process| process.agent() == Some(kind))
                .map(|process| process.pid)
                .collect()
        };
        let mut sessions = self.claude.poll(&pids(AgentKind::Claude));
        sessions.extend(self.codex.poll(&pids(AgentKind::Codex)));

        let roots: Vec<(u32, AgentKind)> = sessions.iter().map(|s| (s.pid, s.kind)).collect();
        let usage = usage_by_root(processes, &roots);
        for session in &mut sessions {
            session.usage = usage.get(&session.pid).copied().unwrap_or_default();
            session.limits = limits::current(session.pid);
        }
        sessions.sort_by_key(|session| session.pid);
        sessions
    }
}
