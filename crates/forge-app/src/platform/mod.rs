use std::path::PathBuf;

/// Returns the platform-appropriate primary modifier key label ("Cmd" on macOS, "Ctrl" elsewhere).
pub const fn primary_modifier_label() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "Cmd"
    }
    #[cfg(not(target_os = "macos"))]
    {
        "Ctrl"
    }
}

/// Opens a native folder picker dialog for selecting a Git repository.
pub fn pick_repository_folder() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Open Git Repository")
        .pick_folder()
}

/// Opens a URL or local path in the operating system's default handler.
pub fn open_external(target: &str) -> Result<(), String> {
    open::that(target).map_err(|e| format!("Failed to open '{target}': {e}"))
}
