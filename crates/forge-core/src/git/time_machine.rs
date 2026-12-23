use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RebaseAction {
    Pick,
    Reword,
    Edit,
    Squash,
    Fixup,
    Drop,
}

impl RebaseAction {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pick => "pick",
            Self::Reword => "reword",
            Self::Edit => "edit",
            Self::Squash => "squash",
            Self::Fixup => "fixup",
            Self::Drop => "drop",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebaseEntry {
    pub sha: String,
    pub message: String,
    pub action: RebaseAction,
}

#[derive(Debug, Clone, Default)]
pub struct InteractiveRebasePlan {
    pub onto_ref: String,
    pub entries: Vec<RebaseEntry>,
}

impl InteractiveRebasePlan {
    pub fn new(onto_ref: impl Into<String>, entries: Vec<RebaseEntry>) -> Self {
        Self {
            onto_ref: onto_ref.into(),
            entries,
        }
    }

    pub fn move_up(&mut self, index: usize) -> bool {
        if index > 0 && index < self.entries.len() {
            self.entries.swap(index - 1, index);
            true
        } else {
            false
        }
    }

    pub fn move_down(&mut self, index: usize) -> bool {
        if index + 1 < self.entries.len() {
            self.entries.swap(index, index + 1);
            true
        } else {
            false
        }
    }

    pub fn set_action(&mut self, index: usize, action: RebaseAction) -> bool {
        if let Some(entry) = self.entries.get_mut(index) {
            entry.action = action;
            true
        } else {
            false
        }
    }

    pub fn to_todo_script(&self) -> String {
        self.entries
            .iter()
            .map(|e| format!("{} {} {}", e.action.as_str(), e.sha, e.message))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BisectSessionState {
    pub active: bool,
    pub current_sha: Option<String>,
    pub good_commits: Vec<String>,
    pub bad_commits: Vec<String>,
    pub total_commits_in_range: usize,
}

impl Default for BisectSessionState {
    fn default() -> Self {
        Self {
            active: false,
            current_sha: None,
            good_commits: Vec::new(),
            bad_commits: Vec::new(),
            total_commits_in_range: 0,
        }
    }
}

impl BisectSessionState {
    pub fn remaining_steps_estimate(&self) -> usize {
        if !self.active || self.total_commits_in_range <= 1 {
            return 0;
        }
        (self.total_commits_in_range as f64).log2().ceil() as usize
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReflogEntry {
    pub sha: String,
    pub selector: String,
    pub action: String,
    pub message: String,
}

pub fn parse_reflog_output(output: &str) -> Vec<ReflogEntry> {
    output
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(4, '\x1f');
            let sha = parts.next()?.trim().to_string();
            let selector = parts.next()?.trim().to_string();
            let action = parts.next()?.trim().to_string();
            let message = parts.next().unwrap_or("").trim().to_string();
            if sha.is_empty() {
                None
            } else {
                Some(ReflogEntry {
                    sha,
                    selector,
                    action,
                    message,
                })
            }
        })
        .collect()
}

pub fn list_reflog(repo_path: &Path, limit: usize) -> Result<Vec<ReflogEntry>, String> {
    let out = Command::new("git")
        .current_dir(repo_path)
        .args([
            "reflog",
            &format!("-n{limit}"),
            "--format=%h%x1f%gd%x1f%gs%x1f%s",
        ])
        .output()
        .map_err(|e| format!("Failed to run git reflog: {e}"))?;

    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }

    Ok(parse_reflog_output(&String::from_utf8_lossy(&out.stdout)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interactive_rebase_plan_reorder_and_script() {
        let mut plan = InteractiveRebasePlan::new(
            "main",
            vec![
                RebaseEntry {
                    sha: "abc1234".into(),
                    message: "feat: one".into(),
                    action: RebaseAction::Pick,
                },
                RebaseEntry {
                    sha: "def5678".into(),
                    message: "fix: two".into(),
                    action: RebaseAction::Pick,
                },
            ],
        );

        assert!(plan.move_up(1));
        assert!(plan.set_action(1, RebaseAction::Squash));
        let script = plan.to_todo_script();
        assert_eq!(script, "pick def5678 fix: two\nsquash abc1234 feat: one");
    }

    #[test]
    fn bisect_remaining_steps_estimate_works() {
        let state = BisectSessionState {
            active: true,
            total_commits_in_range: 16,
            ..Default::default()
        };
        assert_eq!(state.remaining_steps_estimate(), 4);
    }

    #[test]
    fn parse_reflog_output_parses_entries() {
        let raw = "a1b2c3d\x1fHEAD@{0}\x1fcommit: add feature\x1fadd feature\n";
        let entries = parse_reflog_output(raw);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].sha, "a1b2c3d");
        assert_eq!(entries[0].selector, "HEAD@{0}");
    }
}
