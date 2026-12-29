//! MCP servers of a Claude session, from the connection logs Claude keeps.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::follow::{Follower, LineSink};
use crate::metrics::sysfs::children;

const DIR_PREFIX: &str = "mcp-logs-";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum McpStatus {
    #[default]
    Connecting,
    Connected,
    Failed,
    Closed,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpServer {
    pub name: String,
    pub status: McpStatus,
    pub calls: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    session_id: Option<String>,
    debug: Option<String>,
    error: Option<String>,
}

#[derive(Default)]
pub struct McpLog {
    session_id: Option<String>,
    status: McpStatus,
    calls: u32,
}

impl LineSink for McpLog {
    fn line(&mut self, line: &[u8]) {
        let Ok(entry) = serde_json::from_slice::<Entry>(line) else {
            return;
        };
        if self.session_id.is_none() {
            self.session_id = entry.session_id;
        }
        let text = entry.debug.or(entry.error).unwrap_or_default();
        if text.starts_with("Calling MCP tool") {
            self.calls += 1;
        } else if text.starts_with("Starting connection") {
            self.status = McpStatus::Connecting;
        } else if text.starts_with("Successfully connected") {
            self.status = McpStatus::Connected;
        } else if text.starts_with("Connection failed") {
            self.status = McpStatus::Failed;
        } else if text.starts_with("MCP server process exited") {
            self.status = McpStatus::Closed;
        }
    }
}

#[derive(Default)]
pub struct McpLogs {
    files: BTreeMap<PathBuf, Follower<McpLog>>,
}

impl McpLogs {
    /// Finds the logs written since the session started. Older ones are skipped
    /// because the folder keeps every past session of the project.
    pub fn discover(&mut self, project_cache: &Path, started_at_ms: u64) {
        let started = UNIX_EPOCH + Duration::from_millis(started_at_ms);
        for dir in children(project_cache) {
            if server_name(&dir).is_none() {
                continue;
            }
            for file in children(&dir) {
                let recent = file
                    .metadata()
                    .and_then(|meta| meta.modified())
                    .is_ok_and(|modified| modified >= started);
                if recent && !self.files.contains_key(&file) {
                    let follower = Follower::new(&file);
                    self.files.insert(file, follower);
                }
            }
        }
    }

    pub fn poll(&mut self) {
        self.files.values_mut().for_each(Follower::poll);
    }

    /// File names start with the date, so the last one read has the current status.
    pub fn servers(&self, session_id: &str) -> Vec<McpServer> {
        let mut servers: HashMap<String, McpServer> = HashMap::new();
        for (path, follower) in &self.files {
            let log = &follower.state;
            let Some(name) = path.parent().and_then(server_name) else {
                continue;
            };
            if log.session_id.as_deref() != Some(session_id) {
                continue;
            }
            let server = servers.entry(name.clone()).or_insert(McpServer {
                name,
                status: log.status,
                calls: 0,
            });
            server.status = log.status;
            server.calls += log.calls;
        }
        let mut servers: Vec<_> = servers.into_values().collect();
        servers.sort_by(|a, b| a.name.cmp(&b.name));
        servers
    }
}

fn server_name(dir: &Path) -> Option<String> {
    let name = dir.file_name()?.to_str()?.strip_prefix(DIR_PREFIX)?;
    Some(name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(messages: &[&str]) -> McpLog {
        let mut log = McpLog::default();
        for message in messages {
            log.line(format!(r#"{{"debug":"{message}","sessionId":"s1"}}"#).as_bytes());
        }
        log
    }

    #[test]
    fn follows_connection_and_counts_calls() {
        let log = log(&[
            "Starting connection with timeout of 30000ms",
            "Successfully connected (transport: stdio) in 80ms",
            "Calling MCP tool: query-docs",
            "Tool 'query-docs' completed successfully in 729ms",
            "Calling MCP tool: query-docs",
        ]);
        assert_eq!((log.status, log.calls), (McpStatus::Connected, 2));
        assert_eq!(log.session_id.as_deref(), Some("s1"));
    }

    #[test]
    fn reports_failure_and_exit() {
        assert_eq!(
            log(&["Connection failed after 9ms"]).status,
            McpStatus::Failed
        );
        assert_eq!(
            log(&["MCP server process exited cleanly"]).status,
            McpStatus::Closed
        );
    }
}
