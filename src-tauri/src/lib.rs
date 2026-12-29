pub mod control;
pub mod git;
pub mod metrics;
mod notices;
pub mod sessions;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Instant;

use control::limits::Limits;
use control::{ControlError, Target};
use metrics::{Collector, ProcessSample, SAMPLE_INTERVAL, Snapshot};
use notices::{HeatWatch, Notice, Preferences, SessionWatch};
use sessions::{Session, SessionReader};
use tauri::{State, ipc::Channel};

#[derive(Clone, Default)]
struct App {
    /// Identifies the current stream. A page reload opens a new one, and the
    /// previous collector thread must stop instead of running forever.
    stream: Arc<AtomicU64>,
    /// Sessions the window may act on, by id. Filled only by the reader.
    targets: Arc<Mutex<HashMap<String, Target>>>,
    preferences: Arc<Mutex<Preferences>>,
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
) -> Result<(), String> {
    let mut collector = Collector::new().map_err(|error| error.to_string())?;
    let app = app.inner().clone();
    let id = app.stream.fetch_add(1, Ordering::SeqCst) + 1;

    // Reading long transcripts must not delay the hardware readings. A slow
    // reader skips a round instead of piling them up.
    let (processes, pending) = sync_channel(1);
    let reader_app = app.clone();
    thread::spawn(move || stream_sessions(&reader_app, &pending, &sessions));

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
        .manage(App::default())
        .invoke_handler(tauri::generate_handler![
            stream_metrics,
            set_preferences,
            limit_session,
            close_session
        ])
        .run(tauri::generate_context!())
        .expect("failed to start Sinapse");
}
