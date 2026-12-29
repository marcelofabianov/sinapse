use std::path::Path;
use std::process::{Command, Stdio};

const TIMEOUT_SECONDS: &str = "5";

/// Runs a reading command and returns its output, or `None` if it failed or
/// took too long. The settings keep it from writing, asking or going online.
pub fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("timeout")
        .args(["--kill-after=1", TIMEOUT_SECONDS, "git"])
        // The repository could name a program to be run here.
        .args(["-c", "core.fsmonitor=false", "-C"])
        .arg(dir)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}
