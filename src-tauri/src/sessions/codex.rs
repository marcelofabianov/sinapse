//! Codex sessions: each running process keeps its rollout files open, one per
//! thread, and subagents are threads with a parent. Internal formats, not an API.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::value::RawValue;

use super::follow::{Follower, LineSink};
use super::{Session, SessionState};
use crate::metrics::{AgentKind, sysfs::children};

const SKILL_FILE: &str = "/SKILL.md";

#[derive(Deserialize)]
struct Line<'a> {
    #[serde(rename = "type")]
    kind: String,
    #[serde(borrow)]
    payload: Option<Payload<'a>>,
}

#[derive(Deserialize)]
struct Payload<'a> {
    #[serde(rename = "type")]
    kind: Option<String>,
    id: Option<String>,
    cwd: Option<String>,
    parent_thread_id: Option<String>,
    thread_source: Option<String>,
    git: Option<Git>,
    model: Option<String>,
    effort: Option<String>,
    started_at: Option<u64>,
    info: Option<TokenInfo>,
    rate_limits: Option<RateLimits>,
    name: Option<String>,
    call_id: Option<String>,
    #[serde(borrow)]
    input: Option<&'a RawValue>,
    #[serde(borrow)]
    arguments: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct Git {
    branch: Option<String>,
}

#[derive(Deserialize)]
struct TokenInfo {
    last_token_usage: Option<Tokens>,
    total_token_usage: Option<Tokens>,
    model_context_window: Option<u64>,
}

#[derive(Deserialize)]
struct Tokens {
    input_tokens: u64,
    output_tokens: u64,
}

#[derive(Deserialize)]
struct RateLimits {
    primary: Option<RateLimit>,
}

#[derive(Deserialize)]
struct RateLimit {
    used_percent: f32,
}

#[derive(Default)]
struct Rollout {
    id: Option<String>,
    parent: Option<String>,
    source: Option<String>,
    directory: String,
    branch: Option<String>,
    model: Option<String>,
    effort: Option<String>,
    working_since: Option<u64>,
    context_tokens: Option<u64>,
    context_window: Option<u64>,
    output_tokens: u64,
    limit_percent: Option<f32>,
    pending_tools: Vec<(String, String)>,
    skills: BTreeSet<String>,
}

impl LineSink for Rollout {
    fn line(&mut self, line: &[u8]) {
        let Ok(Line {
            kind,
            payload: Some(payload),
        }) = serde_json::from_slice::<Line>(line)
        else {
            return;
        };
        match kind.as_str() {
            // A subagent may carry a copy of its parent's header after its own.
            "session_meta" if self.id.is_none() => self.header(payload),
            "turn_context" => {
                self.directory = payload.cwd.unwrap_or_else(|| self.directory.clone());
                self.model = payload.model.or(self.model.take());
                self.effort = payload.effort.or(self.effort.take());
            }
            "event_msg" => self.event(payload),
            "response_item" => self.item(payload),
            _ => {}
        }
    }
}

impl Rollout {
    fn header(&mut self, payload: Payload) {
        self.id = payload.id;
        self.parent = payload.parent_thread_id;
        self.source = payload.thread_source;
        self.directory = payload.cwd.unwrap_or_default();
        self.branch = payload.git.and_then(|git| git.branch);
    }

    fn event(&mut self, payload: Payload) {
        match payload.kind.as_deref() {
            Some("task_started") => {
                self.working_since = Some(payload.started_at.unwrap_or_default() * 1_000);
                self.pending_tools.clear();
            }
            Some("task_complete" | "turn_aborted") => self.working_since = None,
            Some("token_count") => {
                if let Some(info) = payload.info {
                    self.context_window = info.model_context_window.or(self.context_window);
                    self.context_tokens = info
                        .last_token_usage
                        .map(|tokens| tokens.input_tokens + tokens.output_tokens)
                        .or(self.context_tokens);
                    self.output_tokens = info
                        .total_token_usage
                        .map_or(self.output_tokens, |tokens| tokens.output_tokens);
                }
                self.limit_percent = payload
                    .rate_limits
                    .and_then(|limits| limits.primary)
                    .map(|limit| limit.used_percent)
                    .or(self.limit_percent);
            }
            _ => {}
        }
    }

