use super::cli;
use super::compare::validate_git_ref;
use super::remote::{parse_ahead_behind_output, AheadBehind};
use super::stash::{stash_apply, stash_drop, stash_save};
use super::status::inspect;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct BranchInfo {
    pub name: String,
    pub is_current: bool,
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub is_pushed: bool,
    pub upstream_gone: bool,
    pub is_remote: bool,
    pub remote_name: Option<String>,
}

fn parse_track_counts(track: &str) -> (usize, usize, bool) {
    let mut ahead = 0;
    let mut behind = 0;
    let mut gone = false;
    for part in track.split(',') {
        let p = part.trim();
        if p == "gone" {
            gone = true;
        } else if let Some(rest) = p.strip_prefix("ahead ") {
            ahead = rest.trim().parse::<usize>().unwrap_or(0);
        } else if let Some(rest) = p.strip_prefix("behind ") {
            behind = rest.trim().parse::<usize>().unwrap_or(0);
        }
    }
    (ahead, behind, gone)
}

pub fn list_branches(repo: &str) -> Result<Vec<BranchInfo>, String> {
    let out = cli::run(
        repo,
        &[
            "for-each-ref",
            "--format=%(refname)\x1f%(HEAD)\x1f%(refname:short)\x1f%(objectname)\x1f%(upstream:short)\x1f%(upstream:track,nobracket)",
            "refs/heads",
            "refs/remotes",
        ],
    )?;

    struct LocalBranchRaw {
        name: String,
        is_current: bool,
        oid: String,
        upstream: Option<String>,
        ahead: usize,
        behind: usize,
        upstream_gone: bool,
    }

    let mut local_raw = Vec::new();
    let mut remote_refs: Vec<(String, String)> = Vec::new();

    for line in out.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\x1f').collect();
        if cols.len() < 4 {
            continue;
        }
        let refname = cols[0].trim();
        let short = cols[2].trim();
        let oid = cols[3].trim();

        if refname.starts_with("refs/remotes/") {
            if refname.ends_with("/HEAD") || short.ends_with("/HEAD") || !short.contains('/') {
                continue;
            }
            if !short.is_empty() {
                remote_refs.push((short.to_string(), oid.to_string()));
            }
            continue;
        }

        if !refname.starts_with("refs/heads/") || short.is_empty() {
            continue;
        }

        let is_current = cols[1].trim() == "*";
        let upstream = cols
            .get(4)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let track = cols.get(5).map(|s| s.trim()).unwrap_or("");
        let (ahead, behind, upstream_gone) = parse_track_counts(track);

        local_raw.push(LocalBranchRaw {
            name: short.to_string(),
            is_current,
            oid: oid.to_string(),
            upstream,
            ahead,
            behind,
            upstream_gone,
        });
    }

    let mut branches = Vec::with_capacity(local_raw.len());
    let mut pending_rev_list: Vec<(usize, String, String)> = Vec::new();

    for item in local_raw {
        if item.upstream.is_some() {
            let is_pushed = !item.upstream_gone && item.ahead == 0;
            branches.push(BranchInfo {
                name: item.name,
                is_current: item.is_current,
                upstream: item.upstream,
                ahead: item.ahead,
                behind: item.behind,
                is_pushed,
                upstream_gone: item.upstream_gone,
                is_remote: false,
                remote_name: None,
            });
            continue;
        }

        let suffix = format!("/{}", item.name);
        if let Some((rem_ref, rem_oid)) = remote_refs.iter().find(|(r, _)| r.ends_with(&suffix)) {
            let idx = branches.len();
            if !item.oid.is_empty() && item.oid == *rem_oid {
                branches.push(BranchInfo {
                    name: item.name,
                    is_current: item.is_current,
                    upstream: None,
                    ahead: 0,
                    behind: 0,
                    is_pushed: true,
                    upstream_gone: false,
                    is_remote: false,
                    remote_name: None,
                });
            } else {
                let spec = format!("{}...{}", item.name, rem_ref);
                branches.push(BranchInfo {
                    name: item.name,
                    is_current: item.is_current,
                    upstream: None,
                    ahead: 0,
                    behind: 0,
                    is_pushed: false,
                    upstream_gone: false,
                    is_remote: false,
                    remote_name: None,
                });
                pending_rev_list.push((idx, spec, rem_ref.clone()));
            }
        } else {
            branches.push(BranchInfo {
                name: item.name,
                is_current: item.is_current,
                upstream: None,
                ahead: item.ahead,
                behind: item.behind,
                is_pushed: false,
                upstream_gone: item.upstream_gone,
                is_remote: false,
                remote_name: None,
            });
        }
    }

    if !pending_rev_list.is_empty() {
        let results: Vec<(usize, Option<AheadBehind>)> = std::thread::scope(|s| {
            let handles: Vec<_> = pending_rev_list
                .iter()
                .map(|(idx, spec, _)| {
                    let idx = *idx;
                    let spec = spec.as_str();
                    s.spawn(move || {
                        let ab = cli::run(repo, &["rev-list", "--left-right", "--count", spec])
                            .ok()
                            .map(|out| parse_ahead_behind_output(&out));
                        (idx, ab)
                    })
                })
                .collect();
            handles.into_iter().map(|h| h.join().unwrap_or((0, None))).collect()
        });
        for (idx, ab_opt) in results {
            if let Some(ab) = ab_opt {
                if let Some(b) = branches.get_mut(idx) {
                    b.ahead = ab.ahead;
                    b.behind = ab.behind;
                    b.is_pushed = ab.ahead == 0;
                }
            } else if let Some(b) = branches.get_mut(idx) {
                b.is_pushed = true;
            }
        }
    }

    for (rem_short, _) in remote_refs {
        let remote_name = rem_short.split('/').next().map(ToString::to_string);
        branches.push(BranchInfo {
            name: rem_short.clone(),
            is_current: false,
            upstream: Some(rem_short),
            ahead: 0,
            behind: 0,
            is_pushed: true,
            upstream_gone: false,
            is_remote: true,
            remote_name,
        });
    }

    Ok(branches)
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SwitchBranchOptions {
    pub carry_files: bool,
    pub carry_commits: bool,
    pub commit_hashes: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SwitchBranchResult {
    pub switched_to: String,
    pub stashed: bool,
    pub restored_files: bool,
    pub carried_commits: usize,
    pub conflict_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalCommitSummary {
    pub hash: String,
    pub short_hash: String,
    pub subject: String,
}

fn has_working_tree_changes(repo: &str) -> Result<bool, String> {
    let status = cli::run(repo, &["status", "--porcelain"])?;
    Ok(!status.trim().is_empty())
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct LocalCommitInfo {
    pub sha: String,
    pub short_sha: String,
    pub summary: String,
    pub is_merge: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct BranchSwitchPreview {
    pub source_branch: String,
    pub target_branch: String,
    pub dirty_files: Vec<String>,
    pub local_commits: Vec<LocalCommitInfo>,
    pub changed_files: Vec<String>,
    pub changed_count: usize,
    pub overlapping_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct BranchSwitchOutcome {
    pub target_branch: String,
    pub carried_files: bool,
    pub carried_commits: usize,
    pub stash_ref: Option<String>,
    pub warnings: Vec<String>,
    pub has_conflicts: bool,
    pub conflicted_files: Vec<String>,
}

fn range_local_commits(
    repo: &str,
    target: &str,
    source: &str,
) -> Result<Vec<LocalCommitInfo>, String> {
    let range = format!("{target}..{source}");
    let merges: HashSet<String> = cli::run(repo, &["rev-list", "--merges", &range])?
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    let out = cli::run(
        repo,
        &["log", "--reverse", "--format=%H\u{1f}%h\u{1f}%s", &range],
    )?;
    let mut commits = Vec::new();
    for line in out.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\u{1f}').collect();
        if cols.len() >= 3 {
            let sha = cols[0].trim().to_string();
            commits.push(LocalCommitInfo {
                is_merge: merges.contains(&sha),
                sha,
                short_sha: cols[1].trim().to_string(),
                summary: cols[2].trim().to_string(),
            });
        }
    }
    Ok(commits)
}

pub fn get_portable_local_commits(
    repo: &str,
    target_branch: &str,
) -> Result<Vec<LocalCommitSummary>, String> {
    let branch = target_branch.trim();
    if branch.is_empty() || branch.starts_with('-') {
        return Err("Nama branch tidak valid".into());
    }
    Ok(range_local_commits(repo, branch, "HEAD")
        .unwrap_or_default()
        .into_iter()
        .map(|c| LocalCommitSummary {
            hash: c.sha,
            short_hash: c.short_sha,
            subject: c.summary,
        })
        .collect())
}

fn checkout_branch_internal(repo: &str, branch: &str) -> Result<String, String> {
    let local_ref = format!("refs/heads/{branch}");
    if cli::run(repo, &["show-ref", "--verify", "--quiet", &local_ref]).is_ok() {
        cli::run(repo, &["checkout", branch])?;
        return Ok(branch.to_string());
    }
    let remote_ref = format!("refs/remotes/{branch}");
    if cli::run(repo, &["show-ref", "--verify", "--quiet", &remote_ref]).is_ok() {
        if let Some((_, local_name)) = branch.split_once('/') {
            if !local_name.is_empty() && !local_name.starts_with('-') {
                let target_local_ref = format!("refs/heads/{local_name}");
                if cli::run(repo, &["show-ref", "--verify", "--quiet", &target_local_ref]).is_ok() {
                    cli::run(repo, &["checkout", local_name])?;
                    return Ok(local_name.to_string());
                }
                cli::run(repo, &["checkout", "-b", local_name, "--track", branch])?;
                return Ok(local_name.to_string());
            }
        }
    }
    cli::run(repo, &["checkout", branch])?;
    Ok(branch.to_string())
}

pub fn switch_branch(
    repo: &str,
    branch_name: &str,
    options: Option<SwitchBranchOptions>,
) -> Result<SwitchBranchResult, String> {
    let branch = branch_name.trim();
    if branch.is_empty() || branch.starts_with('-') {
        return Err("Nama branch tidak valid".into());
    }

    let opts = options.unwrap_or_default();
    let mut stashed = false;

    if (opts.carry_files || opts.carry_commits) && has_working_tree_changes(repo)? {
        let stash_msg = format!("forge-auto-switch-{branch}");
        cli::run(repo, &["stash", "push", "-u", "-m", &stash_msg])?;
        stashed = true;
    }

    let resolved_branch = checkout_branch_internal(repo, branch)?;

    let mut carried_commits = 0usize;
    let mut conflict_message: Option<String> = None;

    if opts.carry_commits {
        let hashes = match opts.commit_hashes {
            Some(list) => list,
            None => Vec::new(),
        };
        if !hashes.is_empty() {
            let mut args = vec!["cherry-pick"];
            let hash_refs: Vec<&str> = hashes.iter().map(String::as_str).collect();
            args.extend(hash_refs);
            match cli::run(repo, &args) {
                Ok(_) => {
                    carried_commits = hashes.len();
                }
                Err(err) => {
                    conflict_message = Some(format!(
                        "Konflik saat memindahkan commit lokal: {err}"
                    ));
                    return Ok(SwitchBranchResult {
                        switched_to: resolved_branch,
                        stashed,
                        restored_files: false,
                        carried_commits,
                        conflict_message,
                    });
                }
            }
        }
    }

    let mut restored_files = false;
    if opts.carry_files && stashed {
        match cli::run(repo, &["stash", "pop"]) {
            Ok(_) => {
                restored_files = true;
            }
            Err(err) => {
                conflict_message = Some(format!(
                    "Konflik saat mengembalikan file lokal dari stash: {err}"
                ));
            }
        }
    }

    Ok(SwitchBranchResult {
        switched_to: resolved_branch,
        stashed,
        restored_files,
        carried_commits,
        conflict_message,
    })
}

fn validated_switch_target(target: &str) -> Result<String, String> {
    let t = target.trim();
    if t.is_empty() || t.starts_with('-') {
        return Err("Nama branch tidak valid".into());
    }
    Ok(validate_git_ref(t)?.to_string())
}

pub fn preview_branch_switch(
    repo: &str,
    target: &str,
) -> Result<BranchSwitchPreview, String> {
    let target = validated_switch_target(target)?;
    let source = cli::run(repo, &["branch", "--show-current"])?
        .trim()
        .to_string();
    if source.is_empty() {
        return Err("Tidak dapat berpindah dari HEAD terlepas (detached HEAD)".into());
    }
    let status = inspect(repo)?;
    let dirty_files: Vec<String> = status.files.iter().map(|f| f.path.clone()).collect();
    let local_commits = range_local_commits(repo, &target, &source)?;
    let diff_spec = format!("{source}...{target}");
    let changed_files: Vec<String> = cli::run(repo, &["diff", "--name-only", &diff_spec])?
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    let dirty_set: HashSet<&str> = dirty_files.iter().map(String::as_str).collect();
    let overlapping_files: Vec<String> = changed_files
        .iter()
        .filter(|f| dirty_set.contains(f.as_str()))
        .cloned()
        .collect();
    let changed_count = changed_files.len();
    let changed_files: Vec<String> = changed_files.into_iter().take(50).collect();
    Ok(BranchSwitchPreview {
        source_branch: source,
        target_branch: target,
        dirty_files,
        local_commits,
        changed_files,
        changed_count,
        overlapping_files,
    })
}

pub fn switch_branch_with_carry(
    repo: &str,
    target: &str,
    carry_mode: &str,
) -> Result<BranchSwitchOutcome, String> {
    let mode = carry_mode.trim();
    if !matches!(mode, "both" | "files_only" | "commits_only" | "neither" | "direct") {
        return Err(format!("Mode carry tidak dikenal: {carry_mode}"));
    }
    let target = validated_switch_target(target)?;
    if mode == "direct" {
        let resolved = checkout_branch_internal(repo, &target)?;
        return Ok(BranchSwitchOutcome {
            target_branch: resolved,
            carried_files: false,
            carried_commits: 0,
            stash_ref: None,
            warnings: Vec::new(),
            has_conflicts: false,
            conflicted_files: Vec::new(),
        });
    }
    let preview = preview_branch_switch(repo, &target)?;
    let status = inspect(repo)?;
    if status.in_merge
        || status.in_rebase
        || status.in_cherry_pick
        || status.in_revert
        || status.in_bisect
        || status.has_conflicts
    {
        return Err("Selesaikan operasi yang sedang berjalan (merge/rebase/cherry-pick/revert/bisect) atau konflik terlebih dahulu".into());
    }
    let mut stash_created = false;
    if !preview.dirty_files.is_empty() {
        stash_save(
            repo,
            Some(&format!("Auto-stash sebelum checkout ke {target}")),
        )?;
        stash_created = true;
    }
    let resolved = match checkout_branch_internal(repo, &target) {
        Ok(v) => v,
        Err(e) => {
            return Err(if stash_created {
                format!("Gagal berpindah ke {target}. Perubahan tersimpan di stash. {e}")
            } else {
                e
            })
        }
    };
    let mut warnings: Vec<String> = Vec::new();
    let mut carried_commits = 0usize;
    if mode == "both" || mode == "commits_only" {
        for commit in &preview.local_commits {
            if commit.is_merge {
                warnings.push(format!("Commit merge {} dilewati", commit.short_sha));
                continue;
            }
            match cli::run(repo, &["cherry-pick", &commit.sha]) {
                Ok(_) => carried_commits += 1,
                Err(e)
                    if e.contains("previous cherry-pick is now empty")
                        || e.contains("cherry-pick --skip") =>
                {
                    let _ = cli::run(repo, &["cherry-pick", "--skip"]);
                    warnings.push(format!("Commit {} sudah ada / kosong, dilewati", commit.short_sha));
                }
                Err(e) => {
                    let post_status = inspect(repo).ok();
                    let conflicted_files: Vec<String> = post_status
                        .as_ref()
                        .map(|s| {
                            s.files
                                .iter()
                                .filter(|f| f.is_conflict)
                                .map(|f| f.path.clone())
                                .collect()
                        })
                        .unwrap_or_default();
                    let has_conflicts = post_status.as_ref().map(|s| s.has_conflicts).unwrap_or(false)
                        || !conflicted_files.is_empty();
                    if has_conflicts {
                        warnings.push(format!(
                            "Cherry-pick {} menimbulkan konflik.",
                            commit.short_sha
                        ));
                        let stash_ref = if stash_created {
                            Some("stash@{0}".to_string())
                        } else {
                            None
                        };
                        return Ok(BranchSwitchOutcome {
                            target_branch: resolved,
                            carried_files: false,
                            carried_commits,
                            stash_ref,
                            warnings,
                            has_conflicts: true,
                            conflicted_files,
                        });
                    }
                    return Err(format!("Berhasil pindah ke {resolved}, tetapi cherry-pick {} gagal: {e}. Selesaikan konflik lalu Continue, atau Abort dari panel operasi. Perubahan file tetap di stash@{{0}}.", commit.short_sha))
                }
            }
        }
    }
    let mut carried_files = false;
    let mut stash_ref: Option<String> = None;
    if (mode == "both" || mode == "files_only") && stash_created {
        match stash_apply(repo, Some("stash@{0}")) {
            Ok(_) => {
                let _ = stash_drop(repo, Some("stash@{0}"));
                carried_files = true;
            }
            Err(e) => {
                warnings.push(format!(
                    "File tidak dapat diterapkan otomatis dan tetap di stash@{{0}}: {e}"
                ));
                stash_ref = Some("stash@{0}".to_string());
            }
        }
    } else if stash_created {
        stash_ref = Some("stash@{0}".to_string());
    }
    let post_status = inspect(repo).ok();
    let conflicted_files: Vec<String> = post_status
        .as_ref()
        .map(|s| {
            s.files
                .iter()
                .filter(|f| f.is_conflict)
                .map(|f| f.path.clone())
                .collect()
        })
        .unwrap_or_default();
    let has_conflicts = post_status.as_ref().map(|s| s.has_conflicts).unwrap_or(false)
        || !conflicted_files.is_empty();
    Ok(BranchSwitchOutcome {
        target_branch: resolved,
        carried_files,
        carried_commits,
        stash_ref,
        warnings,
        has_conflicts,
        conflicted_files,
    })
}

pub fn rollback_branch_switch(
    repo: &str,
    source_branch: &str,
    stash_ref: Option<&str>,
) -> Result<(), String> {
    let status = inspect(repo)?;
    if status.in_cherry_pick {
        let _ = cli::run(repo, &["cherry-pick", "--abort"]);
    } else if status.in_merge {
        let _ = cli::run(repo, &["merge", "--abort"]);
    }
    let after_abort = inspect(repo)?;
    if after_abort.has_conflicts {
        cli::run(repo, &["reset", "--hard", "HEAD"])?;
    }
    checkout_branch_internal(repo, source_branch)?;
    if let Some(ref_name) = stash_ref {
        if stash_apply(repo, Some(ref_name)).is_ok() {
            let _ = stash_drop(repo, Some(ref_name));
        }
    }
    Ok(())
}

pub fn create_branch(repo: &str, branch_name: &str) -> Result<(), String> {
    let branch = branch_name.trim();
    if branch.is_empty() || branch.starts_with('-') {
        return Err("Nama branch tidak valid".into());
    }
    cli::run(repo, &["checkout", "-b", branch]).map(|_| ())
}

pub fn delete_branch(repo: &str, branch_name: &str, force: bool) -> Result<String, String> {
    let branch = branch_name.trim();
    if branch.is_empty() || branch.starts_with('-') {
        return Err("Nama branch tidak valid".into());
    }
    let flag = if force { "-D" } else { "-d" };
    cli::run(repo, &["branch", flag, branch])
}

pub fn rename_branch(repo: &str, old_name: &str, new_name: &str) -> Result<String, String> {
    let old_b = old_name.trim();
    let new_b = new_name.trim();
    if old_b.is_empty() || old_b.starts_with('-') || new_b.is_empty() || new_b.starts_with('-') {
        return Err("Nama branch tidak valid".into());
    }
    cli::run(repo, &["branch", "-m", old_b, new_b])
}

pub fn merge_branch(repo: &str, target_branch: &str, message: Option<&str>) -> Result<String, String> {
    let target = target_branch.trim();
    if target.is_empty() || target.starts_with('-') {
        return Err("Nama branch target tidak valid".into());
    }
    if let Some(m) = message {
        if m.contains('\0') {
            return Err("Pesan merge commit tidak valid".into());
        }
    }
    let msg_trimmed = message.map(str::trim).filter(|s| !s.is_empty());
    if cli::run(repo, &["rev-parse", "--verify", "--quiet", &format!("{target}^{{commit}}")]).is_err() {
        return Err(format!("Branch target tidak ditemukan: {target}"));
    }
    match msg_trimmed {
        Some(m) => cli::run(repo, &["merge", "-m", m, target]),
        None => cli::run(repo, &["merge", "--no-edit", target]),
    }
}

pub fn compare_branches(repo: &str, base: &str, target: &str) -> Result<AheadBehind, String> {
    let b = base.trim();
    let t = target.trim();
    if b.is_empty() || b.starts_with('-') || t.is_empty() || t.starts_with('-') {
        return Err("Nama branch tidak valid".into());
    }
    let spec = format!("{b}...{t}");
    let out = cli::run(repo, &["rev-list", "--left-right", "--count", &spec])?;
    Ok(parse_ahead_behind_output(&out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_invalid_branch_names() {
        assert!(switch_branch("/tmp", "  ", None).is_err());
        assert!(switch_branch("/tmp", "-invalid", None).is_err());
        assert!(create_branch("/tmp", " ").is_err());
        assert!(create_branch("/tmp", "--force").is_err());
        assert!(delete_branch("/tmp", " ", false).is_err());
        assert!(delete_branch("/tmp", "-D", true).is_err());
        assert!(rename_branch("/tmp", " ", "new", ).is_err());
        assert!(rename_branch("/tmp", "old", "-invalid").is_err());
        assert!(merge_branch("/tmp", " ", None).is_err());
        assert!(merge_branch("/tmp", "-m", None).is_err());
        assert!(compare_branches("/tmp", " -b", "main").is_err());
        assert!(compare_branches("/tmp", "main", "").is_err());
    }

    #[test]
    fn list_branches_reports_push_status_per_branch() {
        use std::process::Command;
        use std::time::{SystemTime, UNIX_EPOCH};

        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("forge-branch-push-test-{nanos}"));
        let bare = root.join("bare.git");
        let local = root.join("local");
        std::fs::create_dir_all(&bare).unwrap();
        std::fs::create_dir_all(&local).unwrap();

        let run_git = |cwd: &std::path::Path, args: &[&str]| {
            let out = Command::new("git").args(args).current_dir(cwd).output().unwrap();
            assert!(
                out.status.success(),
                "git {:?} failed: {}",
                args,
                String::from_utf8_lossy(&out.stderr)
            );
        };

        run_git(&bare, &["init", "--bare"]);
        run_git(&local, &["init", "-b", "main"]);
        run_git(&local, &["config", "user.name", "Tester"]);
        run_git(&local, &["config", "user.email", "tester@example.com"]);
        run_git(&local, &["remote", "add", "origin", bare.to_str().unwrap()]);

        std::fs::write(local.join("a.txt"), "one\n").unwrap();
        run_git(&local, &["add", "a.txt"]);
        run_git(&local, &["commit", "-m", "init"]);
        run_git(&local, &["push", "-u", "origin", "main"]);
        run_git(&local, &["checkout", "-b", "feat/unpushed"]);
        std::fs::write(local.join("b.txt"), "two\n").unwrap();
        run_git(&local, &["add", "b.txt"]);
        run_git(&local, &["commit", "-m", "feat"]);

        let branches = list_branches(local.to_str().unwrap()).unwrap();
        let main_b = branches.iter().find(|b| b.name == "main").unwrap();
        assert!(main_b.is_pushed);
        assert_eq!(main_b.upstream.as_deref(), Some("origin/main"));
        assert!(!main_b.is_current);
        assert!(branches.iter().all(|b| b.name != "origin" && !b.name.ends_with("/HEAD")));
        let feat_b = branches.iter().find(|b| b.name == "feat/unpushed").unwrap();
        assert!(!feat_b.is_pushed);
        assert!(feat_b.upstream.is_none());
        assert!(feat_b.is_current);

        run_git(&local, &["checkout", "-b", "remote-only"]);
        std::fs::write(local.join("c.txt"), "three\n").unwrap();
        run_git(&local, &["add", "c.txt"]);
        run_git(&local, &["commit", "-m", "remote branch commit"]);
        run_git(&local, &["push", "origin", "remote-only"]);
        run_git(&local, &["checkout", "main"]);
        run_git(&local, &["branch", "-D", "remote-only"]);

        let all_branches = list_branches(local.to_str().unwrap()).unwrap();
        let remote_only = all_branches
            .iter()
            .find(|b| b.is_remote && b.name == "origin/remote-only")
            .expect("remote-only branch must be returned by list_branches");
        assert_eq!(remote_only.remote_name.as_deref(), Some("origin"));

        switch_branch(local.to_str().unwrap(), "origin/remote-only", None).unwrap();
        let after_switch = list_branches(local.to_str().unwrap()).unwrap();
        let checked_out = after_switch
            .iter()
            .find(|b| !b.is_remote && b.name == "remote-only")
            .expect("checking out remote branch should create local tracking branch");
        assert!(checked_out.is_current);
        assert_eq!(checked_out.upstream.as_deref(), Some("origin/remote-only"));
        let _ = std::fs::remove_dir_all(&root);
    }

    fn carry_git(local: &std::path::Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(local)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    fn setup_carry_repo(tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("forge-carry-{tag}-{nanos}"));
        let local = root.join("local");
        std::fs::create_dir_all(&local).unwrap();
        carry_git(&local, &["init", "-b", "main"]);
        carry_git(&local, &["config", "user.name", "Tester"]);
        carry_git(&local, &["config", "user.email", "tester@example.com"]);
        carry_git(&local, &["config", "core.autocrlf", "false"]);
        std::fs::write(local.join("base.txt"), "base\n").unwrap();
        std::fs::write(local.join("shared.txt"), "base\n").unwrap();
        carry_git(&local, &["add", "."]);
        carry_git(&local, &["commit", "-m", "init"]);
        carry_git(&local, &["checkout", "-b", "feature"]);
        std::fs::write(local.join("f1.txt"), "1\n").unwrap();
        carry_git(&local, &["add", "f1.txt"]);
        carry_git(&local, &["commit", "-m", "feat1"]);
        std::fs::write(local.join("f2.txt"), "2\n").unwrap();
        carry_git(&local, &["add", "f2.txt"]);
        carry_git(&local, &["commit", "-m", "feat2"]);
        std::fs::write(local.join("base.txt"), "dirty\n").unwrap();
        (root, local)
    }

    fn carry_stash_list(local: &std::path::Path) -> Vec<String> {
        carry_git(local, &["stash", "list"])
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|s| s.to_string())
            .collect()
    }

    fn carry_current(local: &std::path::Path) -> String {
        carry_git(local, &["branch", "--show-current"]).trim().to_string()
    }

    #[test]
    fn carry_files_only_restores_dirty_and_leaves_commits() {
        let (root, local) = setup_carry_repo("filesonly");
        let repo = local.to_str().unwrap();
        assert!(switch_branch_with_carry(repo, "main", "bogus").is_err());
        assert_eq!(carry_current(&local), "feature");
        let outcome = switch_branch_with_carry(repo, "main", "files_only").unwrap();
        assert_eq!(outcome.target_branch, "main");
        assert!(outcome.carried_files);
        assert_eq!(outcome.carried_commits, 0);
        assert_eq!(outcome.stash_ref, None);
        assert_eq!(carry_current(&local), "main");
        assert_eq!(std::fs::read_to_string(local.join("base.txt")).unwrap(), "dirty\n");
        assert!(carry_git(&local, &["rev-list", "main..HEAD"]).trim().is_empty());
        assert!(carry_stash_list(&local).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn carry_commits_only_cherry_picks_and_keeps_stash() {
        let (root, local) = setup_carry_repo("commitsonly");
        let repo = local.to_str().unwrap();
        let outcome = switch_branch_with_carry(repo, "main", "commits_only").unwrap();
        assert_eq!(outcome.carried_commits, 2);
        assert!(!outcome.carried_files);
        assert_eq!(outcome.stash_ref.as_deref(), Some("stash@{0}"));
        assert_eq!(carry_current(&local), "main");
        assert!(carry_git(&local, &["status", "--porcelain"]).trim().is_empty());
        let subjects: Vec<String> = carry_git(&local, &["log", "--format=%s", "main"])
            .lines()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(subjects[0], "feat2");
        assert_eq!(subjects[1], "feat1");
        let stashes = carry_stash_list(&local);
        assert_eq!(stashes.len(), 1);
        assert!(stashes[0].contains("Auto-stash sebelum checkout ke main"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn carry_both_restores_files_and_commits() {
        let (root, local) = setup_carry_repo("both");
        let repo = local.to_str().unwrap();
        let outcome = switch_branch_with_carry(repo, "main", "both").unwrap();
        assert_eq!(outcome.carried_commits, 2);
        assert!(outcome.carried_files);
        assert_eq!(std::fs::read_to_string(local.join("base.txt")).unwrap(), "dirty\n");
        assert!(carry_stash_list(&local).is_empty());
        assert_eq!(
            carry_git(&local, &["rev-list", "--count", "main~2..HEAD"]).trim(),
            "2"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn carry_neither_stashes_files_only() {
        let (root, local) = setup_carry_repo("neither");
        let repo = local.to_str().unwrap();
        let outcome = switch_branch_with_carry(repo, "main", "neither").unwrap();
        assert_eq!(outcome.carried_commits, 0);
        assert!(!outcome.carried_files);
        assert_eq!(outcome.stash_ref.as_deref(), Some("stash@{0}"));
        assert_eq!(carry_current(&local), "main");
        assert!(carry_git(&local, &["status", "--porcelain"]).trim().is_empty());
        assert_eq!(carry_stash_list(&local).len(), 1);
        assert_eq!(
            carry_git(&local, &["rev-list", "--count", "main..feature"]).trim(),
            "2"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn preview_overlap_and_direct_conflict() {
        let (root, local) = setup_carry_repo("direct");
        let repo = local.to_str().unwrap();
        carry_git(&local, &["checkout", "main"]);
        std::fs::write(local.join("shared.txt"), "main version\n").unwrap();
        carry_git(&local, &["add", "shared.txt"]);
        carry_git(&local, &["commit", "-m", "main advance"]);
        carry_git(&local, &["checkout", "feature"]);
        std::fs::write(local.join("shared.txt"), "dirty shared\n").unwrap();
        let preview = preview_branch_switch(repo, "main").unwrap();
        assert_eq!(preview.source_branch, "feature");
        assert_eq!(preview.target_branch, "main");
        let summaries: Vec<&str> = preview
            .local_commits
            .iter()
            .map(|c| c.summary.as_str())
            .collect();
        assert_eq!(summaries, vec!["feat1", "feat2"]);
        assert!(preview.dirty_files.iter().any(|f| f == "shared.txt"));
        assert!(preview.changed_files.iter().any(|f| f == "shared.txt"));
        assert_eq!(preview.changed_count, preview.changed_files.len());
        assert!(preview.overlapping_files.iter().any(|f| f == "shared.txt"));
        assert!(switch_branch_with_carry(repo, "main", "direct").is_err());
        assert_eq!(carry_current(&local), "feature");
        assert_eq!(
            std::fs::read_to_string(local.join("shared.txt")).unwrap(),
            "dirty shared\n"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn carry_both_skips_merge_commits() {
        let (root, local) = setup_carry_repo("merge");
        let repo = local.to_str().unwrap();
        carry_git(&local, &["checkout", "-b", "side"]);
        std::fs::write(local.join("side.txt"), "side\n").unwrap();
        carry_git(&local, &["add", "side.txt"]);
        carry_git(&local, &["commit", "-m", "side1"]);
        carry_git(&local, &["checkout", "feature"]);
        carry_git(&local, &["merge", "--no-ff", "--no-edit", "side"]);
        let outcome = switch_branch_with_carry(repo, "main", "both").unwrap();
        assert_eq!(outcome.carried_commits, 3);
        assert!(outcome.carried_files);
        assert_eq!(outcome.warnings.len(), 1);
        assert!(outcome.warnings[0].contains("dilewati"));
        assert!(carry_stash_list(&local).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn carry_to_remote_only_target_resolves_local_name() {
        let (root, local) = setup_carry_repo("remoteonly");
        let repo = local.to_str().unwrap();
        let bare = root.join("bare.git");
        std::fs::create_dir_all(&bare).unwrap();
        carry_git(&bare, &["init", "--bare"]);
        carry_git(&local, &["remote", "add", "origin", bare.to_str().unwrap()]);
        carry_git(&local, &["checkout", "--", "base.txt"]);
        carry_git(&local, &["checkout", "-b", "remote-only"]);
        std::fs::write(local.join("r.txt"), "r\n").unwrap();
        carry_git(&local, &["add", "r.txt"]);
        carry_git(&local, &["commit", "-m", "remote commit"]);
        carry_git(&local, &["push", "origin", "remote-only"]);
        carry_git(&local, &["checkout", "feature"]);
        carry_git(&local, &["branch", "-D", "remote-only"]);
        let outcome = switch_branch_with_carry(repo, "origin/remote-only", "neither").unwrap();
        assert_eq!(outcome.target_branch, "remote-only");
        assert_eq!(carry_current(&local), "remote-only");
        let _ = std::fs::remove_dir_all(&root);
    }
}
