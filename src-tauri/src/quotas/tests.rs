use std::fs;
use std::path::Path;

use super::*;

const HERDR: &str =
    ".local/state/herdr/plugins/herdr-agent-usage/claude-statusline.observation.json";
const OWN: &str = ".local/state/sinapse/claude-limits.json";
const FIVE_HOURS: u32 = 300;
const WEEK: u32 = 10_080;

fn write(home: &Path, file: &str, text: &str) {
    let path = home.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn claude(used: u32, resets_at: u64) -> String {
    format!(
        r#"{{"rate_limits":{{"five_hour":{{"used_percentage":{used},"resets_at":{resets_at}}}}}}}"#
    )
}

fn codex(id: &str, used: f32, resets_at: u64) -> String {
    format!(
        r#"{{"type":"event_msg","payload":{{"type":"token_count","rate_limits":{{"limit_id":"{id}","primary":{{"used_percent":{used},"window_minutes":10080,"resets_at":{resets_at}}},"secondary":null}}}}}}"#
    ) + "\n"
}

fn window(minutes: u32, used_percent: f32, resets_at_seconds: u64) -> Window {
    Window {
        minutes,
        used_percent,
        resets_at: resets_at_seconds * 1_000,
    }
}

fn windows(reader: &mut QuotaReader, kind: AgentKind) -> Vec<Window> {
    let quotas = reader.poll();
    let quota = quotas.into_iter().find(|quota| quota.kind == kind);
    quota.expect("tool not listed").windows
}

#[test]
fn reads_both_windows_of_claude_from_the_status_line() {
    let home = tempfile::tempdir().unwrap();
    write(
        home.path(),
        HERDR,
        r#"{"payload":{"session_name":"x","rate_limits":{
            "five_hour":{"used_percentage":5,"resets_at":2000},
            "seven_day":{"used_percentage":11.5,"resets_at":9000}}}}"#,
    );
    let mut reader = QuotaReader::new(home.path());
    assert_eq!(
        windows(&mut reader, AgentKind::Claude),
        [window(FIVE_HOURS, 5.0, 2000), window(WEEK, 11.5, 9000)]
    );
    assert!(reader.poll()[0].observed_at.is_some());
}

#[test]
fn an_idle_session_does_not_bring_back_an_older_value() {
    let home = tempfile::tempdir().unwrap();
    let mut reader = QuotaReader::new(home.path());
    let mut after = |text: &str| {
        write(home.path(), OWN, text);
        windows(&mut reader, AgentKind::Claude)
    };
    assert_eq!(after(&claude(40, 2000)), [window(FIVE_HOURS, 40.0, 2000)]);
    assert_eq!(after(&claude(30, 2000)), [window(FIVE_HOURS, 40.0, 2000)]);
    // The window started over.
    assert_eq!(after(&claude(1, 20_000)), [window(FIVE_HOURS, 1.0, 20_000)]);
    assert_eq!(after(&claude(90, 2000)), [window(FIVE_HOURS, 1.0, 20_000)]);
    // Half-written or without limits: the last value stays.
    assert_eq!(after(r#"{"rate_li"#), [window(FIVE_HOURS, 1.0, 20_000)]);
    assert_eq!(
        after(r#"{"rate_limits":null}"#),
        [window(FIVE_HOURS, 1.0, 20_000)]
    );
}

#[test]
fn reads_the_last_codex_limits_and_skips_those_of_other_products() {
    let home = tempfile::tempdir().unwrap();
    let log = codex("codex", 20.0, 9000)
        + &codex("codex", 26.0, 9000)
        + &codex("codex_other", 99.0, 9000)
        + r#"{"type":"response_item","payload":{"text":"\"rate_limits\""}}"#
        + "\n";
    write(
        home.path(),
        ".codex/sessions/2026/12/29/rollout-a.jsonl",
        &log,
    );
    let mut reader = QuotaReader::new(home.path());
    assert_eq!(
        windows(&mut reader, AgentKind::Codex),
        [window(WEEK, 26.0, 9000)]
    );
}

#[test]
fn a_fresh_answer_replaces_what_was_known() {
    let home = tempfile::tempdir().unwrap();
    let file = ".codex/sessions/2026/12/29/rollout-a.jsonl";
    write(home.path(), file, &codex("codex", 80.0, 9000));
    let mut reader = QuotaReader::new(home.path());
    reader.poll();
    reader.refreshed(vec![window(WEEK, 3.0, 99_000)]);
    assert_eq!(
        windows(&mut reader, AgentKind::Codex),
        [window(WEEK, 3.0, 99_000)]
    );
}

#[test]
fn lists_only_installed_tools() {
    let home = tempfile::tempdir().unwrap();
    assert!(QuotaReader::new(home.path()).poll().is_empty());
    fs::create_dir(home.path().join(".codex")).unwrap();
    let quotas = QuotaReader::new(home.path()).poll();
    assert_eq!(quotas.len(), 1);
    assert_eq!(
        (quotas[0].kind, quotas[0].observed_at),
        (AgentKind::Codex, None)
    );
}

#[test]
fn understands_the_answer_of_codex() {
    let answer = r#"{"id":2,"result":{"rateLimits":{"limitId":"codex",
        "primary":{"usedPercent":26,"windowDurationMins":10080,"resetsAt":9000},"secondary":null}}}"#;
    assert_eq!(
        codex::parse_answer(answer),
        Some(vec![window(WEEK, 26.0, 9000)])
    );
    assert_eq!(
        codex::parse_answer(r#"{"id":2,"error":{"message":"login"}}"#),
        None
    );
}

#[test]
fn finds_codex_installed_by_nvm() {
    let home = tempfile::tempdir().unwrap();
    let path = std::ffi::OsString::from("/nowhere");
    assert_eq!(codex::folder(home.path(), &path), None);
    write(home.path(), ".nvm/versions/node/v24.1.0/bin/codex", "");
    assert_eq!(
        codex::folder(home.path(), &path),
        Some(home.path().join(".nvm/versions/node/v24.1.0/bin"))
    );
}
