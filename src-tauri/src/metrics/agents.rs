//! Attributes process usage to the AI tool that started it.

use std::collections::HashMap;

use serde::Serialize;

const INTERPRETERS: [&str; 5] = ["node", "bun", "deno", "python", "python3"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentKind {
    Gemini,
    Claude,
    Codex,
    Ollama,
    OpenCode,
}

impl AgentKind {
    pub const ALL: [Self; 5] = [
        Self::Gemini,
        Self::Claude,
        Self::Codex,
        Self::Ollama,
        Self::OpenCode,
    ];

    fn from_program(program: &str) -> Option<Self> {
        let file = program.rsplit('/').next().unwrap_or(program);
        match file.strip_suffix(".js").unwrap_or(file) {
            "gemini" => Some(Self::Gemini),
            "claude" => Some(Self::Claude),
            "ollama" => Some(Self::Ollama),
            "opencode" => Some(Self::OpenCode),
            name if name == "codex" || name.starts_with("codex-") => Some(Self::Codex),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    /// Share of the whole machine: 100 means every core is busy.
    pub cpu: f32,
    pub memory: u64,
    pub processes: u32,
}

impl Usage {
    fn add(&mut self, process: &ProcessSample) {
        self.cpu += process.cpu;
        self.memory += process.memory;
        self.processes += 1;
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentUsage {
    pub kind: AgentKind,
    #[serde(flatten)]
    pub usage: Usage,
    /// Top-level processes of the tool; the rest are its children.
    pub sessions: u32,
    pub longest_seconds: u64,
}

pub struct ProcessSample {
    pub pid: u32,
    pub parent: Option<u32>,
    pub name: String,
    pub command: Vec<String>,
    pub cpu: f32,
    pub memory: u64,
    pub run_seconds: u64,
}

impl ProcessSample {
    pub fn agent(&self) -> Option<AgentKind> {
        if let Some(kind) = AgentKind::from_program(&self.name) {
            return Some(kind);
        }
        let program = self.command.first()?;
        AgentKind::from_program(program).or_else(|| {
            let file = program.rsplit('/').next()?;
            if !INTERPRETERS.contains(&file) {
                return None;
            }
            let script = self.command[1..].iter().find(|arg| !arg.starts_with('-'))?;
            AgentKind::from_program(script)
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Owner {
    Own,
    Agent(AgentKind),
}

/// Each process belongs to its closest AI ancestor, itself included. A build
/// started by Claude counts for Claude; a Codex started by Claude, for Codex.
pub fn attribute(processes: &[ProcessSample], own_pid: u32) -> (Vec<AgentUsage>, Usage) {
    let parents: HashMap<u32, Option<u32>> = processes.iter().map(|p| (p.pid, p.parent)).collect();
    let roots: HashMap<u32, Owner> = processes
        .iter()
        .filter_map(|process| {
            if process.pid == own_pid {
                return Some((process.pid, Owner::Own));
            }
            process
                .agent()
                .map(|kind| (process.pid, Owner::Agent(kind)))
        })
        .collect();

    let mut own = Usage::default();
    let mut agents = AgentKind::ALL.map(|kind| AgentUsage {
        kind,
        usage: Usage::default(),
        sessions: 0,
        longest_seconds: 0,
    });

    for process in processes {
        match closest_owner(Some(process.pid), &parents, &roots) {
            Some(Owner::Own) => own.add(process),
            Some(Owner::Agent(kind)) => {
                let above = closest_owner(process.parent, &parents, &roots);
                let is_session = above != Some(Owner::Agent(kind));
                if let Some(agent) = agents.iter_mut().find(|agent| agent.kind == kind) {
                    agent.usage.add(process);
                    agent.sessions += u32::from(is_session);
                    agent.longest_seconds = agent.longest_seconds.max(process.run_seconds);
                }
            }
            None => {}
        }
    }
    (agents.into(), own)
}

/// Usage of each session: its process and everything it started, except what
/// belongs to another AI running below it.
pub fn usage_by_root(
    processes: &[ProcessSample],
    roots: &[(u32, AgentKind)],
) -> HashMap<u32, Usage> {
    let parents: HashMap<u32, Option<u32>> = processes.iter().map(|p| (p.pid, p.parent)).collect();
    let agents: HashMap<u32, AgentKind> = processes
        .iter()
        .filter_map(|process| Some((process.pid, process.agent()?)))
        .collect();
    let sessions: HashMap<u32, AgentKind> = roots.iter().copied().collect();

    let mut usage: HashMap<u32, Usage> = HashMap::new();
    for process in processes {
        let session = closest(Some(process.pid), &parents, &sessions);
        let agent = closest(Some(process.pid), &parents, &agents);
        if let (Some((pid, kind)), Some((_, closest_kind))) = (session, agent)
            && kind == closest_kind
        {
            usage.entry(pid).or_default().add(process);
        }
    }
    usage
}

fn closest_owner(
    start: Option<u32>,
    parents: &HashMap<u32, Option<u32>>,
    roots: &HashMap<u32, Owner>,
) -> Option<Owner> {
    closest(start, parents, roots).map(|(_, owner)| owner)
}

fn closest<T: Copy>(
    start: Option<u32>,
    parents: &HashMap<u32, Option<u32>>,
    roots: &HashMap<u32, T>,
) -> Option<(u32, T)> {
    let mut current = start;
    // Bounded: a pid reused between readings could form a cycle.
    for _ in 0..parents.len() {
        let pid = current?;
        if let Some(owner) = roots.get(&pid) {
            return Some((pid, *owner));
        }
        current = parents.get(&pid).copied().flatten();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN: u32 = 900;

    fn process(pid: u32, parent: u32, command: &str) -> ProcessSample {
        let command: Vec<String> = command.split(' ').map(str::to_owned).collect();
        ProcessSample {
            pid,
            parent: Some(parent),
            name: command[0].rsplit('/').next().unwrap().to_owned(),
            command,
            cpu: 1.0,
            memory: 10,
            run_seconds: u64::from(pid),
        }
    }

    fn agent(processes: &[ProcessSample], kind: AgentKind) -> AgentUsage {
        let (agents, _) = attribute(processes, OWN);
        agents.into_iter().find(|agent| agent.kind == kind).unwrap()
    }

    #[test]
    fn children_count_for_the_agent_that_started_them() {
        let processes = [
            process(1, 0, "systemd"),
            process(2, 1, "claude"),
            process(3, 2, "zsh"),
            process(4, 3, "cargo build"),
            process(5, 1, "firefox"),
        ];
        let claude = agent(&processes, AgentKind::Claude);
        assert_eq!(claude.usage.processes, 3);
        assert_eq!(claude.usage.cpu, 3.0);
        assert_eq!(claude.sessions, 1);
        assert_eq!(claude.longest_seconds, 4);
    }

    #[test]
    fn nested_agent_owns_its_own_usage() {
        let processes = [
            process(2, 1, "claude"),
            process(3, 2, "codex"),
            process(4, 3, "codex-code-mode"),
        ];
        assert_eq!(agent(&processes, AgentKind::Claude).usage.processes, 1);
        let codex = agent(&processes, AgentKind::Codex);
        assert_eq!((codex.usage.processes, codex.sessions), (2, 1));
    }

    #[test]
    fn finds_agents_run_by_an_interpreter() {
        let processes = [process(2, 1, "/usr/bin/node --no-warnings /opt/bin/gemini")];
        assert_eq!(agent(&processes, AgentKind::Gemini).sessions, 1);
    }

    #[test]
    fn mentioning_an_agent_does_not_make_a_process_one() {
        let processes = [
            process(2, 1, "vim claude"),
            process(3, 1, "/usr/bin/node server.js claude"),
        ];
        assert_eq!(agent(&processes, AgentKind::Claude).usage.processes, 0);
    }

    #[test]
    fn own_usage_is_never_blamed_on_the_agent_that_launched_it() {
        let processes = [
            process(2, 1, "claude"),
            process(OWN, 2, "sinapse"),
            process(901, OWN, "WebKitWebProcess"),
        ];
        let (_, own) = attribute(&processes, OWN);
        assert_eq!(own.processes, 2);
        assert_eq!(agent(&processes, AgentKind::Claude).usage.processes, 1);
    }

    #[test]
    fn each_session_gets_only_its_own_processes() {
        let processes = [
            process(2, 1, "claude"),
            process(3, 2, "cargo build"),
            process(4, 1, "claude"),
            process(5, 4, "codex"),
            process(6, 5, "codex-code-mode"),
        ];
        let roots = [(2, AgentKind::Claude), (4, AgentKind::Claude)];
        let usage = usage_by_root(&processes, &roots);
        assert_eq!(usage[&2].processes, 2);
        assert_eq!(usage[&4].processes, 1);
    }

    #[test]
    fn parent_cycle_does_not_hang() {
        let processes = [process(2, 3, "a"), process(3, 2, "b")];
        assert_eq!(attribute(&processes, OWN).1, Usage::default());
    }
}
