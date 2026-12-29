use std::process::{Command, Stdio};

use super::Failure;

const TIMEOUT_SECONDS: &str = "15";
/// Exit codes of `timeout`.
const TIMED_OUT: i32 = 124;
const NOT_FOUND: i32 = 127;

/// Runs `gh` with the given account and returns what it printed. GitHub sends
/// partial answers with an error status, so any JSON body is returned as is.
pub fn gh(args: &[&str], token: Option<&str>) -> Result<String, Failure> {
    let mut command = Command::new("timeout");
    command
        .args(["--kill-after=1", TIMEOUT_SECONDS, "gh"])
        .args(args)
        // A token inherited from the terminal would replace the chosen account.
        .env_remove("GH_TOKEN")
        .env_remove("GITHUB_TOKEN")
        .env_remove("GH_HOST")
        .env_remove("GH_DEBUG")
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null());
    if let Some(token) = token {
        // Not an argument: those are visible to every user of the computer.
        command.env("GH_TOKEN", token);
    }
    let output = command.output().map_err(|_| Failure::Failed)?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() || text.starts_with(r#"{"data""#) {
        return Ok(text);
    }
    Err(explain(
        output.status.code(),
        &String::from_utf8_lossy(&output.stderr),
    ))
}

pub fn explain(code: Option<i32>, stderr: &str) -> Failure {
    match code {
        Some(NOT_FOUND) => Failure::NoGh,
        Some(TIMED_OUT) => Failure::Offline,
        _ if stderr.contains("HTTP 401") => Failure::LoggedOut,
        _ if stderr.contains("error connecting") || stderr.contains("dial tcp") => Failure::Offline,
        _ => Failure::Failed,
    }
}
