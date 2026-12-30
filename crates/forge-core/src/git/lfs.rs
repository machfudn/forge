use super::cli;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LfsFile {
    pub oid: String,
    pub path: String,
    pub is_pointer: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LfsStatus {
    pub installed: bool,
    pub tracked_patterns: Vec<String>,
    pub files: Vec<LfsFile>,
}

pub fn is_lfs_installed(repo: &str) -> bool {
    cli::run(repo, &["lfs", "version"]).is_ok()
}

pub fn list_lfs_tracked_patterns(repo: &str) -> Result<Vec<String>, String> {
    let out = cli::run(repo, &["lfs", "track"])?;
    let mut patterns = Vec::new();
    for line in out.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("Listing tracked patterns") {
            continue;
        }
        if let Some((pattern, _)) = trimmed.split_once('(') {
            patterns.push(pattern.trim().to_string());
        } else {
            patterns.push(trimmed.to_string());
        }
    }
    Ok(patterns)
}

pub fn list_lfs_files(repo: &str) -> Result<Vec<LfsFile>, String> {
    let out = cli::run(repo, &["lfs", "ls-files"])?;
    let mut files = Vec::new();
    for line in out.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.splitn(3, char::is_whitespace);
        let oid = parts.next().unwrap_or("").to_string();
        let marker = parts.next().unwrap_or("-");
        let path = parts.next().unwrap_or("").trim().to_string();
        if !path.is_empty() {
            files.push(LfsFile {
                oid,
                path,
                is_pointer: marker != "*",
            });
        }
    }
    Ok(files)
}

pub fn get_lfs_status(repo: &str) -> LfsStatus {
    let installed = is_lfs_installed(repo);
    if !installed {
        return LfsStatus {
            installed: false,
            tracked_patterns: Vec::new(),
            files: Vec::new(),
        };
    }
    LfsStatus {
        installed: true,
        tracked_patterns: list_lfs_tracked_patterns(repo).unwrap_or_default(),
        files: list_lfs_files(repo).unwrap_or_default(),
    }
}

pub fn lfs_track(repo: &str, pattern: &str) -> Result<String, String> {
    cli::run(repo, &["lfs", "track", pattern])
}

pub fn lfs_untrack(repo: &str, pattern: &str) -> Result<String, String> {
    cli::run(repo, &["lfs", "untrack", pattern])
}

pub fn lfs_pull(repo: &str) -> Result<String, String> {
    cli::run(repo, &["lfs", "pull"])
}

pub fn lfs_fetch(repo: &str) -> Result<String, String> {
    cli::run(repo, &["lfs", "fetch"])
}

pub fn lfs_prune(repo: &str) -> Result<String, String> {
    cli::run(repo, &["lfs", "prune"])
}
