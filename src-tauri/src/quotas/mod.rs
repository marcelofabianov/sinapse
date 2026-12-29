//! How much of the subscription each tool has used, from what the tools already
//! keep on this computer. Only `refresh_codex` uses the network.

mod codex;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::metrics::AgentKind;
pub use codex::refresh as refresh_codex;

/// Where the status line of Claude Code leaves its data: a file of Sinapse,
/// explained in the README, or the one kept by a Herdr plugin.
const CLAUDE_FILES: [&str; 2] = [
    ".local/state/sinapse/claude-limits.json",
    ".local/state/herdr/plugins/herdr-agent-usage/claude-statusline.observation.json",
];

/// Readings of the same window may differ by a few seconds in its end.
const SAME_WINDOW_MS: u64 = 60_000;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Quota {
    pub kind: AgentKind,
    pub windows: Vec<Window>,
    /// Milliseconds since the Unix epoch. `None` without any data yet.
    pub observed_at: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    pub minutes: u32,
    pub used_percent: f32,
    /// Milliseconds since the Unix epoch.
    pub resets_at: u64,
}

pub struct QuotaReader {
    home: PathBuf,
    claude: Quota,
    codex: Quota,
    /// When each file was last read, to skip those that did not change.
    read_at: HashMap<PathBuf, SystemTime>,
}

impl QuotaReader {
    pub fn new(home: &Path) -> Self {
        let empty = |kind| Quota {
            kind,
            windows: Vec::new(),
            observed_at: None,
        };
        Self {
            home: home.to_owned(),
            claude: empty(AgentKind::Claude),
            codex: empty(AgentKind::Codex),
            read_at: HashMap::new(),
        }
    }

    /// Tools that are not installed are left out.
    pub fn poll(&mut self) -> Vec<Quota> {
        for file in CLAUDE_FILES {
            let path = self.home.join(file);
            if let Some((windows, modified)) = read_claude(&path) {
                self.claude.merge(windows, modified);
            }
        }
        for (path, modified) in codex::newest_files(&self.home) {
            if self.read_at.insert(path.clone(), modified) != Some(modified)
                && let Some(windows) = codex::read_file(&path)
            {
                self.codex.merge(windows, modified);
            }
        }
        [(".claude", &self.claude), (".codex", &self.codex)]
            .into_iter()
            .filter(|(folder, quota)| {
                quota.observed_at.is_some() || self.home.join(folder).is_dir()
            })
            .map(|(_, quota)| quota.clone())
            .collect()
    }

    /// An answer asked just now is right even when it is lower than before.
    pub fn refreshed(&mut self, windows: Vec<Window>) {
        self.codex.windows = windows;
        self.codex.observed_at = milliseconds(SystemTime::now());
    }
}

impl Quota {
    /// Sessions keep repeating the last value they saw. Usage only grows inside
    /// a window, so the highest value is the most recent one.
    fn merge(&mut self, windows: Vec<Window>, observed: SystemTime) {
        if windows.is_empty() {
            return;
        }
        for new in windows {
            match self.windows.iter_mut().find(|w| w.minutes == new.minutes) {
                None => self.windows.push(new),
                Some(known) => {
                    let same = known.resets_at.abs_diff(new.resets_at) <= SAME_WINDOW_MS;
                    if same && new.used_percent > known.used_percent
                        || !same && new.resets_at > known.resets_at
                    {
                        *known = new;
                    }
                }
            }
        }
        self.windows.sort_by_key(|window| window.minutes);
        self.observed_at = self.observed_at.max(milliseconds(observed));
    }
}

#[derive(Deserialize)]
struct StatusLine {
    rate_limits: Option<ClaudeLimits>,
    payload: Option<Box<StatusLine>>,
}

#[derive(Deserialize)]
struct ClaudeLimits {
    five_hour: Option<ClaudeLimit>,
    seven_day: Option<ClaudeLimit>,
}

#[derive(Deserialize)]
struct ClaudeLimit {
    used_percentage: f32,
    resets_at: u64,
}

fn read_claude(path: &Path) -> Option<(Vec<Window>, SystemTime)> {
    let modified = path.metadata().ok()?.modified().ok()?;
    let status: StatusLine = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    let limits = status
        .rate_limits
        .or_else(|| status.payload.and_then(|payload| payload.rate_limits))?;
    let windows = [(300, limits.five_hour), (10_080, limits.seven_day)]
        .into_iter()
        .filter_map(|(minutes, limit)| {
            let limit = limit?;
            Some(Window {
                minutes,
                used_percent: limit.used_percentage,
                resets_at: limit.resets_at * 1_000,
            })
        })
        .collect();
    Some((windows, modified))
}

fn milliseconds(time: SystemTime) -> Option<u64> {
    let elapsed = time.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(elapsed.as_millis()).ok()
}
