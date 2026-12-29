//! Pull requests, issues and checks of the open projects, through the `gh`
//! already installed. Read-only, and only for folders with a chosen account.

mod gh;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::git::Project;
#[cfg(test)]
use gh::explain;
use gh::gh;

/// The account that answers for the projects inside a folder.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Binding {
    pub folder: PathBuf,
    pub account: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub directory: PathBuf,
    /// "owner/name".
    pub repository: String,
    pub account: String,
    pub branches: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// Milliseconds since the Unix epoch.
    pub checked_at: u64,
    pub accounts: Vec<AccountReport>,
    pub projects: Vec<ProjectReport>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountReport {
    pub login: String,
    pub review_requests: u32,
    pub assigned_issues: u32,
    pub error: Option<Failure>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectReport {
    pub directory: PathBuf,
    pub repository: Option<Repository>,
    pub error: Option<Failure>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Repository {
    pub issues: u32,
    pub pull_requests: u32,
    pub release: Option<String>,
    /// Checks of the default branch.
    pub checks: Option<Checks>,
    /// GitHub also answers zero to accounts that are not allowed to see them.
    pub security_alerts: u32,
    /// Open pull requests of the branches in use.
    pub branches: Vec<PullRequest>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PullRequest {
    pub branch: String,
    pub number: u64,
    pub draft: bool,
    pub checks: Option<Checks>,
    pub review: Option<Review>,
    pub open_threads: u32,
    /// `None` while GitHub is still working it out.
    pub conflicting: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Checks {
    Passed,
    Failed,
    Running,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Review {
    Approved,
    ChangesRequested,
    Required,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Failure {
    NoGh,
    LoggedOut,
    NoAccess,
    Offline,
    Failed,
}

/// Accounts logged in to `gh`.
pub fn accounts() -> Result<Vec<String>, Failure> {
    gh(&["auth", "status", "--json", "hosts"], None).map(|text| parse_accounts(&text))
}

/// What to ask, leaving out projects without an account or not on GitHub.
pub fn requests(projects: &[Project], bindings: &[Binding]) -> Vec<Request> {
    projects
        .iter()
        .filter_map(|project| {
            let binding = bindings
                .iter()
                .filter(|binding| project.directory.starts_with(&binding.folder))
                .max_by_key(|binding| binding.folder.components().count())?;
            let branches: BTreeSet<&String> = project
                .worktrees
                .iter()
                .filter_map(|worktree| worktree.branch.as_ref())
                .collect();
            Some(Request {
                directory: project.directory.clone(),
                repository: project.repository.clone()?,
                account: binding.account.clone(),
                branches: branches.into_iter().cloned().collect(),
            })
        })
        .collect()
}

/// `now` is in milliseconds since the Unix epoch.
pub fn read(requests: &[Request], now: u64) -> Report {
    let mut tokens: BTreeMap<&str, Result<String, Failure>> = BTreeMap::new();
    for request in requests {
        tokens
            .entry(&request.account)
            .or_insert_with(|| token(&request.account));
    }
    Report {
        checked_at: now,
        accounts: tokens
            .iter()
            .map(|(login, token)| read_account(login, token))
            .collect(),
        projects: requests
            .iter()
            .map(|request| {
                let answer = tokens[request.account.as_str()]
                    .as_ref()
                    .map_err(|failure| *failure)
                    .and_then(|token| read_repository(request, token));
                ProjectReport {
                    directory: request.directory.clone(),
                    error: answer.as_ref().err().copied(),
                    repository: answer.ok(),
                }
            })
            .collect(),
    }
}

/// Kept only while the questions are asked.
fn token(account: &str) -> Result<String, Failure> {
    let args = [
        "auth",
        "token",
        "--hostname",
        "github.com",
        "--user",
        account,
    ];
    match gh(&args, None) {
        Ok(token) => Ok(token.trim().to_owned()),
        Err(Failure::NoGh) => Err(Failure::NoGh),
        Err(_) => Err(Failure::LoggedOut),
    }
}

fn read_account(login: &str, token: &Result<String, Failure>) -> AccountReport {
    const QUERY: &str = "query=query{\
        reviews:search(type:ISSUE,query:\"is:open is:pr archived:false review-requested:@me\"){issueCount}\
        issues:search(type:ISSUE,query:\"is:open is:issue archived:false assignee:@me\"){issueCount}}";
    let answer = token
        .as_ref()
        .map_err(|failure| *failure)
        .and_then(|token| gh(&["api", "graphql", "-f", QUERY], Some(token)))
        .and_then(|text| parse_account(&text));
    let (review_requests, assigned_issues) = answer.unwrap_or_default();
    AccountReport {
        login: login.to_owned(),
        review_requests,
        assigned_issues,
        error: answer.err(),
    }
}

fn read_repository(request: &Request, token: &str) -> Result<Repository, Failure> {
    const PULL: &str = "states:OPEN,first:5){nodes{number isCrossRepository isDraft mergeable \
        reviewDecision reviewThreads(first:100){nodes{isResolved}} \
        commits(last:1){nodes{commit{statusCheckRollup{state}}}}}}";
    let (owner, name) = request.repository.split_once('/').ok_or(Failure::Failed)?;
    // Names go as variables, never inside the query.
    let mut variables = String::from("$owner:String!,$name:String!");
    let mut pulls = String::new();
    let mut fields = vec![format!("owner={owner}"), format!("name={name}")];
    for (index, branch) in request.branches.iter().enumerate() {
        variables += &format!(",$b{index}:String!");
        pulls += &format!(" b{index}:pullRequests(headRefName:$b{index},{PULL}");
        fields.push(format!("b{index}={branch}"));
    }
    fields.push(format!(
        "query=query({variables}){{repository(owner:$owner,name:$name){{\
         issues(states:OPEN){{totalCount}} pullRequests(states:OPEN){{totalCount}} \
         latestRelease{{tagName}} vulnerabilityAlerts(states:OPEN){{totalCount}} \
         defaultBranchRef{{target{{...on Commit{{statusCheckRollup{{state}}}}}}}}{pulls}}}}}"
    ));
    let mut args = vec!["api", "graphql"];
    for field in &fields {
        args.extend(["-f", field]);
    }
    parse_repository(&gh(&args, Some(token))?, &request.branches)
}

fn parse_repository(text: &str, branches: &[String]) -> Result<Repository, Failure> {
    let answer: Value = serde_json::from_str(text).map_err(|_| Failure::Failed)?;
    let repository = &answer["data"]["repository"];
    if repository.is_null() {
        // GitHub does not tell a hidden repository from one that does not exist.
        let kind = answer["errors"][0]["type"].as_str();
        return Err(match kind {
            Some("NOT_FOUND" | "FORBIDDEN") => Failure::NoAccess,
            _ => Failure::Failed,
        });
    }
    let total = |field: &str| count(&repository[field]["totalCount"]);
    Ok(Repository {
        issues: total("issues"),
        pull_requests: total("pullRequests"),
        release: repository["latestRelease"]["tagName"]
            .as_str()
            .map(str::to_owned),
        checks: checks(&repository["defaultBranchRef"]["target"]),
        security_alerts: total("vulnerabilityAlerts"),
        branches: branches
            .iter()
            .enumerate()
            .filter_map(|(index, branch)| {
                nodes(&repository[format!("b{index}")])
                    .iter()
                    // A fork may use the same branch name.
                    .find(|pull| pull["isCrossRepository"] == false)
                    .map(|pull| pull_request(branch, pull))
            })
            .collect(),
    })
}

fn pull_request(branch: &str, pull: &Value) -> PullRequest {
    PullRequest {
        branch: branch.to_owned(),
        number: pull["number"].as_u64().unwrap_or_default(),
        draft: pull["isDraft"] == true,
        checks: checks(&pull["commits"]["nodes"][0]["commit"]),
        review: match pull["reviewDecision"].as_str() {
            Some("APPROVED") => Some(Review::Approved),
            Some("CHANGES_REQUESTED") => Some(Review::ChangesRequested),
            Some("REVIEW_REQUIRED") => Some(Review::Required),
            _ => None,
        },
        open_threads: nodes(&pull["reviewThreads"])
            .iter()
            .filter(|thread| thread["isResolved"] == false)
            .count() as u32,
        conflicting: match pull["mergeable"].as_str() {
            Some("CONFLICTING") => Some(true),
            Some("MERGEABLE") => Some(false),
            _ => None,
        },
    }
}

fn checks(commit: &Value) -> Option<Checks> {
    match commit["statusCheckRollup"]["state"].as_str()? {
        "SUCCESS" => Some(Checks::Passed),
        "FAILURE" | "ERROR" => Some(Checks::Failed),
        _ => Some(Checks::Running),
    }
}

fn nodes(connection: &Value) -> &[Value] {
    connection["nodes"].as_array().map_or(&[], Vec::as_slice)
}

fn count(value: &Value) -> u32 {
    value
        .as_u64()
        .and_then(|count| u32::try_from(count).ok())
        .unwrap_or_default()
}

/// Pull requests waiting for a review and issues assigned to the account.
fn parse_account(text: &str) -> Result<(u32, u32), Failure> {
    let answer: Value = serde_json::from_str(text).map_err(|_| Failure::Failed)?;
    let data = &answer["data"];
    if data["reviews"].is_null() || data["issues"].is_null() {
        return Err(Failure::Failed);
    }
    let total = |field: &str| count(&data[field]["issueCount"]);
    Ok((total("reviews"), total("issues")))
}

fn parse_accounts(text: &str) -> Vec<String> {
    let answer: Value = serde_json::from_str(text).unwrap_or_default();
    let accounts: BTreeSet<&str> = answer["hosts"]["github.com"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|account| account["state"] == "success")
        .filter_map(|account| account["login"].as_str())
        .collect();
    accounts.into_iter().map(str::to_owned).collect()
}
