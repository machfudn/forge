use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalDrawerState {
    pub is_open: bool,
    pub height_px: u32,
    pub working_dir: String,
    pub shell: String,
    pub command_history: Vec<String>,
}

impl Default for TerminalDrawerState {
    fn default() -> Self {
        let default_shell = if cfg!(windows) {
            "powershell.exe".to_string()
        } else {
            "bash".to_string()
        };
        Self {
            is_open: false,
            height_px: 220,
            working_dir: String::new(),
            shell: default_shell,
            command_history: Vec::new(),
        }
    }
}

impl TerminalDrawerState {
    pub fn toggle(&mut self) {
        self.is_open = !self.is_open;
    }

    pub fn record_command(&mut self, cmd: impl Into<String>) {
        let cmd = cmd.into();
        if !cmd.trim().is_empty() {
            self.command_history.push(cmd);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitHookKind {
    PreCommit,
    CommitMsg,
    PrePush,
    PostMerge,
}

impl GitHookKind {
    pub fn filename(&self) -> &'static str {
        match self {
            Self::PreCommit => "pre-commit",
            Self::CommitMsg => "commit-msg",
            Self::PrePush => "pre-push",
            Self::PostMerge => "post-merge",
        }
    }

    pub fn all() -> &'static [GitHookKind] {
        &[
            Self::PreCommit,
            Self::CommitMsg,
            Self::PrePush,
            Self::PostMerge,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomAction {
    pub name: String,
    pub command: String,
    pub working_dir: Option<String>,
}

pub fn list_installed_hooks(repo_path: &Path) -> Vec<(GitHookKind, bool)> {
    let hooks_dir = repo_path.join(".git").join("hooks");
    GitHookKind::all()
        .iter()
        .map(|&kind| {
            let exists = hooks_dir.join(kind.filename()).exists();
            (kind, exists)
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    SshEd25519,
    SshRsa,
    Gpg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyWizardStep {
    SelectKind,
    EnterIdentity,
    ReviewPublicKey,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeySetupState {
    pub kind: KeyKind,
    pub email: String,
    pub label: String,
    pub public_key_preview: Option<String>,
    pub step: KeyWizardStep,
}

impl Default for KeySetupState {
    fn default() -> Self {
        Self {
            kind: KeyKind::SshEd25519,
            email: String::new(),
            label: "Forge Desktop Key".to_string(),
            public_key_preview: None,
            step: KeyWizardStep::SelectKind,
        }
    }
}

impl KeySetupState {
    pub fn keygen_command_preview(&self) -> String {
        match self.kind {
            KeyKind::SshEd25519 => format!("ssh-keygen -t ed25519 -C \"{}\"", self.email),
            KeyKind::SshRsa => format!("ssh-keygen -t rsa -b 4096 -C \"{}\"", self.email),
            KeyKind::Gpg => "gpg --full-generate-key".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_drawer_toggle_and_history() {
        let mut drawer = TerminalDrawerState::default();
        assert!(!drawer.is_open);
        drawer.toggle();
        assert!(drawer.is_open);
        drawer.record_command("git status");
        assert_eq!(drawer.command_history, vec!["git status"]);
    }

    #[test]
    fn key_setup_generates_expected_command() {
        let state = KeySetupState {
            email: "dev@example.com".into(),
            ..Default::default()
        };
        assert_eq!(
            state.keygen_command_preview(),
            "ssh-keygen -t ed25519 -C \"dev@example.com\""
        );
    }
}