    fn item(&mut self, payload: Payload) {
        let kind = payload.kind.unwrap_or_default();
        if kind.ends_with("_call_output") {
            self.pending_tools
                .retain(|(id, _)| Some(id) != payload.call_id.as_ref());
        } else if let (true, Some(id), Some(name)) =
            (kind.ends_with("_call"), payload.call_id, payload.name)
        {
            self.pending_tools.push((id, name));
            if let Some(input) = payload.input.or(payload.arguments) {
                self.skills.extend(skills_opened(input.get()));
            }
        }
    }

    fn is_working(&self) -> bool {
        self.working_since.is_some()
    }
}

/// Codex has no skill event: using one means opening `<name>/SKILL.md`.
fn skills_opened(input: &str) -> impl Iterator<Item = String> + '_ {
    input.match_indices(SKILL_FILE).filter_map(|(end, _)| {
        let is_name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
        let name = input[..end].rsplit(|c| !is_name(c)).next()?;
        (!name.is_empty()).then(|| name.to_owned())
    })
}

#[derive(Default)]
struct Titles(HashMap<String, String>);

#[derive(Deserialize)]
struct TitleLine {
    id: String,
    thread_name: String,
}

impl LineSink for Titles {
    fn line(&mut self, line: &[u8]) {
        if let Ok(title) = serde_json::from_slice::<TitleLine>(line) {
            self.0.insert(title.id, title.thread_name);
        }
    }
}

pub struct CodexSessions {
    rollouts_dir: PathBuf,
    titles: Follower<Titles>,
    rollouts: HashMap<PathBuf, Follower<Rollout>>,
}

impl CodexSessions {
    pub fn new(home: &Path) -> Self {
        let config = home.join(".codex");
        Self {
            rollouts_dir: config.join("sessions"),
            titles: Follower::new(config.join("session_index.jsonl")),
            rollouts: HashMap::new(),
        }
    }

    pub fn poll(&mut self, alive: &[u32]) -> Vec<Session> {
        let open: Vec<(u32, Vec<PathBuf>)> = alive
            .iter()
            .map(|pid| (*pid, self.open_rollouts(*pid)))
            .collect();
        self.poll_files(&open)
    }

