//! Claude Code sessions: `~/.claude/sessions` says which are open, and the
//! transcript of each one says what it is doing. Internal formats, not an API.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::value::RawValue;

use super::follow::{Follower, LineSink};
use super::mcp::McpLogs;
use super::{Session, SessionState};
use crate::metrics::{AgentKind, sysfs::children};

/// Looking for new MCP logs lists whole folders, so it is done less often.
const POLLS_PER_DISCOVERY: u64 = 10;

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OpenSession {
    pid: u32,
    session_id: String,
    cwd: String,
    started_at: u64,
    status: Option<String>,
    status_updated_at: Option<u64>,
    name: Option<String>,
    name_source: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Line<'a> {
    #[serde(borrow)]
    message: Option<Message<'a>>,
    effort: Option<String>,
    git_branch: Option<String>,
    #[serde(default)]
    is_sidechain: bool,
    attribution_skill: Option<String>,
    ai_title: Option<String>,
}

#[derive(Deserialize)]
struct Message<'a> {
    id: Option<String>,
    model: Option<String>,
    usage: Option<TokenUsage>,
    #[serde(borrow)]
    content: Option<&'a RawValue>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct TokenUsage {
    input_tokens: u64,
    cache_read_input_tokens: u64,
    cache_creation_input_tokens: u64,
    output_tokens: u64,
}

#[derive(Deserialize)]
struct Block<'a> {
    #[serde(rename = "type")]
    kind: String,
    id: Option<String>,
    name: Option<String>,
    tool_use_id: Option<String>,
    #[serde(borrow)]
    input: Option<&'a RawValue>,
}

#[derive(Deserialize)]
struct SkillInput {
    skill: String,
}

#[derive(Default)]
struct Transcript {
    title: Option<String>,
    model: Option<String>,
    effort: Option<String>,
    branch: Option<String>,
    context_tokens: Option<u64>,
    output_tokens: u64,
    message_id: Option<String>,
    message_output: u64,
    pending_tools: Vec<(String, String)>,
    skills: BTreeSet<String>,
}

impl LineSink for Transcript {
    fn line(&mut self, line: &[u8]) {
        let Ok(line) = serde_json::from_slice::<Line>(line) else {
            return;
        };
        if line.ai_title.is_some() {
            self.title = line.ai_title;
        }
        if line.is_sidechain {
            return;
        }
        self.skills.extend(line.attribution_skill);
        self.branch = line.git_branch.or(self.branch.take());
        self.effort = line.effort.or(self.effort.take());
        if let Some(message) = line.message {
            self.message(message);
        }
    }
}

impl Transcript {
    fn message(&mut self, message: Message) {
        if let (Some(id), Some(usage)) = (message.id, message.usage) {
            self.tokens(id, &usage);
            self.model = message.model.or(self.model.take());
        }
        // User messages may be plain text, which is not parsed nor kept.
        let blocks = message
            .content
            .and_then(|content| serde_json::from_str::<Vec<Block>>(content.get()).ok());
        for block in blocks.unwrap_or_default() {
            self.block(block);
        }
    }

    /// One message spans several lines that repeat the same usage.
    fn tokens(&mut self, id: String, usage: &TokenUsage) {
        if self.message_id.as_ref() != Some(&id) {
            self.message_id = Some(id);
            self.message_output = 0;
            // A new message only comes after every tool of the previous one.
            self.pending_tools.clear();
        }
        self.output_tokens += usage.output_tokens.saturating_sub(self.message_output);
        self.message_output = self.message_output.max(usage.output_tokens);
        let context =
            usage.input_tokens + usage.cache_read_input_tokens + usage.cache_creation_input_tokens;
        if context > 0 {
            self.context_tokens = Some(context);
        }
    }

    fn block(&mut self, block: Block) {
        match (block.kind.as_str(), block.id, block.name) {
            ("tool_use", Some(id), Some(name)) => {
                if name == "Skill"
                    && let Some(input) = block.input
                    && let Ok(input) = serde_json::from_str::<SkillInput>(input.get())
                {
                    self.skills.insert(input.skill);
                }
                self.pending_tools.push((id, name));
            }
            ("tool_result", ..) => self
                .pending_tools
                .retain(|(id, _)| Some(id) != block.tool_use_id.as_ref()),
            _ => {}
        }
    }
}

