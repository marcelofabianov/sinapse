pub mod control;
pub mod git;
pub mod github;
pub mod metrics;
mod notices;
pub mod quotas;
pub mod sessions;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use control::limits::Limits;
use control::{ControlError, Target};
use git::{GitReader, Project};
use github::{Binding, Failure, Report, Request};
use metrics::{Collector, ProcessSample, SAMPLE_INTERVAL, Snapshot};
use notices::{FolderWatch, HeatWatch, Notice, Preferences, PullWatch, QuotaWatch, SessionWatch};
use quotas::{Quota, QuotaReader};
use sessions::{Session, SessionReader};
use tauri::{State, ipc::Channel};

const GITHUB_INTERVAL: Duration = Duration::from_secs(120);
const QUOTA_INTERVAL: Duration = Duration::from_secs(5);
const GIT_INTERVAL: Duration = Duration::from_secs(5);
/// How long a new session, or the end of the stream, may take to be noticed.
const GIT_TICK: Duration = Duration::from_millis(500);

#[derive(Clone, Default)]
struct App {
    /// Identifies the current stream. A page reload opens a new one, and the
    /// previous collector thread must stop instead of running forever.
    stream: Arc<AtomicU64>,
    /// Sessions the window may act on, by id. Filled only by the reader.
    targets: Arc<Mutex<HashMap<String, Target>>>,
    preferences: Arc<Mutex<Preferences>>,
    /// Last sessions read, for the Git reader, which has its own pace.
    sessions: Arc<Mutex<Vec<Session>>>,
    /// Last projects read, for the GitHub reader.
    projects: Arc<Mutex<Vec<Project>>>,
    /// Accounts chosen in the window. Without any, GitHub is never contacted.
    bindings: Arc<Mutex<Vec<Binding>>>,
    refresh_github: Arc<AtomicBool>,
    /// Shared with the command that asks Codex for fresh limits.
    quotas: Arc<Mutex<Option<QuotaReader>>>,
    refresh_quotas: Arc<AtomicBool>,
}

impl App {
    fn target(&self, session_id: &str) -> Result<Target, ControlError> {
        lock(&self.targets)
            .get(session_id)
            .copied()
            .ok_or(ControlError::SessionGone)
    }

    /// Keeps the first identity seen for a session, so a pid taken over by
    /// another process never becomes a valid target.
    fn update_targets(&self, sessions: &[Session]) {
        let mut targets = lock(&self.targets);
        targets.retain(|id, target| {
            sessions
                .iter()
                .any(|session| session.id == *id && session.pid == target.pid())
        });
        for session in sessions {
            if !targets.contains_key(&session.id)
                && let Some(target) = Target::find(session.pid)
            {
                targets.insert(session.id.clone(), target);
            }
        }
    }
}

/// The data stays valid even if a thread panicked while holding the lock.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[tauri::command]
fn stream_metrics(
    app: State<'_, App>,
    channel: Channel<Snapshot>,
    sessions: Channel<Vec<Session>>,
    projects: Channel<Vec<Project>>,
    github: Channel<Report>,
    quotas: Channel<Vec<Quota>>,
) -> Result<(), String> {
    let mut collector = Collector::new().map_err(|error| error.to_string())?;
    let app = app.inner().clone();
    let id = app.stream.fetch_add(1, Ordering::SeqCst) + 1;

    // Reading long transcripts must not delay the hardware readings. A slow
    // reader skips a round instead of piling them up.
    let (processes, pending) = sync_channel(1);
    let reader_app = app.clone();
    thread::spawn(move || stream_sessions(&reader_app, &pending, &sessions));

    let git_app = app.clone();
    thread::spawn(move || stream_projects(&git_app, id, &projects));
    let quota_app = app.clone();
    thread::spawn(move || stream_quotas(&quota_app, id, &quotas));
    let github_app = app.clone();
    thread::spawn(move || stream_github(&github_app, id, &github));

    thread::spawn(move || {
        let mut heat = HeatWatch::default();
        while app.stream.load(Ordering::SeqCst) == id {
            let started = Instant::now();
            let snapshot = collector.sample();
            if snapshot.processes_updated {
                let _ = processes.try_send(collector.process_samples());
            }
            let preferences = *lock(&app.preferences);
            heat.observe(&snapshot, preferences, started)
                .into_iter()
                .for_each(Notice::show);
            if channel.send(snapshot).is_err() {
                break;
            }
            thread::sleep(SAMPLE_INTERVAL.saturating_sub(started.elapsed()));
        }
    });
    Ok(())
}

/// Ends when the hardware thread stops and drops its side of the queue.
fn stream_sessions(
    app: &App,
    pending: &Receiver<Arc<Vec<ProcessSample>>>,
    channel: &Channel<Vec<Session>>,
) {
    let mut reader = SessionReader::default();
    let mut watch = SessionWatch::default();
    while let Ok(processes) = pending.recv() {
        let sessions = reader.poll(&processes);
        app.update_targets(&sessions);
        lock(&app.sessions).clone_from(&sessions);
        let preferences = *lock(&app.preferences);
        watch
            .observe(&sessions, preferences, Instant::now())
            .into_iter()
            .for_each(Notice::show);
        if channel.send(sessions).is_err() {
            break;
        }
    }
}

