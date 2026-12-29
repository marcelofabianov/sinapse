use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use super::*;
use crate::sessions::SessionState::{Idle, Working};

/// A real repository in a temporary folder, isolated from the user's settings.
struct Repository {
    _home: tempfile::TempDir,
    root: PathBuf,
}

impl Repository {
    fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().canonicalize().unwrap().join("loja");
        fs::create_dir(&root).unwrap();
        let repository = Self { _home: home, root };
        repository.git(&["init", "-q", "-b", "main"]);
        repository.write("a.txt", "1\n2\n3\n");
        repository.commit("first");
        repository
    }

    /// Adds a remote that already has everything committed so far.
    fn with_remote() -> Self {
        let repository = Self::new();
        let remote = repository.sibling("remote.git");
        let remote = remote.to_str().unwrap();
        repository.git(&["init", "-q", "--bare", remote]);
        repository.git(&["remote", "add", "origin", remote]);
        repository.git(&["push", "-q", "-u", "origin", "main"]);
        repository
    }

    fn sibling(&self, name: &str) -> PathBuf {
        self.root.with_file_name(name)
    }

    fn worktree(&self, name: &str) -> PathBuf {
        let path = self.sibling(name);
        self.git(&["worktree", "add", "-q", "-b", name, path.to_str().unwrap()]);
        path
    }

    fn git(&self, args: &[&str]) -> bool {
        run(&self.root, args)
    }

    fn write(&self, name: &str, text: &str) {
        fs::write(self.root.join(name), text).unwrap();
    }

    fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        assert!(self.git(&["commit", "-q", "-m", message]));
    }

    fn read(&self, sessions: &[Session]) -> Project {
        let mut projects = GitReader::default().read(sessions, now());
        assert_eq!(projects.len(), 1);
        projects.remove(0)
    }

    fn read_main(&self) -> Worktree {
        self.read(&[session("s1", Idle, &self.root)])
            .worktrees
            .remove(0)
    }
}

fn run(dir: &Path, args: &[&str]) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap()
        .status
        .success()
}

fn session(id: &str, state: SessionState, dir: &Path) -> Session {
    Session::sample(id, state, dir.to_str().unwrap())
}

fn now() -> u64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    elapsed.as_millis() as u64
}

const TWO_HOURS: u64 = 2 * 60 * 60 * 1_000;

#[test]
fn groups_the_worktrees_of_a_project_and_says_who_uses_each() {
    let repository = Repository::new();
    let feature = repository.worktree("frete");
    fs::create_dir(feature.join("src")).unwrap();

    let project = repository.read(&[session("s1", Idle, &feature.join("src"))]);

    assert_eq!(project.name, "loja");
    let [main, linked] = project.worktrees.as_slice() else {
        panic!("expected two worktrees");
    };
    assert!(main.is_main && main.sessions.is_empty());
    assert_eq!(main.branch.as_deref(), Some("main"));
    assert!(!linked.is_main);
    assert_eq!(linked.branch.as_deref(), Some("frete"));
    assert_eq!(linked.sessions, ["s1"]);
}

#[test]
fn counts_lines_and_files_without_naming_them() {
    let repository = Repository::new();
    repository.write("a.txt", "1\nchanged\n3\n4\n");
    repository.write("staged.txt", "x\ny\n");
    repository.git(&["add", "staged.txt"]);
    fs::create_dir(repository.root.join("new")).unwrap();
    repository.write("new/one.txt", "x\n");
    repository.write("new/two.txt", "x\n");

    let changes = repository.read_main().changes.unwrap();

    assert_eq!(
        changes,
        Changes {
            added_lines: 4,
            removed_lines: 1,
            new_files: 3,
            modified_files: 1,
            conflicts: 0,
        }
    );
}

#[test]
fn reports_conflicts_and_the_operation_left_halfway() {
    let repository = Repository::new();
    repository.git(&["switch", "-q", "-c", "other"]);
    repository.write("a.txt", "other\n");
    repository.commit("other");
    repository.git(&["switch", "-q", "main"]);
    repository.write("a.txt", "main\n");
    repository.commit("main");
    assert!(!repository.git(&["merge", "other"]));

    let worktree = repository.read_main();

    assert_eq!(worktree.changes.unwrap().conflicts, 1);
    assert_eq!(worktree.operation, Some(Operation::Merge));
    assert_eq!(worktree.alerts, [Alert::Conflict]);
}

