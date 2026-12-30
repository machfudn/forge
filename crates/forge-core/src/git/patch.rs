use super::cli;
use std::io::Write;
use std::process::Stdio;

/// Stage or unstage specific line indices (0-based within a hunk's diff lines) using `git apply --cached`.
pub fn apply_patch_to_index(repo: &str, patch: &str, reverse: bool) -> Result<(), String> {
    let mut args = vec!["apply", "--cached", "--unidiff-zero"];
    if reverse {
        args.push("--reverse");
    }
    args.push("-");

    let mut child = crate::system::command_no_window("git")
        .args(&args)
        .current_dir(repo)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn git apply: {e}"))?;

    if let Some(stdin) = child.stdin.as_mut() {
        stdin
            .write_all(patch.as_bytes())
            .map_err(|e| format!("Failed to write patch to git apply: {e}"))?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Failed to wait for git apply: {e}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

/// Build a minimal unified diff patch for a single hunk header + selected lines.
pub fn build_hunk_patch(file_path: &str, hunk_header: &str, lines: &[String]) -> String {
    let mut out = format!("--- a/{file_path}\n+++ b/{file_path}\n{hunk_header}\n");
    for line in lines {
        out.push_str(line);
        if !line.ends_with('\n') {
            out.push('\n');
        }
    }
    out
}

pub fn stage_hunk_patch(repo: &str, patch: &str) -> Result<(), String> {
    apply_patch_to_index(repo, patch, false)
}

pub fn unstage_hunk_patch(repo: &str, patch: &str) -> Result<(), String> {
    apply_patch_to_index(repo, patch, true)
}

/// Discard a working-tree hunk patch.
pub fn discard_hunk_patch(repo: &str, patch: &str) -> Result<(), String> {
    let _ = cli::run(repo, &["status", "--porcelain"])?;
    let mut child = crate::system::command_no_window("git")
        .args(["apply", "--reverse", "--unidiff-zero", "-"])
        .current_dir(repo)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn git apply: {e}"))?;

    if let Some(stdin) = child.stdin.as_mut() {
        stdin
            .write_all(patch.as_bytes())
            .map_err(|e| format!("Failed to write patch: {e}"))?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Failed to wait for git apply: {e}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}
