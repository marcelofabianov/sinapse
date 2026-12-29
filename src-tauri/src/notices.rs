//! Desktop notifications: a session waiting, a finished task, a hot machine.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::git::{Alert, Project};
use crate::metrics::{AgentKind, Snapshot};
use crate::sessions::{Session, SessionState};

/// Answering right away should not leave a notification behind.
const WAITING_DELAY: Duration = Duration::from_secs(5);
const FINISHED_DELAY: Duration = Duration::from_secs(3);
/// Quick answers are not worth a notification.
const LONG_TASK: Duration = Duration::from_secs(30);
const HOT_DELAY: Duration = Duration::from_secs(10);
const HOT_CELSIUS: f32 = 90.0;
const COOL_CELSIUS: f32 = 85.0;

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    waiting: bool,
    finished: bool,
    heat: bool,
    shared_folder: bool,
    /// Hides titles and folders, as in the window.
    discreet: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Notice {
    title: String,
    body: String,
}

impl Notice {
    /// In its own thread: a slow notification server must not delay the readings.
    pub fn show(self) {
        thread::spawn(move || {
            // Without a notification server there is nowhere to report the failure.
            let _ = Command::new("notify-send")
                .args([
                    "--app-name=Sinapse",
                    "--icon=utilities-system-monitor",
                    "--",
                ])
                .args([self.title, self.body])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        });
    }
}

struct Seen {
    state: SessionState,
    since: Instant,
    /// The state came from a change Sinapse saw and was not announced yet.
    pending: bool,
}

#[derive(Default)]
pub struct SessionWatch(HashMap<String, Seen>);

impl SessionWatch {
    pub fn observe(
        &mut self,
        sessions: &[Session],
        preferences: Preferences,
        now: Instant,
    ) -> Vec<Notice> {
        self.0
            .retain(|id, _| sessions.iter().any(|session| session.id == *id));
        sessions
            .iter()
            .filter_map(|session| self.session(session, preferences, now))
            .collect()
    }

    fn session(
        &mut self,
        session: &Session,
        preferences: Preferences,
        now: Instant,
    ) -> Option<Notice> {
        let seen = self.0.entry(session.id.clone()).or_insert(Seen {
            state: session.state,
            since: now,
            pending: false,
        });
        if seen.state != session.state {
            let long_task = seen.state == SessionState::Working && now - seen.since >= LONG_TASK;
            seen.pending = match session.state {
                SessionState::Waiting => true,
                SessionState::Idle => long_task,
                SessionState::Working => false,
            };
            seen.state = session.state;
            seen.since = now;
        }
        let (delay, wanted, event) = match session.state {
            SessionState::Waiting => (WAITING_DELAY, preferences.waiting, "espera por você"),
            SessionState::Idle => (FINISHED_DELAY, preferences.finished, "terminou a tarefa"),
            SessionState::Working => return None,
        };
        if !seen.pending || now - seen.since < delay {
            return None;
        }
        seen.pending = false;
        wanted.then(|| Notice {
            title: format!("{} {event}", tool_name(session.kind)),
            body: describe(session, preferences.discreet),
        })
    }
}

fn describe(session: &Session, discreet: bool) -> String {
    if discreet {
        return "Abra o Sinapse para ver qual sessão.".to_owned();
    }
    let folder = session.directory.rsplit('/').next().unwrap_or_default();
    match &session.title {
        Some(title) => format!("{folder}: {title}"),
        None => folder.to_owned(),
    }
}

fn tool_name(kind: AgentKind) -> &'static str {
    match kind {
        AgentKind::Gemini => "Gemini",
        AgentKind::Claude => "Claude",
        AgentKind::Codex => "Codex",
        AgentKind::Ollama => "Ollama",
        AgentKind::OpenCode => "OpenCode",
    }
}

/// Sessions that were already announced as sharing a folder. They alternate
/// between working and waiting all the time, so each group is announced once.
#[derive(Default)]
pub struct FolderWatch(HashSet<(PathBuf, Vec<String>)>);

impl FolderWatch {
    pub fn observe(&mut self, projects: &[Project], preferences: Preferences) -> Vec<Notice> {
        let mut notices = Vec::new();
        for project in projects {
            for worktree in &project.worktrees {
                if !worktree.alerts.contains(&Alert::SharedFolder) {
                    continue;
                }
                let group = (worktree.directory.clone(), worktree.sessions.clone());
                if self.0.insert(group) && preferences.shared_folder {
                    notices.push(shared_folder(project, preferences.discreet));
                }
            }
        }
        notices
    }
}

fn shared_folder(project: &Project, discreet: bool) -> Notice {
    let place = if discreet {
        "de um projeto".to_owned()
    } else {
        format!("de {}", project.name)
    };
    Notice {
        title: "Duas ou mais sessões na mesma pasta".to_owned(),
        body: format!("Elas estão trabalhando na pasta {place}. Uma pode sobrescrever a outra."),
    }
}

#[derive(Default)]
struct Heat {
    hot_since: Option<Instant>,
    announced: bool,
}

impl Heat {
    fn observe(&mut self, celsius: Option<f32>, now: Instant) -> bool {
        let celsius = celsius.unwrap_or_default();
        if celsius < COOL_CELSIUS {
            self.announced = false;
        }
        if celsius < HOT_CELSIUS {
            self.hot_since = None;
            return false;
        }
        let since = *self.hot_since.get_or_insert(now);
        let announce = !self.announced && now - since >= HOT_DELAY;
        self.announced |= announce;
        announce
    }
}

