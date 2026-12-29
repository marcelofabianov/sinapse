//! Parsing of what Git prints for machines.

use std::path::PathBuf;

use super::Changes;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub branch: Option<String>,
    pub stashes: u32,
    pub changes: Changes,
}

/// `git status --porcelain=v2 --branch --show-stash`.
pub fn parse_status(text: &str) -> Status {
    let mut status = Status::default();
    for line in text.lines() {
        let (kind, rest) = line.split_once(' ').unwrap_or((line, ""));
        match kind {
            "#" => header(&mut status, rest),
            "?" => status.changes.new_files += 1,
            "u" => status.changes.conflicts += 1,
            // The two letters are the staged and the unstaged state.
            "1" | "2" => {
                let state = rest.split(' ').next().unwrap_or_default();
                if state.contains('A') {
                    status.changes.new_files += 1;
                } else {
                    status.changes.modified_files += 1;
                }
            }
            _ => {}
        }
    }
    status
}

fn header(status: &mut Status, text: &str) {
    match text.split_once(' ') {
        Some(("branch.head", name)) if name != "(detached)" => {
            status.branch = Some(name.to_owned());
        }
        Some(("stash", count)) => status.stashes = count.parse().unwrap_or_default(),
        _ => {}
    }
}

/// `git diff --numstat`. Binary files come with "-" and have no lines to add.
pub fn parse_lines(text: &str) -> (u32, u32) {
    text.lines().fold((0, 0), |(added, removed), line| {
        let mut columns = line.split('\t').map(|column| column.parse().unwrap_or(0));
        let mut next = || columns.next().unwrap_or(0);
        (added + next(), removed + next())
    })
}

#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    pub directory: PathBuf,
    pub is_main: bool,
    pub locked: bool,
}

/// `git worktree list --porcelain -z`: the main one comes first. A bare
/// repository has no files of its own, so it is not a place to work in.
pub fn parse_worktrees(text: &str) -> Vec<Entry> {
    text.split("\0\0")
        .enumerate()
        .filter_map(|(index, block)| {
            let mut fields = block.split('\0').filter(|field| !field.is_empty());
            let directory = fields.next()?.strip_prefix("worktree ")?.into();
            let fields: Vec<&str> = fields.collect();
            (!fields.contains(&"bare")).then(|| Entry {
                directory,
                is_main: index == 0,
                locked: fields.iter().any(|field| field.starts_with("locked")),
            })
        })
        .collect()
}

/// "owner/name" of a GitHub address. SSH settings with one account per host use
/// names such as "github.com-work". Credentials in the address are dropped.
pub fn github_repository(url: &str) -> Option<String> {
    let url = url.trim();
    let address = match url.split_once("://") {
        Some((_, rest)) => rest.to_owned(),
        None => url.replacen(':', "/", 1),
    };
    let (host, path) = address.split_once('/')?;
    let host = host.rsplit('@').next()?;
    if host != "github.com" && !host.starts_with("github.com-") {
        return None;
    }
    let path = path.trim_end_matches('/');
    let (owner, name) = path.strip_suffix(".git").unwrap_or(path).split_once('/')?;
    (!owner.is_empty() && !name.is_empty() && !name.contains('/'))
        .then(|| format!("{owner}/{name}"))
}
