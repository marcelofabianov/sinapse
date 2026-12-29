//! Desktop notifications: a session waiting, a finished task, a hot machine.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::git::{Alert, Project};
use crate::github::{Checks, ProjectReport, PullRequest, Review};
use crate::metrics::{AgentKind, Snapshot};
use crate::quotas::{Quota, Window};
use crate::sessions::{Session, SessionState};

/// Answering right away should not leave a notification behind.
const WAITING_DELAY: Duration = Duration::from_secs(5);
const FINISHED_DELAY: Duration = Duration::from_secs(3);
/// Quick answers are not worth a notification.
const LONG_TASK: Duration = Duration::from_secs(30);
const HOT_DELAY: Duration = Duration::from_secs(10);
const HOT_CELSIUS: f32 = 90.0;
const COOL_CELSIUS: f32 = 85.0;
const QUOTA_STEPS: [f32; 2] = [80.0, 95.0];
const QUOTA_NEW_WINDOW_MS: u64 = 60_000;

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    waiting: bool,
    finished: bool,
    heat: bool,
    shared_folder: bool,
    pull_checks: bool,
    pull_review: bool,
    pull_conflict: bool,
    quota: bool,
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

/// Last known state of the pull requests, by project.
#[derive(Default)]
pub struct PullWatch(HashMap<PathBuf, HashMap<u64, PullRequest>>);

impl PullWatch {
    pub fn observe(&mut self, projects: &[ProjectReport], preferences: Preferences) -> Vec<Notice> {
        let mut notices = Vec::new();
        for project in projects {
            // Without an answer, the last known state is still the best one.
            let Some(repository) = &project.repository else {
                continue;
            };
            let first_reading = !self.0.contains_key(&project.directory);
            let known = self.0.entry(project.directory.clone()).or_default();
            known.retain(|number, _| repository.branches.iter().any(|now| now.number == *number));
            for pull in &repository.branches {
                let mut now = pull.clone();
                let before = known.get(&pull.number);
                now.conflicting = now.conflicting.or(before.and_then(|pull| pull.conflicting));
                if !first_reading {
                    notices.extend(
                        news(before, &now, preferences)
                            .map(|title| pull_notice(title, project, &now, preferences.discreet)),
                    );
                }
                known.insert(pull.number, now);
            }
        }
        notices
    }
}

fn news(
    before: Option<&PullRequest>,
    now: &PullRequest,
    preferences: Preferences,
) -> impl Iterator<Item = &'static str> {
    let checks = before.and_then(|pull| pull.checks) != now.checks;
    let review = before.and_then(|pull| pull.review) != now.review;
    let conflict = before.and_then(|pull| pull.conflicting) != now.conflicting;
    [
        (
            preferences.pull_checks && checks && now.checks == Some(Checks::Failed),
            "O CI de uma PR falhou",
        ),
        (
            preferences.pull_review && review && now.review == Some(Review::Approved),
            "PR aprovada",
        ),
        (
            preferences.pull_review && review && now.review == Some(Review::ChangesRequested),
            "Pediram mudanças numa PR",
        ),
        (
            preferences.pull_conflict && conflict && now.conflicting == Some(true),
            "PR com conflito",
        ),
    ]
    .into_iter()
    .filter_map(|(applies, title)| applies.then_some(title))
}

fn pull_notice(title: &str, project: &ProjectReport, pull: &PullRequest, discreet: bool) -> Notice {
    let folder = project.directory.file_name().unwrap_or_default();
    Notice {
        title: title.to_owned(),
        body: if discreet {
            "Abra o Sinapse para ver qual PR.".to_owned()
        } else {
            format!("{}: PR nº {}", folder.to_string_lossy(), pull.number)
        },
    }
}

/// Highest step announced in each window, and when that window ends.
#[derive(Default)]
pub struct QuotaWatch(HashMap<(AgentKind, u32), (u64, usize)>);

impl QuotaWatch {
    /// `now` is in milliseconds since the Unix epoch.
    pub fn observe(&mut self, quotas: &[Quota], preferences: Preferences, now: u64) -> Vec<Notice> {
        let mut notices = Vec::new();
        for quota in quotas {
            for window in &quota.windows {
                let step = QUOTA_STEPS
                    .iter()
                    .filter(|step| window.used_percent >= **step)
                    .count();
                let known = self.0.entry((quota.kind, window.minutes));
                // What was already high when Sinapse opened is not news.
                let (ends, announced) = known.or_insert((window.resets_at, step));
                if window.resets_at.abs_diff(*ends) > QUOTA_NEW_WINDOW_MS {
                    *announced = 0;
                }
                *ends = window.resets_at;
                if step > *announced && preferences.quota {
                    notices.push(quota_notice(quota.kind, window, QUOTA_STEPS[step - 1], now));
                }
                *announced = step.max(*announced);
            }
        }
        notices
    }
}

fn quota_notice(kind: AgentKind, window: &Window, step: f32, now: u64) -> Notice {
    Notice {
        title: format!("Limite do {} acima de {step}%", tool_name(kind)),
        body: format!(
            "{}: {:.0}% usado. Reinicia em {}.",
            window_name(window.minutes),
            window.used_percent,
            remaining(window.resets_at.saturating_sub(now) / 60_000)
        ),
    }
}

fn window_name(minutes: u32) -> String {
    match minutes {
        10_080 => "Semana".to_owned(),
        _ => format!("{} horas", minutes / 60),
    }
}