#[derive(Default)]
pub struct HeatWatch {
    cpu: Heat,
    gpu: Heat,
}

impl HeatWatch {
    pub fn observe(
        &mut self,
        snapshot: &Snapshot,
        preferences: Preferences,
        now: Instant,
    ) -> Vec<Notice> {
        let gpu = snapshot.gpu.as_ref().and_then(|gpu| gpu.temperature);
        [
            ("CPU", self.cpu.observe(snapshot.cpu.temperature, now)),
            ("GPU", self.gpu.observe(gpu, now)),
        ]
        .into_iter()
        .filter(|(_, announce)| *announce && preferences.heat)
        .map(|(part, _)| Notice {
            title: format!("{part} muito quente"),
            body: format!("Está acima de {HOT_CELSIUS} °C há 10 segundos."),
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::Worktree;

    const ALL: Preferences = Preferences {
        waiting: true,
        finished: true,
        heat: true,
        shared_folder: true,
        discreet: false,
    };

    fn session(state: SessionState) -> Session {
        Session {
            title: Some("Tarefa".into()),
            ..Session::sample("s1", state, "/p/projeto")
        }
    }

    /// Feeds (second, state) pairs and returns the titles announced.
    fn announced(steps: &[(u64, SessionState)], preferences: Preferences) -> Vec<Notice> {
        let start = Instant::now();
        let mut watch = SessionWatch::default();
        steps
            .iter()
            .flat_map(|(second, state)| {
                let now = start + Duration::from_secs(*second);
                watch.observe(&[session(*state)], preferences, now)
            })
            .collect()
    }

    use SessionState::{Idle, Waiting, Working};

    #[test]
    fn announces_waiting_once_after_the_delay() {
        let notices = announced(
            &[
                (0, Working),
                (1, Waiting),
                (3, Waiting),
                (7, Waiting),
                (20, Waiting),
            ],
            ALL,
        );
        assert_eq!(
            notices,
            [Notice {
                title: "Claude espera por você".into(),
                body: "projeto: Tarefa".into()
            }]
        );
    }

    #[test]
    fn quick_answers_and_short_tasks_stay_silent() {
        assert!(
            announced(
                &[(0, Working), (1, Waiting), (3, Working), (9, Working)],
                ALL
            )
            .is_empty()
        );
        assert!(announced(&[(0, Working), (10, Idle), (20, Idle)], ALL).is_empty());
    }

    #[test]
    fn announces_the_end_of_a_long_task() {
        let notices = announced(&[(0, Working), (60, Idle), (64, Idle), (90, Idle)], ALL);
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].title, "Claude terminou a tarefa");
    }

    #[test]
    fn what_was_already_there_is_not_news() {
        assert!(announced(&[(0, Waiting), (60, Waiting)], ALL).is_empty());
    }

    #[test]
    fn respects_preferences_and_hides_details() {
        let steps = [(0, Working), (1, Waiting), (9, Waiting)];
        assert!(announced(&steps, Preferences::default()).is_empty());
        let discreet = Preferences {
            discreet: true,
            ..ALL
        };
        assert!(!announced(&steps, discreet)[0].body.contains("Tarefa"));
    }

    fn project(sessions: &[&str], alerts: &[Alert]) -> Project {
        Project {
            name: "loja".into(),
            directory: "/p/loja".into(),
            repository: None,
            base: None,
            stashes: 0,
            worktrees: vec![Worktree {
                directory: "/p/loja".into(),
                sessions: sessions.iter().map(|id| (*id).to_owned()).collect(),
                alerts: alerts.to_vec(),
                ..Worktree::default()
            }],
        }
    }

    #[test]
    fn announces_each_group_sharing_a_folder_once() {
        let mut watch = FolderWatch::default();
        let mut count = |sessions: &[&str], alerts: &[Alert]| {
            watch.observe(&[project(sessions, alerts)], ALL).len()
        };
        assert_eq!(count(&["a", "b"], &[]), 0);
        assert_eq!(count(&["a", "b"], &[Alert::SharedFolder]), 1);
        assert_eq!(count(&["a", "b"], &[]), 0);
        assert_eq!(count(&["a", "b"], &[Alert::SharedFolder]), 0);
        assert_eq!(count(&["a", "b", "c"], &[Alert::SharedFolder]), 1);
    }

    #[test]
    fn shared_folder_notice_respects_preferences() {
        let projects = [project(&["a", "b"], &[Alert::SharedFolder])];
        let body = |preferences| {
            let mut notices = FolderWatch::default().observe(&projects, preferences);
            notices.pop().map(|notice| notice.body)
        };
        assert!(body(ALL).unwrap().contains("loja"));
        let discreet = Preferences {
            discreet: true,
            ..ALL
        };
        assert!(!body(discreet).unwrap().contains("loja"));
        assert_eq!(body(Preferences::default()), None);
    }

    #[test]
    fn heat_must_last_and_rearms_only_after_cooling() {
        let start = Instant::now();
        let mut heat = Heat::default();
        let mut at =
            |second, celsius| heat.observe(Some(celsius), start + Duration::from_secs(second));
        assert!(!at(0, 95.0));
        assert!(at(10, 95.0));
        assert!(!at(20, 95.0));
        assert!(!at(21, 88.0));
        assert!(!at(40, 95.0));
        assert!(!at(60, 95.0));
        assert!(!at(61, 80.0));
        assert!(!at(62, 95.0));
        assert!(at(72, 95.0));
    }
}