#[test]
fn counts_commits_not_pushed_and_the_distance_to_the_base() {
    let repository = Repository::with_remote();
    repository.git(&["switch", "-q", "-c", "frete"]);
    repository.write("b.txt", "b\n");
    repository.commit("one");
    repository.git(&["push", "-q", "origin", "frete"]);
    repository.write("b.txt", "bb\n");
    repository.commit("two");

    let project = repository.read(&[session("s1", Idle, &repository.root)]);

    assert_eq!(project.base.as_deref(), Some("origin/main"));
    let worktree = &project.worktrees[0];
    assert_eq!(worktree.unpushed, Some(1));
    assert_eq!((worktree.ahead, worktree.behind), (Some(2), Some(0)));
    assert!(worktree.last_commit_at.is_some());
}

#[test]
fn without_a_remote_there_is_nothing_to_push() {
    let worktree = Repository::new().read_main();
    assert_eq!(worktree.unpushed, None);
    assert_eq!(worktree.alerts, []);
}

#[test]
fn recognizes_the_repository_on_github() {
    let repository = Repository::new();
    let read = |url: &str| {
        repository.git(&["remote", "remove", "origin"]);
        repository.git(&["remote", "add", "origin", url]);
        repository
            .read(&[session("s1", Idle, &repository.root)])
            .repository
    };
    let expected = Some("org/loja".to_owned());
    assert_eq!(read("git@github.com:org/loja.git"), expected);
    assert_eq!(read("git@github.com-work:org/loja.git"), expected);
    assert_eq!(read("https://github.com/org/loja"), expected);
    assert_eq!(
        read("https://user:secret@github.com/org/loja.git"),
        expected
    );
    assert_eq!(read("ssh://git@github.com/org/loja.git"), expected);
    assert_eq!(read("https://github.com.example.org/org/loja.git"), None);
    assert_eq!(read("git@gitlab.com:org/loja.git"), None);
    assert_eq!(read("/srv/github.com/loja.git"), None);
}

#[test]
fn counts_the_stashes_of_the_project() {
    let repository = Repository::new();
    repository.write("a.txt", "changed\n");
    repository.git(&["stash"]);
    let project = repository.read(&[session("s1", Idle, &repository.root)]);
    assert_eq!(project.stashes, 1);
}

#[test]
fn alerts_only_when_two_sessions_work_in_the_same_folder() {
    let repository = Repository::new();
    let root = &repository.root;
    let alerts = |first, second| {
        let sessions = [session("s1", first, root), session("s2", second, root)];
        repository.read(&sessions).worktrees.remove(0).alerts
    };
    assert_eq!(alerts(Working, Working), [Alert::SharedFolder]);
    assert_eq!(alerts(Working, Idle), []);
}

#[test]
fn unsaved_work_is_at_risk_after_an_hour_without_a_session() {
    let repository = Repository::new();
    let feature = repository.worktree("frete");
    fs::write(feature.join("draft.txt"), "x\n").unwrap();
    let on_main = [session("s1", Idle, &repository.root)];
    let on_both = [on_main[0].clone(), session("s2", Idle, &feature)];
    let mut reader = GitReader::default();
    let mut alerts =
        |sessions: &[Session], at| reader.read(sessions, at)[0].worktrees[1].alerts.clone();

    assert_eq!(alerts(&on_main, now()), []);
    assert_eq!(alerts(&on_main, now() + TWO_HOURS), [Alert::AtRisk]);
    // A session was there until now, so the hour starts again.
    assert_eq!(alerts(&on_both, now() + TWO_HOURS), []);
    assert_eq!(alerts(&on_main, now() + TWO_HOURS + 1_000), []);
}

#[test]
fn a_clean_worktree_without_session_is_not_at_risk() {
    let repository = Repository::new();
    repository.worktree("frete");
    let sessions = [session("s1", Idle, &repository.root)];
    let projects = GitReader::default().read(&sessions, now() + TWO_HOURS);
    assert_eq!(projects[0].worktrees[1].alerts, []);
}

#[test]
fn reports_a_worktree_whose_folder_is_gone() {
    let repository = Repository::new();
    fs::remove_dir_all(repository.worktree("frete")).unwrap();
    let project = repository.read(&[session("s1", Idle, &repository.root)]);
    assert_eq!(project.worktrees[1].alerts, [Alert::Missing]);
}

#[test]
fn folders_outside_git_are_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let sessions = [session("s1", Idle, dir.path())];
    assert!(GitReader::default().read(&sessions, now()).is_empty());
}

#[test]
fn reading_never_writes_to_the_repository() {
    let repository = Repository::new();
    // Same content with another date: a plain `git status` would refresh the index.
    repository.write("a.txt", "1\n2\n3\n");
    let index = repository.root.join(".git/index");
    let before = (fs::read(&index).unwrap(), modified(&index));
    repository.read_main();
    assert_eq!((fs::read(&index).unwrap(), modified(&index)), before);
}

fn modified(path: &Path) -> SystemTime {
    path.metadata().unwrap().modified().unwrap()
}