fn remaining(minutes: u64) -> String {
    match (minutes / 1_440, minutes / 60 % 24, minutes % 60) {
        (0, 0, minutes) => format!("{minutes} min"),
        (0, hours, minutes) => format!("{hours} h {minutes} min"),
        (days, hours, _) => format!("{days} d {hours} h"),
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
    use crate::github::{Failure, Repository};

    const ALL: Preferences = Preferences {
        waiting: true,
        finished: true,
        heat: true,
        shared_folder: true,
        pull_checks: true,
        pull_review: true,
        pull_conflict: true,
        quota: true,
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

    fn pull(checks: Checks, review: Option<Review>, conflicting: Option<bool>) -> PullRequest {
        PullRequest {
            branch: "frete".into(),
            number: 12,
            draft: false,
            checks: Some(checks),
            review,
            open_threads: 0,
            conflicting,
        }
    }

    fn report(branches: Vec<PullRequest>) -> ProjectReport {
        ProjectReport {
            directory: "/p/loja".into(),
            repository: Some(Repository {
                branches,
                ..Repository::default()
            }),
            error: None,
        }
    }

    /// Feeds the readings in order and returns the titles announced by each.
    fn pulls(steps: Vec<ProjectReport>, preferences: Preferences) -> Vec<Vec<String>> {
        let mut watch = PullWatch::default();
        let mut titles = |step| -> Vec<String> {
            let notices = watch.observe(&[step], preferences);
            notices.into_iter().map(|notice| notice.title).collect()
        };
        steps.into_iter().map(&mut titles).collect()
    }

    const NOTHING: [&str; 0] = [];

    #[test]
    fn announces_what_changed_in_a_pull_request() {
        let steps = vec![
            report(vec![pull(Checks::Running, None, None)]),
            report(vec![pull(Checks::Failed, None, Some(false))]),
            report(vec![pull(
                Checks::Failed,
                Some(Review::Approved),
                Some(true),
            )]),
            report(vec![pull(
                Checks::Failed,
                Some(Review::Approved),
                Some(true),
            )]),
            report(vec![pull(
                Checks::Passed,
                Some(Review::ChangesRequested),
                Some(true),
            )]),
        ];
        let titles = pulls(steps, ALL);
        assert_eq!(titles[0], NOTHING);
        assert_eq!(titles[1], ["O CI de uma PR falhou"]);
        assert_eq!(titles[2], ["PR aprovada", "PR com conflito"]);
        assert_eq!(titles[3], NOTHING);
        assert_eq!(titles[4], ["Pediram mudanças numa PR"]);
    }

    #[test]
    fn problems_from_before_are_not_news_even_after_an_outage() {
        let failed = || report(vec![pull(Checks::Failed, None, Some(true))]);
        let offline = ProjectReport {
            directory: "/p/loja".into(),
            repository: None,
            error: Some(Failure::Offline),
        };
        let unknown = report(vec![pull(Checks::Failed, None, None)]);
        let titles = pulls(vec![failed(), offline, failed(), unknown, failed()], ALL);
        assert!(titles.iter().all(Vec::is_empty), "{titles:?}");
    }

    #[test]
    fn pull_request_notices_respect_preferences() {
        let steps = || {
            vec![
                report(vec![pull(Checks::Running, None, Some(false))]),
                report(vec![pull(Checks::Failed, None, Some(true))]),
            ]
        };
        assert_eq!(pulls(steps(), Preferences::default())[1], NOTHING);
        let body = |preferences| {
            let mut watch = PullWatch::default();
            let mut last = Vec::new();
            for step in steps() {
                last = watch.observe(&[step], preferences);
            }
            last[0].body.clone()
        };
        assert_eq!(body(ALL), "loja: PR nº 12");
        let discreet = Preferences {
            discreet: true,
            ..ALL
        };
        assert!(!body(discreet).contains("loja"));
    }

    const HOUR: u64 = 60 * 60 * 1_000;

    fn quota(used_percent: f32, resets_at: u64) -> Quota {
        Quota {
            kind: AgentKind::Claude,
            windows: vec![Window {
                minutes: 300,
                used_percent,
                resets_at,
            }],
            observed_at: Some(0),
        }
    }

    #[test]
    fn announces_each_quota_step_once_per_window() {
        let mut watch = QuotaWatch::default();
        let mut titles = |used, resets_at| -> Vec<String> {
            let notices = watch.observe(&[quota(used, resets_at)], ALL, 0);
            notices.into_iter().map(|notice| notice.title).collect()
        };
        assert_eq!(titles(50.0, HOUR), NOTHING);
        assert_eq!(titles(81.0, HOUR), ["Limite do Claude acima de 80%"]);
        assert_eq!(titles(85.0, HOUR), NOTHING);
        assert_eq!(titles(96.0, HOUR), ["Limite do Claude acima de 95%"]);
        assert_eq!(titles(2.0, 6 * HOUR), NOTHING);
        assert_eq!(titles(80.0, 6 * HOUR), ["Limite do Claude acima de 80%"]);
    }

    #[test]
    fn quota_notice_says_when_it_resets_and_respects_preferences() {
        let news = |preferences| {
            let mut watch = QuotaWatch::default();
            watch.observe(&[quota(10.0, 2 * HOUR)], preferences, 0);
            watch.observe(&[quota(82.4, 2 * HOUR)], preferences, HOUR / 2)
        };
        assert_eq!(
            news(ALL)[0].body,
            "5 horas: 82% usado. Reinicia em 1 h 30 min."
        );
        assert_eq!(news(Preferences::default()), []);
        // Already high when Sinapse opened: the card shows it, without a notice.
        let first = QuotaWatch::default().observe(&[quota(99.0, HOUR)], ALL, 0);
        assert_eq!(first, []);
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
