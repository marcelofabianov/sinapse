//! Worktrees and pending work of the projects that have an open session.
//! Read-only: no lock, no write and no network. Files are counted, never named.

mod command;
mod status;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;

use crate::sessions::{Session, SessionState};
use command::git;
use status::{Entry, github_repository, parse_lines, parse_status, parse_worktrees};

/// Closing a session to open it again must not raise an alert.
const RISK_AFTER_MS: u64 = 60 * 60 * 1_000;

/// First one found is the base. The remote copy wins because it is what a pull
/// request will be compared to.
const BASES: [&str; 6] = [
    "origin/develop",
    "origin/main",
    "origin/master",
    "develop",
    "main",
    "master",
];

const OPERATIONS: [(&str, Operation); 5] = [
    ("rebase-merge", Operation::Rebase),
    ("rebase-apply", Operation::Rebase),
    ("MERGE_HEAD", Operation::Merge),
    ("CHERRY_PICK_HEAD", Operation::CherryPick),
    ("REVERT_HEAD", Operation::Revert),
];

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub name: String,
    pub directory: PathBuf,
    /// "owner/name", when the remote is on GitHub.
    pub repository: Option<String>,
    /// Branch the others are compared to, as of the last fetch.
    pub base: Option<String>,
    /// Git keeps one stash list for all the worktrees.
    pub stashes: u32,
    pub worktrees: Vec<Worktree>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Worktree {
    pub directory: PathBuf,
    pub is_main: bool,
    /// `None` on a detached HEAD.
    pub branch: Option<String>,
    pub sessions: Vec<String>,
    /// `None` when Git could not answer in time.
    pub changes: Option<Changes>,
    pub operation: Option<Operation>,
    /// `None` when the repository has no remote.
    pub unpushed: Option<u32>,
    pub ahead: Option<u32>,
    pub behind: Option<u32>,
    /// Milliseconds since the Unix epoch.
    pub last_commit_at: Option<u64>,
    /// Most serious first.
    pub alerts: Vec<Alert>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Changes {
    pub added_lines: u32,
    pub removed_lines: u32,
    pub new_files: u32,
    pub modified_files: u32,
    pub conflicts: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Operation {
    Merge,
    Rebase,
    CherryPick,
    Revert,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Alert {
    /// Two or more sessions working here at the same time.
    SharedFolder,
    Conflict,
    /// A merge, rebase or similar stopped halfway, without conflicts left.
    Unfinished,
    /// Work not committed or not pushed, and nobody here for a while.
    AtRisk,
    /// The folder is gone, but Git still lists it.
    Missing,
}

#[derive(Default)]
pub struct GitReader {
    /// When a session was last seen in each worktree.
    last_used: HashMap<PathBuf, u64>,
}

/// Git before 2.36, as in Ubuntu 22.04, has no `-z` here and ends each field
/// with a line break.
fn list_worktrees(directory: &Path) -> Option<String> {
    git(directory, &["worktree", "list", "--porcelain", "-z"]).or_else(|| {
        let lines = git(directory, &["worktree", "list", "--porcelain"])?;
        Some(lines.replace('\n', "\0"))
    })
}

impl GitReader {
    /// `now` is in milliseconds since the Unix epoch.
    pub fn read(&mut self, sessions: &[Session], now: u64) -> Vec<Project> {
        let mut entries: BTreeMap<PathBuf, Vec<Entry>> = BTreeMap::new();
        let mut places: Vec<(PathBuf, &Session)> = Vec::new();
        for session in sessions {
            // Git answers with the real path, so links are resolved first.
            let Ok(directory) = Path::new(&session.directory).canonicalize() else {
                continue;
            };
            if places.iter().all(|(known, _)| *known != directory) {
                let list = parse_worktrees(&list_worktrees(&directory).unwrap_or_default());
                if let Some(first) = list.first() {
                    entries.entry(first.directory.clone()).or_insert(list);
                }
            }
            places.push((directory, session));
        }
        let projects: Vec<Project> = entries
            .into_iter()
            .map(|(directory, entries)| self.project(directory, &entries, &places, now))
            .collect();
        self.last_used.retain(|used, _| {
            projects
                .iter()
                .any(|project| project.worktrees.iter().any(|tree| tree.directory == *used))
        });
        projects
    }

    fn project(
        &mut self,
        directory: PathBuf,
        entries: &[Entry],
        places: &[(PathBuf, &Session)],
        now: u64,
    ) -> Project {
        let base = find_base(&directory);
        let has_remote = git(&directory, &["for-each-ref", "--count=1", "refs/remotes"])
            .is_some_and(|text| !text.is_empty());
        let count_stashes = ["rev-list", "--walk-reflogs", "--count", "refs/stash", "--"];
        let stashes = number(git(&directory, &count_stashes)).unwrap_or_default();
        let worktrees = entries
            .iter()
            .map(|entry| {
                let here: Vec<&Session> = places
                    .iter()
                    .filter(|(place, _)| owner(place, entries) == Some(entry))
                    .map(|(_, session)| *session)
                    .collect();
                if !here.is_empty() {
                    self.last_used.insert(entry.directory.clone(), now);
                }
                let mut worktree = read_worktree(entry, base.as_deref(), has_remote);
                worktree.sessions = here.iter().map(|session| session.id.clone()).collect();
                worktree.alerts = self.alerts(entry, &worktree, &here, now);
                worktree
            })
            .collect();
        Project {
            name: directory
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            repository: git(&directory, &["remote", "get-url", "origin"])
                .and_then(|url| github_repository(&url)),
            directory,
            base,
            stashes,
            worktrees,
        }
    }

    fn alerts(
        &self,
        entry: &Entry,
        worktree: &Worktree,
        sessions: &[&Session],
        now: u64,
    ) -> Vec<Alert> {
        if !entry.directory.exists() {
            // A locked one may be in a drive that is not connected.
            return if entry.locked {
                vec![]
            } else {
                vec![Alert::Missing]
            };
        }
        let working = sessions
            .iter()
            .filter(|session| session.state == SessionState::Working)
            .count();
        let changes = worktree.changes.unwrap_or_default();
        let pending = changes != Changes::default() || worktree.unpushed.is_some_and(|n| n > 0);
        let last_used = self.last_used.get(&entry.directory).copied();
        let idle_since = last_used.max(last_git_activity(&entry.directory));
        let abandoned = sessions.is_empty()
            && idle_since.is_some_and(|since| now.saturating_sub(since) >= RISK_AFTER_MS);
        [
            (working > 1, Alert::SharedFolder),
            (changes.conflicts > 0, Alert::Conflict),
            (
                changes.conflicts == 0 && worktree.operation.is_some(),
                Alert::Unfinished,
            ),
            (pending && abandoned, Alert::AtRisk),
        ]
        .into_iter()
        .filter_map(|(applies, alert)| applies.then_some(alert))
        .collect()
    }
}

/// A worktree may live inside another one, so the deepest folder wins.
fn owner<'a>(place: &Path, entries: &'a [Entry]) -> Option<&'a Entry> {
    entries
        .iter()
        .filter(|entry| place.starts_with(&entry.directory))
        .max_by_key(|entry| entry.directory.components().count())
}

fn find_base(directory: &Path) -> Option<String> {
    BASES
        .iter()
        .find(|name| git(directory, &["rev-parse", "--verify", "--quiet", name]).is_some())
        .map(|name| (*name).to_owned())
}

/// Returns the worktree, still without sessions and alerts.
fn read_worktree(entry: &Entry, base: Option<&str>, has_remote: bool) -> Worktree {
    let directory = &entry.directory;
    let mut worktree = Worktree {
        directory: directory.clone(),
        is_main: entry.is_main,
        ..Worktree::default()
    };
    let status = git(
        directory,
        &[
            "status",
            "--porcelain=v2",
            "--branch",
            "--untracked-files=all",
            "--ignore-submodules=dirty",
        ],
    );
    let Some(status) = status.as_deref().map(parse_status) else {
        return worktree;
    };
    let lines = git(
        directory,
        &[
            "diff",
            "--numstat",
            "--no-ext-diff",
            "--no-textconv",
            "HEAD",
        ],
    );
    let (added_lines, removed_lines) = parse_lines(&lines.unwrap_or_default());
    worktree.changes = Some(Changes {
        added_lines,
        removed_lines,
        ..status.changes
    });
    worktree.branch = status.branch;
    worktree.operation = git_dir(directory).and_then(|dir| {
        OPERATIONS
            .iter()
            .find(|(file, _)| dir.join(file).exists())
            .map(|(_, operation)| *operation)
    });
    if has_remote {
        worktree.unpushed = number(git(
            directory,
            &["rev-list", "--count", "HEAD", "--not", "--remotes"],
        ));
    }
    if let Some(base) = base {
        let range = format!("{base}...HEAD");
        let counts = git(directory, &["rev-list", "--left-right", "--count", &range]);
        if let Some((behind, ahead)) = counts.as_deref().and_then(|text| text.split_once('\t')) {
            worktree.behind = behind.trim().parse().ok();
            worktree.ahead = ahead.trim().parse().ok();
        }
    }
    let seconds: Option<u64> = number(git(directory, &["log", "-1", "--format=%ct"]));
    worktree.last_commit_at = seconds.map(|seconds| seconds * 1_000);
    worktree
}

fn number<T: std::str::FromStr>(text: Option<String>) -> Option<T> {
    text?.trim().parse().ok()
}

fn git_dir(directory: &Path) -> Option<PathBuf> {
    let path = git(directory, &["rev-parse", "--absolute-git-dir"])?;
    Some(PathBuf::from(path.trim_end_matches('\n')))
}

/// Last commit, checkout or `git add`, for worktrees Sinapse never saw in use.
fn last_git_activity(directory: &Path) -> Option<u64> {
    let dir = git_dir(directory)?;
    ["index", "logs/HEAD"]
        .iter()
        .filter_map(|file| {
            let modified = dir.join(file).metadata().ok()?.modified().ok()?;
            let elapsed = modified.duration_since(UNIX_EPOCH).ok()?;
            u64::try_from(elapsed.as_millis()).ok()
        })
        .max()
}