    fn open_rollouts(&self, pid: u32) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = children(format!("/proc/{pid}/fd"))
            .iter()
            .filter_map(|fd| fs::read_link(fd).ok())
            .filter(|path| {
                path.starts_with(&self.rollouts_dir)
                    && path
                        .extension()
                        .is_some_and(|extension| extension == "jsonl")
            })
            .collect();
        files.sort();
        files.dedup();
        files
    }

    fn poll_files(&mut self, open: &[(u32, Vec<PathBuf>)]) -> Vec<Session> {
        self.titles.poll();
        self.rollouts
            .retain(|path, _| open.iter().any(|(_, files)| files.contains(path)));
        for path in open.iter().flat_map(|(_, files)| files) {
            self.rollouts
                .entry(path.clone())
                .or_insert_with(|| Follower::new(path))
                .poll();
        }
        open.iter()
            .flat_map(|(pid, files)| {
                let threads: Vec<&Rollout> = files
                    .iter()
                    .filter_map(|path| Some(&self.rollouts.get(path)?.state))
                    .collect();
                threads
                    .iter()
                    .filter(|thread| thread.id.is_some() && thread.parent.is_none())
                    .map(|root| self.session(*pid, root, &threads))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn session(&self, pid: u32, root: &Rollout, threads: &[&Rollout]) -> Session {
        let id = root.id.clone().unwrap_or_default();
        let subagents = descendants(&id, threads);
        let mut skills = root.skills.clone();
        for subagent in &subagents {
            skills.extend(subagent.skills.iter().cloned());
        }
        let state = if root.is_working() {
            SessionState::Working
        } else {
            SessionState::Idle
        };
        Session {
            kind: AgentKind::Codex,
            pid,
            state,
            state_since: root.working_since,
            directory: root.directory.clone(),
            title: self.titles.state.0.get(&id).cloned(),
            branch: root.branch.clone(),
            model: root.model.clone(),
            effort: root.effort.clone(),
            tool: root
                .pending_tools
                .last()
                .map(|(_, name)| name.clone())
                .filter(|_| root.is_working()),
            context_tokens: root.context_tokens,
            context_window: root.context_window,
            output_tokens: root.output_tokens,
            limit_percent: root.limit_percent,
            skills: skills.into_iter().collect(),
            subagents_active: subagents
                .iter()
                .filter(|thread| thread.is_working())
                .count() as u32,
            subagents_total: subagents.len() as u32,
            mcp: None,
            usage: Default::default(),
            limits: Default::default(),
            id,
        }
    }
}

/// Subagents may open their own. Codex's internal reviewer is not one of them.
fn descendants<'a>(root: &str, threads: &[&'a Rollout]) -> Vec<&'a Rollout> {
    let mut family = vec![root.to_owned()];
    let mut found: Vec<&Rollout> = Vec::new();
    // Files are in creation order, so a parent always comes before its children.
    for thread in threads {
        let (Some(id), Some(parent)) = (&thread.id, &thread.parent) else {
            continue;
        };
        if family.contains(parent) && thread.source.as_deref() == Some("subagent") {
            family.push(id.clone());
            found.push(thread);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(id: &str, parent: &str, source: &str) -> String {
        format!(
            r#"{{"type":"session_meta","payload":{{"id":"{id}","parent_thread_id":{parent},"thread_source":"{source}","cwd":"/p","git":{{"branch":"main"}}}}}}"#
        )
    }

    const STARTED: &str =
        r#"{"type":"event_msg","payload":{"type":"task_started","started_at":5}}"#;
    const DONE: &str = r#"{"type":"event_msg","payload":{"type":"task_complete","started_at":5}}"#;

    #[test]
    fn builds_a_session_with_its_subagents() {
        let home = tempfile::tempdir().unwrap();
        fs::create_dir_all(home.path().join(".codex")).unwrap();
        fs::write(
            home.path().join(".codex/session_index.jsonl"),
            "{\"id\":\"root\",\"thread_name\":\"Tarefa\"}\n",
        )
        .unwrap();
        let write = |name: &str, lines: &[&str]| {
            let path = home.path().join(name);
            fs::write(&path, lines.join("\n") + "\n").unwrap();
            path
        };
        let tokens = r#"{"type":"event_msg","payload":{"type":"token_count","info":{"last_token_usage":{"input_tokens":90,"output_tokens":10},"total_token_usage":{"input_tokens":500,"output_tokens":70},"model_context_window":1000},"rate_limits":{"primary":{"used_percent":12.0}}}}"#;
        let call = r#"{"type":"response_item","payload":{"type":"custom_tool_call","call_id":"c1","name":"exec","input":"cat /s/tdd/SKILL.md"}}"#;
        let files = vec![
            write("1", &[&meta("root", "null", "user"), STARTED, tokens, call]),
            write("2", &[&meta("a", "\"root\"", "subagent"), STARTED]),
            write("3", &[&meta("b", "\"a\"", "subagent"), STARTED, DONE]),
            write("4", &[&meta("c", "\"root\"", "guardian_review"), STARTED]),
        ];

        let found = CodexSessions::new(home.path()).poll_files(&[(9, files)]);
        assert_eq!(found.len(), 1);
        let session = &found[0];
        assert_eq!(session.title.as_deref(), Some("Tarefa"));
        assert_eq!(session.state, SessionState::Working);
        assert_eq!(session.state_since, Some(5_000));
        assert_eq!(session.tool.as_deref(), Some("exec"));
        assert_eq!(session.skills, ["tdd"]);
        assert_eq!(
            (session.context_tokens, session.output_tokens),
            (Some(100), 70)
        );
        assert_eq!((session.subagents_active, session.subagents_total), (1, 2));
    }

    #[test]
    fn finds_every_skill_name_in_a_command() {
        let input = r#""sed -n 1p /a/golang-testing/SKILL.md && cat \"$X/tdd/SKILL.md\" SKILL.md""#;
        let names: Vec<_> = skills_opened(input).collect();
        assert_eq!(names, ["golang-testing", "tdd"]);
    }
}
