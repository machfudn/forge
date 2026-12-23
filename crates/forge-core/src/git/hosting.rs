use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum PrState {
    Open,
    Closed,
    Merged,
    Draft,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PullRequestInfo {
    pub number: u64,
    pub title: String,
    pub author: String,
    pub source_branch: String,
    pub target_branch: String,
    pub state: PrState,
    pub url: String,
    pub ci_status: Option<CiCheckConclusion>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PrReviewComment {
    pub id: u64,
    pub author: String,
    pub path: String,
    pub line: usize,
    pub body: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum CiCheckConclusion {
    Success,
    Failure,
    Pending,
    Cancelled,
    Skipped,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CiPipelineRun {
    pub id: u64,
    pub name: String,
    pub branch: String,
    pub conclusion: CiCheckConclusion,
    pub url: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum IssueState {
    Open,
    Closed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct IssueInfo {
    pub number: u64,
    pub title: String,
    pub state: IssueState,
    pub labels: Vec<String>,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DeviceFlowPrompt {
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in_secs: u64,
}

/// Extract `#123` issue references from a commit message or branch name.
pub fn extract_issue_refs(text: &str) -> Vec<u64> {
    let mut refs = Vec::new();
    for token in text.split(|c: char| !c.is_ascii_alphanumeric() && c != '#') {
        if let Some(num_str) = token.strip_prefix('#') {
            if let Ok(num) = num_str.parse::<u64>() {
                if !refs.contains(&num) {
                    refs.push(num);
                }
            }
        }
    }
    refs
}

/// Suggest a branch name from an issue number and title.
pub fn branch_name_from_issue(number: u64, title: &str) -> String {
    let slug: String = title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let trimmed = slug
        .split('-')
        .filter(|s| !s.is_empty())
        .take(6)
        .collect::<Vec<_>>()
        .join("-");
    if trimmed.is_empty() {
        format!("issue-{number}")
    } else {
        format!("issue-{number}-{trimmed}")
    }
}