/// Reads Git every few seconds, or right away when a session opens or closes.
fn stream_projects(app: &App, id: u64, channel: &Channel<Vec<Project>>) {
    let mut reader = GitReader::default();
    let mut watch = FolderWatch::default();
    let mut last: Option<(Instant, Vec<String>)> = None;
    while app.stream.load(Ordering::SeqCst) == id {
        let sessions = lock(&app.sessions).clone();
        let places: Vec<String> = sessions.iter().map(|s| s.directory.clone()).collect();
        let fresh = last
            .as_ref()
            .is_some_and(|(at, known)| at.elapsed() < GIT_INTERVAL && *known == places);
        if !fresh {
            let projects = reader.read(&sessions, now_ms());
            lock(&app.projects).clone_from(&projects);
            let preferences = *lock(&app.preferences);
            watch
                .observe(&projects, preferences)
                .into_iter()
                .for_each(Notice::show);
            if channel.send(projects).is_err() {
                break;
            }
            last = Some((Instant::now(), places));
        }
        thread::sleep(GIT_TICK);
    }
}

/// Asks every two minutes, or right away when a project, branch or account
/// changes, or when the user wants it.
fn stream_github(app: &App, id: u64, channel: &Channel<Report>) {
    let mut watch = PullWatch::default();
    let mut last: Option<(Instant, Vec<Request>)> = None;
    while app.stream.load(Ordering::SeqCst) == id {
        let requests = github::requests(&lock(&app.projects), &lock(&app.bindings));
        let asked = app.refresh_github.swap(false, Ordering::SeqCst);
        let fresh = last
            .as_ref()
            .is_some_and(|(at, known)| at.elapsed() < GITHUB_INTERVAL && *known == requests);
        if asked || !fresh {
            let report = github::read(&requests, now_ms());
            let preferences = *lock(&app.preferences);
            watch
                .observe(&report.projects, preferences)
                .into_iter()
                .for_each(Notice::show);
            if channel.send(report).is_err() {
                break;
            }
            last = Some((Instant::now(), requests));
        }
        thread::sleep(GIT_TICK);
    }
}

fn stream_quotas(app: &App, id: u64, channel: &Channel<Vec<Quota>>) {
    let mut watch = QuotaWatch::default();
    let mut last: Option<Instant> = None;
    while app.stream.load(Ordering::SeqCst) == id {
        let asked = app.refresh_quotas.swap(false, Ordering::SeqCst);
        if asked || last.is_none_or(|at| at.elapsed() >= QUOTA_INTERVAL) {
            let quotas = lock(&app.quotas)
                .get_or_insert_with(|| QuotaReader::new(&home()))
                .poll();
            let preferences = *lock(&app.preferences);
            watch
                .observe(&quotas, preferences, now_ms())
                .into_iter()
                .for_each(Notice::show);
            if channel.send(quotas).is_err() {
                break;
            }
            last = Some(Instant::now());
        }
        thread::sleep(GIT_TICK);
    }
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(PathBuf::new, PathBuf::from)
}

/// Only Codex can be asked. Claude is read again from its last status line.
#[tauri::command(async)]
fn refresh_quotas(app: State<'_, App>) -> Result<(), String> {
    let home = home();
    let answer = home
        .join(".codex")
        .is_dir()
        .then(|| quotas::refresh_codex(&home))
        .transpose();
    if let (Ok(Some(windows)), Some(reader)) = (&answer, lock(&app.quotas).as_mut()) {
        reader.refreshed(windows.clone());
    }
    app.refresh_quotas.store(true, Ordering::SeqCst);
    answer.map(|_| ())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}

#[tauri::command(async)]
fn github_accounts() -> Result<Vec<String>, Failure> {
    github::accounts()
}

#[tauri::command]
fn set_github(app: State<'_, App>, bindings: Vec<Binding>) {
    *lock(&app.bindings) = bindings;
}

#[tauri::command]
fn refresh_github(app: State<'_, App>) {
    app.refresh_github.store(true, Ordering::SeqCst);
}

#[tauri::command]
fn set_preferences(app: State<'_, App>, preferences: Preferences) {
    *lock(&app.preferences) = preferences;
}

#[tauri::command(async)]
fn limit_session(app: State<'_, App>, session_id: String, limits: Limits) -> Result<(), String> {
    app.target(&session_id)
        .and_then(|target| control::limits::apply(target, limits))
        .map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn close_session(app: State<'_, App>, session_id: String) -> Result<(), String> {
    app.target(&session_id)
        .and_then(control::close)
        .map_err(|error| error.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(App::default())
        .invoke_handler(tauri::generate_handler![
            stream_metrics,
            set_preferences,
            github_accounts,
            set_github,
            refresh_github,
            refresh_quotas,
            limit_session,
            close_session
        ])
        .run(tauri::generate_context!())
        .expect("failed to start Sinapse");
}
