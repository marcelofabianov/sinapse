//! Limits of Codex: from its session files, or asked through its app server.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

use serde::Deserialize;

use super::Window;

const TIMEOUT_SECONDS: &str = "20";
/// Limits come with every answer, so the last ones are near the end.
const TAIL_BYTES: u64 = 2 * 1024 * 1024;
const NEWEST_FILES: usize = 3;
/// Folders of package managers that a program opened from the menu does not
/// have in its PATH.
const FOLDERS: [&str; 5] = [
    ".local/bin",
    ".npm-global/bin",
    ".bun/bin",
    ".volta/bin",
    ".local/share/pnpm",
];

#[derive(Deserialize)]
struct Line {
    payload: Payload,
}

#[derive(Deserialize)]
struct Payload {
    rate_limits: Option<Limits>,
}

#[derive(Deserialize)]
struct Answer {
    result: AnswerResult,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnswerResult {
    rate_limits: Limits,
}

#[derive(Deserialize)]
struct Limits {
    #[serde(alias = "limitId")]
    limit_id: Option<String>,
    primary: Option<Limit>,
    secondary: Option<Limit>,
}

#[derive(Deserialize)]
struct Limit {
    #[serde(alias = "usedPercent")]
    used_percent: f32,
    #[serde(alias = "windowDurationMins")]
    window_minutes: Option<u32>,
    #[serde(alias = "resetsAt")]
    resets_at: Option<u64>,
}

impl Limits {
    /// Other products may have limits of their own, with another id.
    fn windows(self) -> Option<Vec<Window>> {
        if self.limit_id.is_some_and(|id| id != "codex") {
            return None;
        }
        let windows = [self.primary, self.secondary]
            .into_iter()
            .flatten()
            .filter_map(|limit| {
                Some(Window {
                    minutes: limit.window_minutes?,
                    used_percent: limit.used_percent,
                    resets_at: limit.resets_at? * 1_000,
                })
            })
            .collect();
        Some(windows)
    }
}

/// Newest session files, whether the session is still open or not.
pub fn newest_files(home: &Path) -> Vec<(PathBuf, SystemTime)> {
    let entries = |dir: &Path| {
        let entries = fs::read_dir(dir).into_iter().flatten().flatten();
        entries.map(|entry| entry.path()).collect::<Vec<_>>()
    };
    // One folder for each year, month and day.
    let mut paths = vec![home.join(".codex/sessions")];
    for _ in 0..4 {
        paths = paths.iter().flat_map(|path| entries(path)).collect();
    }
    let mut files: Vec<(PathBuf, SystemTime)> = paths
        .into_iter()
        .filter_map(|path| {
            let modified = path.metadata().ok()?.modified().ok()?;
            Some((path, modified))
        })
        .collect();
    files.sort_by_key(|(_, modified)| std::cmp::Reverse(*modified));
    files.truncate(NEWEST_FILES);
    files
}

/// Last limits recorded in a session file. The rest of it is dropped unread.
pub fn read_file(path: &Path) -> Option<Vec<Window>> {
    let mut file = File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(TAIL_BYTES)))
        .ok()?;
    let mut tail = Vec::new();
    file.take(TAIL_BYTES).read_to_end(&mut tail).ok()?;
    let needle = br#""rate_limits""#;
    tail.rsplit(|byte| *byte == b'\n')
        .filter(|line| line.windows(needle.len()).any(|part| part == needle))
        .find_map(|line| {
            let line: Line = serde_json::from_slice(line).ok()?;
            line.payload.rate_limits?.windows()
        })
}

/// Asks Codex itself. It opens no conversation and spends no tokens.
pub fn refresh(home: &Path) -> Result<Vec<Window>, String> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let folder = folder(home, &path).ok_or("Não encontrei o comando codex.")?;
    ask(&folder, &path)
        .ok_or_else(|| "O Codex não informou os limites. Confira a internet e o login dele.".into())
}

fn ask(folder: &Path, path: &OsStr) -> Option<Vec<Window>> {
    // Codex may be a script that needs the program next to it, such as node.
    let mut full_path = OsString::from(folder);
    full_path.push(":");
    full_path.push(path);
    let mut child = Command::new("timeout")
        .args(["--kill-after=1", TIMEOUT_SECONDS])
        .arg(folder.join("codex"))
        .arg("app-server")
        .env("PATH", full_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut input = child.stdin.take()?;
    let mut lines = BufReader::new(child.stdout.take()?).lines();
    let mut exchange = || {
        let version = env!("CARGO_PKG_VERSION");
        writeln!(
            input,
            r#"{{"id":1,"method":"initialize","params":{{"clientInfo":{{"name":"sinapse","title":"Sinapse","version":"{version}"}}}}}}"#
        )
        .ok()?;
        answer_to(1, &mut lines)?;
        writeln!(input, r#"{{"method":"initialized"}}"#).ok()?;
        writeln!(input, r#"{{"id":2,"method":"account/rateLimits/read"}}"#).ok()?;
        parse_answer(&answer_to(2, &mut lines)?)
    };
    let windows = exchange();
    // Without its input, the server ends by itself.
    drop(input);
    let _ = child.wait();
    windows
}

/// Codex also sends notices, which are skipped.
fn answer_to(id: u64, lines: &mut impl Iterator<Item = std::io::Result<String>>) -> Option<String> {
    lines.map_while(Result::ok).find(|line| {
        serde_json::from_str::<serde_json::Value>(line).is_ok_and(|answer| answer["id"] == id)
    })
}

pub fn parse_answer(line: &str) -> Option<Vec<Window>> {
    let answer: Answer = serde_json::from_str(line).ok()?;
    answer.result.rate_limits.windows()
}

/// Folder with the `codex` command.
pub fn folder(home: &Path, path: &OsStr) -> Option<PathBuf> {
    let versions = fs::read_dir(home.join(".nvm/versions/node"));
    let mut nvm: Vec<PathBuf> = versions
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join("bin"))
        .collect();
    nvm.sort();
    std::env::split_paths(path)
        .chain(FOLDERS.iter().map(|folder| home.join(folder)))
        .chain(nvm.into_iter().rev())
        .find(|folder| folder.join("codex").is_file())
}
