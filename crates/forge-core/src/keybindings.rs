use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Keybinding {
    pub action: String,
    pub shortcut: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KeybindingProfile {
    pub name: String,
    pub bindings: BTreeMap<String, String>,
}

impl Default for KeybindingProfile {
    fn default() -> Self {
        let mut bindings = BTreeMap::new();
        bindings.insert("command_palette".to_string(), "Ctrl+K".to_string());
        bindings.insert("commit".to_string(), "Ctrl+Enter".to_string());
        bindings.insert("stage_all".to_string(), "Ctrl+Shift+A".to_string());
        bindings.insert("toggle_terminal".to_string(), "Ctrl+`".to_string());
        bindings.insert("fetch".to_string(), "Ctrl+Shift+F".to_string());
        Self {
            name: "default".to_string(),
            bindings,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkspaceProfile {
    pub repo_path: String,
    pub skin: String,
    pub locale: String,
    pub keybindings_profile: String,
    pub show_terminal_drawer: bool,
}

impl WorkspaceProfile {
    pub fn new(repo_path: impl Into<String>) -> Self {
        Self {
            repo_path: repo_path.into(),
            skin: "Default".to_string(),
            locale: "en".to_string(),
            keybindings_profile: "default".to_string(),
            show_terminal_drawer: false,
        }
    }
}
