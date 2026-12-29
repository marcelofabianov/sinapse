use super::*;
use crate::git::Worktree;

fn binding(folder: &str, account: &str) -> Binding {
    Binding {
        folder: folder.into(),
        account: account.into(),
    }
}

fn project(directory: &str, repository: Option<&str>, branches: &[&str]) -> Project {
    Project {
        name: "loja".into(),
        directory: directory.into(),
        repository: repository.map(str::to_owned),
        base: None,
        stashes: 0,
        worktrees: branches
            .iter()
            .map(|branch| Worktree {
                branch: Some((*branch).to_owned()),
                ..Worktree::default()
            })
            .collect(),
    }
}

#[test]
fn asks_only_about_projects_inside_a_folder_with_an_account() {
    let projects = [
        project("/w/dot/api", Some("org/api"), &["main", "frete"]),
        project("/w/dot-old/x", Some("org/x"), &["main"]),
        project("/w/dot/local", None, &["main"]),
    ];
    let requests = requests(&projects, &[binding("/w/dot", "work")]);
    assert_eq!(
        requests,
        [Request {
            directory: "/w/dot/api".into(),
            repository: "org/api".into(),
            account: "work".into(),
            branches: vec!["frete".into(), "main".into()],
        }]
    );
}

#[test]
fn the_deepest_folder_decides_the_account() {
    let projects = [project("/w/games/a", Some("me/a"), &[])];
    let bindings = [binding("/w/games", "games"), binding("/w", "work")];
    assert_eq!(requests(&projects, &bindings)[0].account, "games");
}

#[test]
fn reads_a_repository_and_the_pull_request_of_each_branch() {
    let answer = r#"{"data":{"repository":{
        "issues":{"totalCount":57},"pullRequests":{"totalCount":3},
        "latestRelease":{"tagName":"v1.0.0"},
        "defaultBranchRef":{"target":{"statusCheckRollup":{"state":"SUCCESS"}}},
        "vulnerabilityAlerts":{"totalCount":2},
        "b0":{"nodes":[
            {"number":9,"isCrossRepository":true,"isDraft":false,"mergeable":"MERGEABLE",
             "reviewDecision":null,"reviewThreads":{"nodes":[]},"commits":{"nodes":[]}},
            {"number":12,"isCrossRepository":false,"isDraft":true,"mergeable":"CONFLICTING",
             "reviewDecision":"CHANGES_REQUESTED",
             "reviewThreads":{"nodes":[{"isResolved":false},{"isResolved":true}]},
             "commits":{"nodes":[{"commit":{"statusCheckRollup":{"state":"FAILURE"}}}]}}]},
        "b1":{"nodes":[]}}}}"#;
    let repository = parse_repository(answer, &["frete".into(), "main".into()]).unwrap();
    assert_eq!(
        repository,
        Repository {
            issues: 57,
            pull_requests: 3,
            release: Some("v1.0.0".into()),
            checks: Some(Checks::Passed),
            security_alerts: 2,
            branches: vec![PullRequest {
                branch: "frete".into(),
                number: 12,
                draft: true,
                checks: Some(Checks::Failed),
                review: Some(Review::ChangesRequested),
                open_threads: 1,
                conflicting: Some(true),
            }],
        }
    );
}

#[test]
fn an_empty_repository_without_ci_is_valid() {
    let answer = r#"{"data":{"repository":{"issues":{"totalCount":0},
        "pullRequests":{"totalCount":0},"latestRelease":null,"defaultBranchRef":null,
        "vulnerabilityAlerts":null}}}"#;
    assert_eq!(parse_repository(answer, &[]), Ok(Repository::default()));
}

#[test]
fn explains_why_there_is_no_answer() {
    let hidden = r#"{"data":{"repository":null},"errors":[{"type":"NOT_FOUND"}]}"#;
    assert_eq!(parse_repository(hidden, &[]), Err(Failure::NoAccess));
    assert_eq!(parse_repository("", &[]), Err(Failure::Failed));
    let cases = [
        (Some(127), "", Failure::NoGh),
        (Some(124), "", Failure::Offline),
        (
            Some(1),
            "gh: Bad credentials (HTTP 401)",
            Failure::LoggedOut,
        ),
        (
            Some(1),
            "Post \"https://api.github.com/graphql\": dial tcp: lookup",
            Failure::Offline,
        ),
        (
            Some(1),
            "error connecting to api.github.com",
            Failure::Offline,
        ),
        (
            Some(1),
            "gh: Something went wrong (HTTP 502)",
            Failure::Failed,
        ),
    ];
    for (code, stderr, failure) in cases {
        assert_eq!(explain(code, stderr), failure, "{stderr}");
    }
}

#[test]
fn reads_what_waits_for_the_account() {
    let answer = r#"{"data":{"reviews":{"issueCount":2},"issues":{"issueCount":45}}}"#;
    assert_eq!(parse_account(answer), Ok((2, 45)));
}

#[test]
fn lists_each_account_once() {
    let answer = r#"{"hosts":{"github.com":[
        {"state":"success","active":true,"login":"work"},
        {"state":"error","active":false,"login":"old"},
        {"state":"success","active":false,"login":"me"}]}}"#;
    assert_eq!(parse_accounts(answer), ["me", "work"]);
}