#[derive(Deserialize)]
struct SubagentMeta {
    #[serde(default)]
    finished: bool,
}

struct Tracked {
    open: OpenSession,
    transcript_path: PathBuf,
    transcript: Follower<Transcript>,
    mcp: McpLogs,
}

pub struct ClaudeSessions {
    config: PathBuf,
    mcp_cache: PathBuf,
    tracked: HashMap<String, Tracked>,
    polls: u64,
}

impl ClaudeSessions {
    pub fn new(home: &Path) -> Self {
        Self {
            config: home.join(".claude"),
            mcp_cache: home.join(".cache/claude-cli-nodejs"),
            tracked: HashMap::new(),
            polls: 0,
        }
    }

    /// `alive` holds the pids of running Claude processes: a session that
    /// crashed leaves its file behind.
    pub fn poll(&mut self, alive: &[u32]) -> Vec<Session> {
        let discover = self.polls.is_multiple_of(POLLS_PER_DISCOVERY);
        self.polls += 1;
        let files = children(self.config.join("sessions"));
        for open in files.iter().filter_map(|file| read_open_session(file)) {
            self.track(open);
        }
        self.tracked.retain(|_, tracked| {
            let file = format!("{}.json", tracked.open.pid);
            alive.contains(&tracked.open.pid) && files.iter().any(|path| path.ends_with(&file))
        });
        self.tracked
            .values_mut()
            .map(|tracked| {
                if discover {
                    let project = tracked.transcript_path.parent().and_then(Path::file_name);
                    if let Some(project) = project {
                        let cache = self.mcp_cache.join(project);
                        tracked.mcp.discover(&cache, tracked.open.started_at);
                    }
                }
                tracked.read()
            })
            .collect()
    }

    fn track(&mut self, open: OpenSession) {
        // `/clear` and resume change the session of the same process.
        self.tracked
            .retain(|id, tracked| tracked.open.pid != open.pid || *id == open.session_id);
        if let Some(tracked) = self.tracked.get_mut(&open.session_id) {
            tracked.open = open;
            return;
        }
        // The transcript only exists after the first message.
        let name = format!("{}.jsonl", open.session_id);
        let path = children(self.config.join("projects"))
            .into_iter()
            .map(|project| project.join(&name))
            .find(|path| path.exists());
        let Some(path) = path else { return };
        let tracked = Tracked {
            transcript: Follower::new(&path),
            transcript_path: path,
            mcp: McpLogs::default(),
            open,
        };
        self.tracked
            .insert(tracked.open.session_id.clone(), tracked);
    }
}

impl Tracked {
    fn read(&mut self) -> Session {
        self.transcript.poll();
        self.mcp.poll();
        let transcript = &self.transcript.state;
        let state = match self.open.status.as_deref() {
            Some("busy") => SessionState::Working,
            Some("waiting") => SessionState::Waiting,
            _ => SessionState::Idle,
        };
        let chosen_name = self
            .open
            .name
            .clone()
            .filter(|_| self.open.name_source.as_deref() != Some("auto"));
        let (subagents_active, subagents_total) = self.subagents();
        Session {
            id: self.open.session_id.clone(),
            kind: AgentKind::Claude,
            pid: self.open.pid,
            state,
            state_since: self.open.status_updated_at,
            directory: self.open.cwd.clone(),
            title: chosen_name
                .or_else(|| transcript.title.clone())
                .or_else(|| self.open.name.clone()),
            branch: transcript.branch.clone(),
            model: transcript.model.clone(),
            effort: transcript.effort.clone(),
            tool: transcript
                .pending_tools
                .last()
                .map(|(_, name)| name.clone())
                .filter(|_| state != SessionState::Idle),
            context_tokens: transcript.context_tokens,
            context_window: None,
            output_tokens: transcript.output_tokens,
            limit_percent: None,
            skills: transcript.skills.iter().cloned().collect(),
            subagents_active,
            subagents_total,
            mcp: Some(self.mcp.servers(&self.open.session_id)),
            usage: Default::default(),
            limits: Default::default(),
        }
    }

    fn subagents(&self) -> (u32, u32) {
        let dir = self.transcript_path.with_extension("").join("subagents");
        let finished: Vec<bool> = children(dir)
            .iter()
            .filter(|path| path.to_string_lossy().ends_with(".meta.json"))
            .filter_map(|path| serde_json::from_slice(&fs::read(path).ok()?).ok())
            .map(|meta: SubagentMeta| meta.finished)
            .collect();
        let active = finished.iter().filter(|finished| !**finished).count();
        (active as u32, finished.len() as u32)
    }
}

fn read_open_session(path: &Path) -> Option<OpenSession> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn transcript(lines: &[&str]) -> Transcript {
        let mut transcript = Transcript::default();
        for line in lines {
            transcript.line(line.as_bytes());
        }
        transcript
    }

    const TOOL: &str = r#"{"type":"assistant","effort":"high","gitBranch":"main","message":{"id":"m1","model":"model-a","usage":{"input_tokens":10,"cache_read_input_tokens":90,"output_tokens":50},"content":[{"type":"tool_use","id":"t1","name":"Bash","input":{"command":"x"}}]}}"#;

    #[test]
    fn repeated_lines_of_a_message_count_tokens_once() {
        let state = transcript(&[TOOL, TOOL]);
        assert_eq!(state.output_tokens, 50);
        assert_eq!(state.context_tokens, Some(100));
        assert_eq!(state.model.as_deref(), Some("model-a"));
        assert_eq!(state.effort.as_deref(), Some("high"));
    }

    #[test]
    fn tool_is_pending_until_its_result() {
        assert_eq!(transcript(&[TOOL]).pending_tools[0].1, "Bash");
        let result = r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"ok"}]}}"#;
        assert!(transcript(&[TOOL, result]).pending_tools.is_empty());
    }

    #[test]
    fn collects_skills_without_repeating() {
        let skill = r#"{"type":"assistant","attributionSkill":"tdd","message":{"id":"m2","usage":{},"content":[{"type":"tool_use","id":"t2","name":"Skill","input":{"skill":"dataviz"}}]}}"#;
        let skills = transcript(&[skill, skill]).skills;
        assert_eq!(skills.into_iter().collect::<Vec<_>>(), ["dataviz", "tdd"]);
    }

    #[test]
    fn unknown_or_broken_lines_are_ignored() {
        let state = transcript(&["not json", r#"{"type":"new","message":"text"}"#, TOOL]);
        assert_eq!(state.output_tokens, 50);
    }

    #[test]
    fn finds_open_sessions_and_drops_dead_ones() {
        let home = tempfile::tempdir().unwrap();
        let claude = home.path().join(".claude");
        let subagents = claude.join("projects/-p/s1/subagents");
        fs::create_dir_all(&subagents).unwrap();
        fs::create_dir_all(claude.join("sessions")).unwrap();
        fs::write(claude.join("projects/-p/s1.jsonl"), format!("{TOOL}\n")).unwrap();
        fs::write(subagents.join("agent-1.meta.json"), r#"{"finished":true}"#).unwrap();
        fs::write(subagents.join("agent-2.meta.json"), "{}").unwrap();
        fs::write(
            claude.join("sessions/7.json"),
            r#"{"pid":7,"sessionId":"s1","cwd":"/p","startedAt":1,"status":"busy"}"#,
        )
        .unwrap();

        let mut sessions = ClaudeSessions::new(home.path());
        let found = sessions.poll(&[7]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].state, SessionState::Working);
        assert_eq!(found[0].tool.as_deref(), Some("Bash"));
        assert_eq!(
            (found[0].subagents_active, found[0].subagents_total),
            (1, 2)
        );
        assert!(sessions.poll(&[]).is_empty());
    }
}
