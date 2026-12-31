use std::path::Path;
use std::collections::{HashMap, HashSet};
use serde::Serialize;
use super::cli;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RemoteInfo {
    pub name: String,
    pub url: String,
}

pub fn validate_remote_url(url: &str) -> Result<(), String> {
    let u = url.trim();
    if u.is_empty() {
        return Err("URL remote tidak boleh kosong".into());
    }
    if u.starts_with('-')
        || u.contains('\n')
        || u.contains('\r')
        || u.contains(' ')
        || u.contains(';')
        || u.contains('&')
        || u.contains('|')
        || u.contains('`')
        || u.contains('$')
    {
        return Err("URL remote tidak valid".into());
    }
    if !(u.starts_with("https://")
        || u.starts_with("http://")
        || u.starts_with("git@")
        || u.starts_with("ssh://")
        || u.starts_with("file://")
        || Path::new(u).exists())
    {
        return Err("Protokol URL remote harus https, ssh, git@, atau path valid".into());
    }
    Ok(())
}

pub fn list_remotes(repo: &str) -> Result<Vec<RemoteInfo>, String> {
    let out = cli::run(repo, &["remote", "-v"])?;
    let mut remotes = Vec::new();

    for line in out.lines() {
        if line.ends_with("(fetch)") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                remotes.push(RemoteInfo {
                    name: parts[0].to_string(),
                    url: parts[1].to_string(),
                });
            }
        }
    }

    Ok(remotes)
}

fn validate_arg<'a>(val: &'a str, label: &str) -> Result<&'a str, String> {
    let trimmed = val.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') {
        return Err(format!("{label} tidak valid"));
    }
    if trimmed
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, ';' | '&' | '|' | '`' | '$'))
    {
        return Err(format!("{label} mengandung karakter terlarang"));
    }
    Ok(trimmed)
}

fn validate_remote_name(name: &str) -> Result<&str, String> {
    let trimmed = validate_arg(name, "Nama remote")?;
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains(':') || trimmed.contains("..") {
        return Err("Nama remote tidak valid".into());
    }
    Ok(trimmed)
}

pub fn add_remote(repo: &str, name: &str, url: &str) -> Result<String, String> {
    let rem = validate_remote_name(name)?;
    let u = url.trim();
    validate_remote_url(u)?;
    cli::run(repo, &["remote", "add", rem, u])?;
    Ok(format!("Remote '{rem}' berhasil ditambahkan"))
}

pub fn set_remote_url(repo: &str, name: &str, url: &str) -> Result<String, String> {
    let rem = validate_remote_name(name)?;
    let u = url.trim();
    validate_remote_url(u)?;
    cli::run(repo, &["remote", "set-url", rem, u])?;
    Ok(format!("URL remote '{rem}' berhasil diperbarui"))
}

pub fn remove_remote(repo: &str, name: &str) -> Result<String, String> {
    let rem = validate_remote_name(name)?;
    cli::run(repo, &["remote", "remove", rem])?;
    Ok(format!("Remote '{rem}' berhasil dihapus"))
}

#[derive(Debug, Default)]
struct RemoteConfigSnapshot {
    remote_order: Vec<String>,
    remote_urls: HashMap<String, String>,
    remote_push_urls: HashMap<String, String>,
    branch_remotes: HashMap<String, String>,
    branch_merges: HashMap<String, String>,
}

impl RemoteConfigSnapshot {
    fn parse(raw: &str) -> Self {
        let mut snap = Self::default();
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let (key, val) = match trimmed.split_once(char::is_whitespace) {
                Some((k, v)) => (k, v.trim()),
                None => (trimmed, ""),
            };
            if let Some(rest) = key.strip_prefix("remote.") {
                if let Some(name) = rest.strip_suffix(".url") {
                    if !name.is_empty() && !val.is_empty() {
                        if !snap.remote_urls.contains_key(name) {
                            snap.remote_order.push(name.to_string());
                        }
                        snap.remote_urls.insert(name.to_string(), val.to_string());
                    }
                } else if let Some(name) = rest.strip_suffix(".pushurl") {
                    if !name.is_empty() && !val.is_empty() {
                        snap.remote_push_urls.insert(name.to_string(), val.to_string());
                    }
                }
            } else if let Some(rest) = key.strip_prefix("branch.") {
                if let Some(branch) = rest.strip_suffix(".remote") {
                    if !branch.is_empty() && !val.is_empty() && !val.starts_with('-') {
                        snap.branch_remotes.insert(branch.to_string(), val.to_string());
                    }
                } else if let Some(branch) = rest.strip_suffix(".merge") {
                    if !branch.is_empty() && !val.is_empty() {
                        snap.branch_merges.insert(branch.to_string(), val.to_string());
                    }
                }
            }
        }
        snap
    }

    fn read(repo: &str) -> Self {
        let out = cli::run(repo, &["config", "--get-regexp", "^(branch\\.|remote\\.)"])
            .unwrap_or_default();
        Self::parse(&out)
    }

    fn resolve_remote(&self, requested: Option<&str>, branch: Option<&str>) -> Result<String, String> {
        if let Some(r) = requested.filter(|s| !s.trim().is_empty()) {
            return Ok(validate_remote_name(r)?.to_string());
        }
        if let Some(b) = branch.filter(|s| !s.trim().is_empty()) {
            if let Some(rem) = self.branch_remotes.get(b) {
                return Ok(rem.clone());
            }
        }
        if self.remote_urls.contains_key("origin") {
            return Ok("origin".into());
        }
        if let Some(first) = self.remote_order.first() {
            return Ok(first.clone());
        }
        Ok("origin".into())
    }

    fn url_for(&self, remote: &str, for_push: bool) -> Option<&str> {
        if for_push {
            if let Some(u) = self.remote_push_urls.get(remote) {
                return Some(u.as_str());
            }
        }
        self.remote_urls.get(remote).map(String::as_str)
    }

    fn has_upstream(&self, branch: &str) -> bool {
        self.branch_remotes.contains_key(branch) && self.branch_merges.contains_key(branch)
    }
}

pub fn is_http_remote_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

pub fn is_ssh_remote_url(url: &str) -> bool {
    let u = url.trim();
    if u.starts_with("git@") || u.starts_with("ssh://") {
        return true;
    }
    if let Some((host, _)) = u.split_once(':') {
        if !host.contains('/') && !host.contains('\\') && host.contains('.') && !u.starts_with("http://") && !u.starts_with("https://") {
            return true;
        }
    }
    false
}

pub fn generate_ssh_to_https_insteadof(host: &str) -> Vec<(String, String)> {
    let mut options = Vec::new();
    let norm_host = if host == "ssh.github.com" { "github.com" } else { host };
    options.push((
        format!("url.https://{norm_host}/.insteadOf"),
        format!("git@{norm_host}:"),
    ));
    options.push((
        format!("url.https://{norm_host}/.insteadOf"),
        format!("ssh://git@{norm_host}/"),
    ));
    if norm_host == "github.com" {
        options.push((
            "url.https://github.com/.insteadOf".to_string(),
            "ssh://git@ssh.github.com:443/".to_string(),
        ));
    }
    options
}

fn current_branch_name(repo: &str) -> Option<String> {
    cli::run(repo, &["branch", "--show-current"])
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| cli::run(repo, &["symbolic-ref", "--short", "HEAD"]).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn parse_ahead_behind_output(out: &str) -> AheadBehind {
    let parts: Vec<&str> = out.split_whitespace().collect();
    if parts.len() >= 2 {
        AheadBehind {
            ahead: parts[0].parse::<usize>().unwrap_or(0),
            behind: parts[1].parse::<usize>().unwrap_or(0),
            ..Default::default()
        }
    } else {
        AheadBehind::default()
    }
}

pub fn extract_host_from_url(url: &str) -> Option<String> {
    let u = url.trim();
    if let Some(rest) = u
        .strip_prefix("https://")
        .or_else(|| u.strip_prefix("http://"))
        .or_else(|| u.strip_prefix("ssh://git@"))
        .or_else(|| u.strip_prefix("ssh://"))
    {
        let host_port = rest.split('/').next()?.trim();
        let host = host_port.split('@').next_back()?.split(':').next()?;
        if !host.is_empty() {
            return Some(host.to_ascii_lowercase());
        }
    } else if let Some(rest) = u.strip_prefix("git@") {
        let host = rest.split(':').next()?.trim();
        if !host.is_empty() {
            return Some(host.to_ascii_lowercase());
        }
    }
    None
}

pub fn infer_remote_host(repo: &str, remote: Option<&str>) -> Option<String> {
    let rem = remote.unwrap_or("origin").trim();
    if rem.is_empty() || rem.starts_with('-') {
        return None;
    }
    let url = cli::run(repo, &["remote", "get-url", rem]).ok()?;
    extract_host_from_url(&url)
}

pub fn is_network_remote_url(url: &str) -> bool {
    is_http_remote_url(url) || is_ssh_remote_url(url)
}

fn resolve_creds_and_rewrite<F>(
    snap: &RemoteConfigSnapshot,
    rem: &str,
    for_push: bool,
    resolve_creds: F,
) -> (Option<(String, String)>, Vec<(String, String)>)
where
    F: FnOnce(&str) -> Option<(String, String)>,
{
    let url = snap.url_for(rem, for_push).filter(|u| is_network_remote_url(u));
    let creds = url.and_then(resolve_creds);
    let mut rewrite_options = Vec::new();
    if let (Some(u), Some(_)) = (url, &creds) {
        if is_ssh_remote_url(u) {
            if let Some(host) = extract_host_from_url(u) {
                rewrite_options = generate_ssh_to_https_insteadof(&host);
            }
        }
    }
    (creds, rewrite_options)
}

pub fn fetch_with<F>(
    repo: &str,
    remote: Option<&str>,
    resolve_creds: F,
) -> Result<String, String>
where
    F: FnOnce(&str) -> Option<(String, String)>,
{
    let snap = RemoteConfigSnapshot::read(repo);
    let rem = snap.resolve_remote(remote, None)?;
    let (creds, rewrite_options) = resolve_creds_and_rewrite(&snap, &rem, false, resolve_creds);
    let borrowed_opts: Vec<(&str, &str)> = rewrite_options
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    cli::run_with_credentials_and_options(
        repo,
        &["fetch", "--prune", &rem],
        creds.as_ref().map(|(u, t)| (u.as_str(), t.as_str())),
        &borrowed_opts,
    )
}

pub fn fetch(
    repo: &str,
    remote: Option<&str>,
    creds: Option<(&str, &str)>,
) -> Result<String, String> {
    let snap = RemoteConfigSnapshot::read(repo);
    let rem = snap.resolve_remote(remote, None)?;
    cli::run_with_credentials(repo, &["fetch", "--prune", &rem], creds)
}

pub fn fetch_all_with<F>(repo: &str, resolve_creds: F) -> Result<String, String>
where
    F: Fn(&str) -> Option<(String, String)>,
{
    let snap = RemoteConfigSnapshot::read(repo);
    if snap.remote_order.is_empty() {
        return fetch_with(repo, None, resolve_creds);
    }
    let mut outputs = Vec::with_capacity(snap.remote_order.len());
    for rem in &snap.remote_order {
        let (creds, rewrite_options) = resolve_creds_and_rewrite(&snap, rem, false, &resolve_creds);
        let borrowed_opts: Vec<(&str, &str)> = rewrite_options
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let out = cli::run_with_credentials_and_options(
            repo,
            &["fetch", "--prune", rem],
            creds.as_ref().map(|(u, t)| (u.as_str(), t.as_str())),
            &borrowed_opts,
        )?;
        let trimmed = out.trim();
        if !trimmed.is_empty() {
            outputs.push(format!("{rem}: {trimmed}"));
        }
    }
    Ok(outputs.join("\n"))
}

/// `git pull` has no `-m` switch; emulate a custom merge message by amending
/// only when the pull just created a merge commit on top of `before_head`.
fn amend_pull_merge_message(repo: &str, before_head: Option<&str>, message: &str) -> Result<(), String> {
    let Some(before) = before_head else { return Ok(()) };
    let parents = cli::run(repo, &["rev-list", "--parents", "-n", "1", "HEAD"])?;
    let mut it = parents.split_whitespace();
    let _head = it.next();
    let first_parent = it.next();
    let second_parent = it.next();
    let third_parent = it.next();
    let index_clean = cli::run(repo, &["diff", "--cached", "--quiet"]).is_ok();
    if first_parent == Some(before) && second_parent.is_some() && third_parent.is_none() && index_clean {
        cli::run(repo, &["commit", "--amend", "-m", message])?;
    }
    Ok(())
}

pub fn pull_with<F>(
    repo: &str,
    remote: Option<&str>,
    branch: Option<&str>,
    message: Option<&str>,
    resolve_creds: F,
) -> Result<String, String>
where
    F: FnOnce(&str) -> Option<(String, String)>,
{
    if let Some(m) = message {
        if m.contains('\0') {
            return Err("Pesan merge commit tidak valid".into());
        }
    }
    let msg_trimmed = message.map(str::trim).filter(|s| !s.is_empty());
    let cur_branch = current_branch_name(repo);
    let snap = RemoteConfigSnapshot::read(repo);
    let rem = snap.resolve_remote(remote, branch.or(cur_branch.as_deref()))?;
    let (creds, rewrite_options) = resolve_creds_and_rewrite(&snap, &rem, false, resolve_creds);
    let borrowed_opts: Vec<(&str, &str)> = rewrite_options
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let mut args: Vec<&str> = vec!["pull", "--no-edit", rem.as_str()];
    let valid_branch;
    if let Some(b) = branch.filter(|s| !s.trim().is_empty()) {
        valid_branch = validate_arg(b, "Nama branch")?;
        args.push(valid_branch);
    }
    let before_head = cli::run(repo, &["rev-parse", "HEAD"]).ok().map(|s| s.trim().to_string());
    let out = cli::run_with_credentials_and_options(
        repo,
        &args,
        creds.as_ref().map(|(u, t)| (u.as_str(), t.as_str())),
        &borrowed_opts,
    )?;
    if let Some(m) = msg_trimmed {
        amend_pull_merge_message(repo, before_head.as_deref(), m)?;
    }
    Ok(out)
}

pub fn pull(
    repo: &str,
    remote: Option<&str>,
    branch: Option<&str>,
    message: Option<&str>,
    creds: Option<(&str, &str)>,
) -> Result<String, String> {
    if let Some(m) = message {
        if m.contains('\0') {
            return Err("Pesan merge commit tidak valid".into());
        }
    }
    let msg_trimmed = message.map(str::trim).filter(|s| !s.is_empty());
    let cur_branch = current_branch_name(repo);
    let snap = RemoteConfigSnapshot::read(repo);
    let rem = snap.resolve_remote(remote, branch.or(cur_branch.as_deref()))?;
    let mut args: Vec<&str> = vec!["pull", "--no-edit", rem.as_str()];
    let valid_branch;
    if let Some(b) = branch.filter(|s| !s.trim().is_empty()) {
        valid_branch = validate_arg(b, "Nama branch")?;
        args.push(valid_branch);
    }
    let before_head = cli::run(repo, &["rev-parse", "HEAD"]).ok().map(|s| s.trim().to_string());
    let out = cli::run_with_credentials(repo, &args, creds)?;
    if let Some(m) = msg_trimmed {
        amend_pull_merge_message(repo, before_head.as_deref(), m)?;
    }
    Ok(out)
}

fn push_internal<F>(
    repo: &str,
    remote: Option<&str>,
    branch: Option<&str>,
    force_lease: bool,
    resolve_creds: F,
) -> Result<String, String>
where
    F: FnOnce(&str) -> Option<(String, String)>,
{
    if cli::run(repo, &["rev-parse", "--verify", "HEAD"]).is_err() {
        return Err("Belum ada komit untuk di-push. Buat komit pertama terlebih dahulu.".into());
    }
    let target_branch = match branch.filter(|s| !s.trim().is_empty()) {
        Some(b) => validate_arg(b, "Nama branch")?.to_string(),
        None => current_branch_name(repo).ok_or_else(|| {
            "Tidak dapat push dari posisi detached HEAD. Pilih atau buat branch terlebih dahulu."
                .to_string()
        })?,
    };
    let snap = RemoteConfigSnapshot::read(repo);
    let rem = snap.resolve_remote(remote, Some(&target_branch))?;
    let has_upstream = snap.has_upstream(&target_branch);
    let (creds, rewrite_options) = resolve_creds_and_rewrite(&snap, &rem, true, resolve_creds);
    let borrowed_opts: Vec<(&str, &str)> = rewrite_options
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let creds_ref = creds.as_ref().map(|(u, t)| (u.as_str(), t.as_str()));
    match (force_lease, has_upstream) {
        (false, true) => cli::run_with_credentials_and_options(
            repo,
            &["push", "--follow-tags", &rem, &target_branch],
            creds_ref,
            &borrowed_opts,
        ),
        (false, false) => cli::run_with_credentials_and_options(
            repo,
            &["push", "--follow-tags", "-u", &rem, &target_branch],
            creds_ref,
            &borrowed_opts,
        ),
        (true, true) => cli::run_with_credentials_and_options(
            repo,
            &["push", "--follow-tags", "--force-with-lease", &rem, &target_branch],
            creds_ref,
            &borrowed_opts,
        ),
        (true, false) => cli::run_with_credentials_and_options(
            repo,
            &["push", "--follow-tags", "--force-with-lease", "-u", &rem, &target_branch],
            creds_ref,
            &borrowed_opts,
        ),
    }
}

pub fn push_with<F>(
    repo: &str,
    remote: Option<&str>,
    branch: Option<&str>,
    resolve_creds: F,
) -> Result<String, String>
where
    F: FnOnce(&str) -> Option<(String, String)>,
{
    push_internal(repo, remote, branch, false, resolve_creds)
}

pub fn force_push_with<F>(
    repo: &str,
    remote: Option<&str>,
    branch: Option<&str>,
    resolve_creds: F,
) -> Result<String, String>
where
    F: FnOnce(&str) -> Option<(String, String)>,
{
    push_internal(repo, remote, branch, true, resolve_creds)
}

pub fn push(
    repo: &str,
    remote: Option<&str>,
    branch: Option<&str>,
    creds: Option<(&str, &str)>,
) -> Result<String, String> {
    let owned = creds.map(|(u, t)| (u.to_string(), t.to_string()));
    push_internal(repo, remote, branch, false, move |_| owned)
}

pub fn force_push(
    repo: &str,
    remote: Option<&str>,
    branch: Option<&str>,
    creds: Option<(&str, &str)>,
) -> Result<String, String> {
    let owned = creds.map(|(u, t)| (u.to_string(), t.to_string()));
    push_internal(repo, remote, branch, true, move |_| owned)
}

pub fn push_tags_with<F>(
    repo: &str,
    remote: Option<&str>,
    tag_names: &[String],
    resolve_creds: F,
) -> Result<String, String>
where
    F: FnOnce(&str) -> Option<(String, String)>,
{
    if tag_names.is_empty() {
        return Ok(String::new());
    }
    let mut refspecs = Vec::with_capacity(tag_names.len());
    for tag_name in tag_names {
        let valid_tag = validate_remote_name(tag_name)?;
        refspecs.push(format!("refs/tags/{valid_tag}"));
    }
    let snap = RemoteConfigSnapshot::read(repo);
    let rem = snap.resolve_remote(remote, None)?;
    let (creds, rewrite_options) = resolve_creds_and_rewrite(&snap, &rem, true, resolve_creds);
    let borrowed_opts: Vec<(&str, &str)> = rewrite_options
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let creds_ref = creds.as_ref().map(|(u, t)| (u.as_str(), t.as_str()));
    let mut args: Vec<&str> = Vec::with_capacity(2 + refspecs.len());
    args.push("push");
    args.push(&rem);
    for r in &refspecs {
        args.push(r.as_str());
    }
    cli::run_with_credentials_and_options(repo, &args, creds_ref, &borrowed_opts)
}

pub fn push_tags(
    repo: &str,
    remote: Option<&str>,
    tag_names: &[String],
    creds: Option<(&str, &str)>,
) -> Result<String, String> {
    let owned = creds.map(|(u, t)| (u.to_string(), t.to_string()));
    push_tags_with(repo, remote, tag_names, move |_| owned)
}

pub fn push_tag<F>(
    repo: &str,
    remote: Option<&str>,
    tag_name: &str,
    resolve_creds: F,
) -> Result<String, String>
where
    F: FnOnce(&str) -> Option<(String, String)>,
{
    push_tags_with(repo, remote, &[tag_name.to_string()], resolve_creds)
}

pub fn delete_remote_tag<F>(
    repo: &str,
    remote: Option<&str>,
    tag_name: &str,
    resolve_creds: F,
) -> Result<String, String>
where
    F: FnOnce(&str) -> Option<(String, String)>,
{
    let valid_tag = validate_remote_name(tag_name)?;
    let snap = RemoteConfigSnapshot::read(repo);
    let rem = snap.resolve_remote(remote, None)?;
    let (creds, rewrite_options) = resolve_creds_and_rewrite(&snap, &rem, true, resolve_creds);
    let borrowed_opts: Vec<(&str, &str)> = rewrite_options
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let creds_ref = creds.as_ref().map(|(u, t)| (u.as_str(), t.as_str()));
    cli::run_with_credentials_and_options(
        repo,
        &["push", "--delete", &rem, valid_tag],
        creds_ref,
        &borrowed_opts,
    )
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct UnpushedTagInfo {
    pub name: String,
    pub is_annotated: bool,
    #[serde(default)]
    pub is_reachable: bool,
}

impl UnpushedTagInfo {
    /// Returns true if `git push --follow-tags` on the current branch will push this tag.
    pub fn follows_branch_push(&self) -> bool {
        self.is_annotated && self.is_reachable
    }
}

fn parse_local_tags_for_each_ref(out: &str) -> Vec<UnpushedTagInfo> {
    let mut tags = Vec::new();
    for line in out.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut parts = trimmed.split('\x1f');
        let name = parts.next().map(str::trim).unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let obj_type = parts.next().map(str::trim).unwrap_or("");
        tags.push(UnpushedTagInfo {
            name: name.to_string(),
            is_annotated: obj_type == "tag",
            is_reachable: false,
        });
    }
    tags
}

fn parse_ls_remote_tag_names(out: &str) -> HashSet<String> {
    let mut remote_tags = HashSet::new();
    for line in out.lines() {
        let mut cols = line.split_whitespace();
        let _oid = cols.next();
        let Some(refname) = cols.next() else {
            continue;
        };
        if let Some(rest) = refname.strip_prefix("refs/tags/") {
            let clean = rest.strip_suffix("^{}").unwrap_or(rest).trim();
            if !clean.is_empty() {
                remote_tags.insert(clean.to_string());
            }
        }
    }
    remote_tags
}

/// Compare local `refs/tags/*` against the remote's tags via `git ls-remote --tags`.
/// Returns local tags that do not exist on the remote, sorted by name.
pub fn list_unpushed_tags_with<F>(
    repo: &str,
    remote: Option<&str>,
    resolve_creds: F,
) -> Result<Vec<UnpushedTagInfo>, String>
where
    F: FnOnce(&str) -> Option<(String, String)>,
{
    let local_out = cli::run(
        repo,
        &[
            "for-each-ref",
            "--format=%(refname:short)\x1f%(objecttype)",
            "refs/tags",
        ],
    )?;
    let local_tags = parse_local_tags_for_each_ref(&local_out);
    if local_tags.is_empty() {
        return Ok(Vec::new());
    }

    let snap = RemoteConfigSnapshot::read(repo);
    let rem = snap.resolve_remote(remote, None)?;
    let (creds, rewrite_options) = resolve_creds_and_rewrite(&snap, &rem, false, resolve_creds);
    let borrowed_opts: Vec<(&str, &str)> = rewrite_options
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let creds_ref = creds.as_ref().map(|(u, t)| (u.as_str(), t.as_str()));

    let remote_out = cli::run_with_credentials_and_options(
        repo,
        &["ls-remote", "--tags", &rem],
        creds_ref,
        &borrowed_opts,
    )?;
    let remote_tags = parse_ls_remote_tag_names(&remote_out);

    let reachable_tags: HashSet<String> = cli::run(
        repo,
        &[
            "for-each-ref",
            "--merged",
            "HEAD",
            "--format=%(refname:short)",
            "refs/tags",
        ],
    )
    .ok()
    .map(|out| {
        out.lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    })
    .unwrap_or_default();

    let mut unpushed: Vec<UnpushedTagInfo> = local_tags
        .into_iter()
        .filter(|t| !remote_tags.contains(&t.name))
        .map(|mut t| {
            t.is_reachable = reachable_tags.contains(&t.name);
            t
        })
        .collect();
    unpushed.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(unpushed)
}

pub fn list_unpushed_tags(
    repo: &str,
    remote: Option<&str>,
    creds: Option<(&str, &str)>,
) -> Result<Vec<UnpushedTagInfo>, String> {
    let owned = creds.map(|(u, t)| (u.to_string(), t.to_string()));
    list_unpushed_tags_with(repo, remote, move |_| owned)
}

pub fn sanitize_remote_branch_name<'a>(branch: &'a str, remote: &str) -> Result<&'a str, String> {
    let trimmed = branch.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') || trimmed.contains("..") || trimmed.contains('\\') || trimmed.contains(':') || trimmed.contains(' ') {
        return Err("Nama branch tidak valid".into());
    }
    let prefix = format!("{remote}/");
    let clean = if let Some(stripped) = trimmed.strip_prefix(&prefix) {
        stripped
    } else {
        trimmed
    };
    if clean.is_empty() || clean.starts_with('-') || clean.starts_with('/') || clean.ends_with('/') {
        return Err("Nama branch tidak valid".into());
    }
    Ok(clean)
}

pub fn delete_remote_branch<F>(
    repo: &str,
    remote: Option<&str>,
    branch_name: &str,
    resolve_creds: F,
) -> Result<String, String>
where
    F: FnOnce(&str) -> Option<(String, String)>,
{
    let snap = RemoteConfigSnapshot::read(repo);
    let rem = snap.resolve_remote(remote, None)?;
    let clean_branch = sanitize_remote_branch_name(branch_name, &rem)?;
    let (creds, rewrite_options) = resolve_creds_and_rewrite(&snap, &rem, true, resolve_creds);
    let borrowed_opts: Vec<(&str, &str)> = rewrite_options
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let creds_ref = creds.as_ref().map(|(u, t)| (u.as_str(), t.as_str()));
    let push_res = cli::run_with_credentials_and_options(
        repo,
        &["push", "--delete", &rem, clean_branch],
        creds_ref,
        &borrowed_opts,
    );

    // Regardless of whether push succeeded or the remote ref was already gone,
    // explicitly remove the local remote-tracking ref and prune so Git never reports it again locally:
    let remote_ref = format!("{rem}/{clean_branch}");
    let _ = cli::run(repo, &["branch", "-r", "-d", &remote_ref]);
    let _ = cli::run(repo, &["remote", "prune", &rem]);

    match push_res {
        Ok(out) => Ok(out),
        Err(err) => {
            let lower = err.to_lowercase();
            if lower.contains("remote ref does not exist")
                || lower.contains("ref does not exist")
                || lower.contains("does not exist")
            {
                // Branch was already deleted on remote; local stale ref has been cleaned up above.
                Ok(format!(
                    "Branch remote '{clean_branch}' sudah tidak ada di remote. Referensi lokal telah dibersihkan."
                ))
            } else {
                Err(err)
            }
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
pub struct AheadBehind {
    pub ahead: usize,
    pub behind: usize,
    pub has_remote: bool,
    pub has_upstream: bool,
    pub upstream: Option<String>,
    pub remote_branch_exists: bool,
    pub is_unborn: bool,
    pub unpushed_commits: usize,
}

fn parse_upstream_track(track: &str) -> (usize, usize, bool) {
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

pub fn get_ahead_behind(repo: &str, branch: &str) -> Result<AheadBehind, String> {
    let b = branch.trim();
    if b.is_empty() || b.starts_with('-') {
        let has_remote = !list_remotes(repo).unwrap_or_default().is_empty();
        let is_unborn = cli::run(repo, &["rev-parse", "--verify", "HEAD"]).is_err();
        return Ok(AheadBehind {
            has_remote,
            is_unborn,
            ..Default::default()
        });
    }

    let head_ref = format!("refs/heads/{b}");
    let remote_glob = format!("refs/remotes/*/{b}");

    let (has_remote, refs_out) = std::thread::scope(|s| {
        let rem_h = s.spawn(|| !list_remotes(repo).unwrap_or_default().is_empty());
        let refs_h = s.spawn(|| {
            cli::run(
                repo,
                &[
                    "for-each-ref",
                    "--format=%(refname)\x1f%(refname:short)\x1f%(objectname)\x1f%(upstream:short)\x1f%(upstream:track,nobracket)",
                    &head_ref,
                    &remote_glob,
                ],
            )
            .unwrap_or_default()
        });
        (rem_h.join().unwrap_or(false), refs_h.join().unwrap_or_default())
    });

    let mut local_oid: Option<String> = None;
    let mut upstream_name: Option<String> = None;
    let mut track_info = String::new();
    let mut matched_remote: Option<(String, String)> = None;

    for line in refs_out.lines() {
        let cols: Vec<&str> = line.split('\x1f').collect();
        if cols.len() < 3 {
            continue;
        }
        let full_ref = cols[0].trim();
        let short_ref = cols[1].trim();
        let oid = cols[2].trim();
        if full_ref == head_ref {
            local_oid = Some(oid.to_string());
            upstream_name = cols
                .get(3)
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            track_info = cols.get(4).map(|s| s.trim()).unwrap_or("").to_string();
        } else if full_ref.starts_with("refs/remotes/") && matched_remote.is_none() {
            matched_remote = Some((short_ref.to_string(), oid.to_string()));
        }
    }

    let Some(loc_oid) = local_oid else {
        let is_unborn = cli::run(repo, &["rev-parse", "--verify", "HEAD"]).is_err();
        return Ok(AheadBehind {
            has_remote,
            is_unborn,
            ..Default::default()
        });
    };

    if let Some(up) = upstream_name {
        let (ahead, behind, gone) = parse_upstream_track(&track_info);
        if !gone {
            return Ok(AheadBehind {
                ahead,
                behind,
                has_remote,
                has_upstream: true,
                upstream: Some(up),
                remote_branch_exists: true,
                is_unborn: false,
                unpushed_commits: ahead,
            });
        }
    }

    if let Some((rem_ref, rem_oid)) = matched_remote {
        let counts = if !loc_oid.is_empty() && loc_oid == rem_oid {
            AheadBehind::default()
        } else {
            let spec = format!("{b}...{rem_ref}");
            cli::run(repo, &["rev-list", "--left-right", "--count", &spec])
                .map(|out| parse_ahead_behind_output(&out))
                .unwrap_or_default()
        };
        return Ok(AheadBehind {
            ahead: counts.ahead,
            behind: counts.behind,
            has_remote,
            has_upstream: false,
            upstream: None,
            remote_branch_exists: true,
            is_unborn: false,
            unpushed_commits: counts.ahead,
        });
    }

    let unpushed_commits = if has_remote {
        cli::run(repo, &["rev-list", "--count", b, "--not", "--remotes"])
    } else {
        cli::run(repo, &["rev-list", "--count", b])
    }
    .ok()
    .and_then(|out| out.trim().parse::<usize>().ok())
    .unwrap_or(0);

    Ok(AheadBehind {
        ahead: 0,
        behind: 0,
        has_remote,
        has_upstream: false,
        upstream: None,
        remote_branch_exists: false,
        is_unborn: false,
        unpushed_commits,
    })
}

pub fn clone_repository(
    url: &str,
    target_dir: &str,
    creds: Option<(&str, &str)>,
) -> Result<String, String> {
    validate_remote_url(url)?;
    let target = target_dir.trim();
    if target.is_empty() {
        return Err("Target direktori tidak boleh kosong".into());
    }

    let mut cmd = crate::system::command_no_window("git");
    if let Some(host) = extract_host_from_url(url) {
        if is_ssh_remote_url(url) && creds.is_some() {
            let rewrite_options = generate_ssh_to_https_insteadof(&host);
            for (k, v) in rewrite_options {
                cmd.args(["-c", &format!("{k}={v}")]);
            }
        }
    }
    cmd.args(["clone", "--", url, target]);
    let _guard = cli::apply_git_askpass(&mut cmd, creds)?;
    let output = cmd
        .output()
        .map_err(|e| format!("Gagal menjalankan git clone: {e}"))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if err.is_empty() {
            "Git clone gagal".into()
        } else {
            err
        });
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

pub fn sync_fork(
    repo: &str,
    upstream_remote: Option<&str>,
    branch: Option<&str>,
    creds: Option<(&str, &str)>,
) -> Result<String, String> {
    let remote = upstream_remote.unwrap_or("upstream").trim();
    if remote.is_empty() || remote.starts_with('-') {
        return Err("Parameter remote tidak valid".into());
    }

    let remotes = list_remotes(repo).unwrap_or_default();
    if !remotes.iter().any(|r| r.name == remote) {
        return Err(format!(
            "Remote '{remote}' belum dikonfigurasi pada repository ini. Pastikan remote '{remote}' sudah ditambahkan."
        ));
    }

    let current_br = cli::run(repo, &["branch", "--show-current"]).ok();
    let target_branch = branch
        .filter(|b| !b.trim().is_empty())
        .or_else(|| current_br.as_deref().filter(|b| !b.trim().is_empty()))
        .unwrap_or("main")
        .trim();

    if target_branch.starts_with('-') {
        return Err("Parameter branch tidak valid".into());
    }

    cli::run_with_credentials(repo, &["fetch", remote, target_branch], creds)?;
    let upstream_ref = format!("{remote}/{target_branch}");
    cli::run(repo, &["merge", "--ff-only", &upstream_ref]).or_else(|_| {
        cli::run(
            repo,
            &["merge", &upstream_ref, "-m", &format!("Merge upstream {upstream_ref}")],
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_remote_urls() {
        assert!(validate_remote_url("https://github.com/foo/bar.git").is_ok());
        assert!(validate_remote_url("git@github.com:foo/bar.git").is_ok());
        assert!(validate_remote_url("ssh://git@github.com/foo/bar.git").is_ok());
    }

    #[test]
    fn test_invalid_remote_urls() {
        assert!(validate_remote_url("  ").is_err());
        assert!(validate_remote_url("-badurl").is_err());
        assert!(validate_remote_url("ftp://foo/bar").is_err());
    }

    #[test]
    fn test_extract_host_from_url() {
        assert_eq!(
            extract_host_from_url("https://git.kantor.id/org/repo.git"),
            Some("git.kantor.id".into())
        );
        assert_eq!(
            extract_host_from_url("git@github.com:octocat/hello.git"),
            Some("github.com".into())
        );
    }

    #[test]
    fn test_is_http_remote_url_and_snapshot_parsing() {
        assert!(is_http_remote_url("https://github.com/org/repo.git"));
        assert!(is_http_remote_url("HTTP://gitlab.internal/team/app.git"));
        assert!(!is_http_remote_url("git@bitbucket.org:team/repo.git"));
        assert!(!is_http_remote_url("ssh://git@gitlab.com/team/repo.git"));
        assert!(!is_http_remote_url("C:/repos/bare.git"));

        let sample = "\
remote.upstream.url https://gitlab.com/acme/core.git
remote.origin.url git@bitbucket.org:acme/fork.git
remote.origin.pushurl https://bitbucket.org/acme/fork.git
branch.main.remote upstream
branch.main.merge refs/heads/main
branch.feat.v1.remote origin
";
        let snap = RemoteConfigSnapshot::parse(sample);
        assert_eq!(snap.resolve_remote(None, Some("main")).unwrap(), "upstream");
        assert_eq!(snap.resolve_remote(None, Some("feat.v1")).unwrap(), "origin");
        assert_eq!(snap.url_for("upstream", false), Some("https://gitlab.com/acme/core.git"));
        assert_eq!(snap.url_for("origin", false), Some("git@bitbucket.org:acme/fork.git"));
        assert_eq!(snap.url_for("origin", true), Some("https://bitbucket.org/acme/fork.git"));
        assert!(snap.has_upstream("main"));
        assert!(!snap.has_upstream("feat.v1"));
    }

    #[test]
    fn ahead_behind_tracks_unborn_no_remote_unpushed_and_synced_branches() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("forge-remote-push-status-{nanos}"));
        let bare = root.join("bare.git");
        let local = root.join("local");
        std::fs::create_dir_all(&bare).unwrap();
        std::fs::create_dir_all(&local).unwrap();

        let run_git = |cwd: &std::path::Path, args: &[&str]| {
            let out = crate::system::command_no_window("git").args(args).current_dir(cwd).output().unwrap();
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

        let local_str = local.to_str().unwrap();
        let unborn = get_ahead_behind(local_str, "main").unwrap();
        assert!(unborn.is_unborn);
        assert!(!unborn.has_remote);
        assert!(!unborn.has_upstream);
        assert!(push(local_str, None, None, None).is_err());

        std::fs::write(local.join("a.txt"), "one\n").unwrap();
        run_git(&local, &["add", "a.txt"]);
        run_git(&local, &["commit", "-m", "initial"]);
        let no_remote = get_ahead_behind(local_str, "main").unwrap();
        assert!(!no_remote.is_unborn);
        assert!(!no_remote.has_remote);
        assert!(!no_remote.has_upstream);
        assert_eq!(no_remote.unpushed_commits, 1);

        add_remote(local_str, "origin", bare.to_str().unwrap()).unwrap();
        let before_push = get_ahead_behind(local_str, "main").unwrap();
        assert!(before_push.has_remote);
        assert!(!before_push.has_upstream);
        assert!(!before_push.remote_branch_exists);
        assert_eq!(before_push.unpushed_commits, 1);

        push(local_str, None, None, None).unwrap();
        let after_push = get_ahead_behind(local_str, "main").unwrap();
        assert!(after_push.has_remote);
        assert!(after_push.has_upstream);
        assert_eq!(after_push.upstream.as_deref(), Some("origin/main"));
        assert!(after_push.remote_branch_exists);
        assert_eq!(after_push.ahead, 0);
        assert_eq!(after_push.unpushed_commits, 0);

        run_git(&local, &["checkout", "-b", "feat/local-only"]);
        let feat_status = get_ahead_behind(local_str, "feat/local-only").unwrap();
        assert!(feat_status.has_remote);
        assert!(!feat_status.has_upstream);
        assert!(!feat_status.remote_branch_exists);

        set_remote_url(local_str, "origin", bare.to_str().unwrap()).unwrap();
        assert!(remove_remote(local_str, "origin").is_ok());
        assert!(list_remotes(local_str).unwrap().is_empty());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn push_with_skips_credentials_on_non_http_and_uses_branch_remote() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("forge-push-with-{nanos}"));
        let upstream_bare = root.join("upstream.git");
        let local = root.join("local");
        std::fs::create_dir_all(&upstream_bare).unwrap();
        std::fs::create_dir_all(&local).unwrap();

        let run_git = |cwd: &std::path::Path, args: &[&str]| {
            let out = crate::system::command_no_window("git")
                .args(args)
                .current_dir(cwd)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "git {:?} failed: {}",
                args,
                String::from_utf8_lossy(&out.stderr)
            );
        };

        run_git(&upstream_bare, &["init", "--bare"]);
        run_git(&local, &["init", "-b", "main"]);
        run_git(&local, &["config", "user.name", "Tester"]);
        run_git(&local, &["config", "user.email", "tester@example.com"]);
        std::fs::write(local.join("file.txt"), "hello\n").unwrap();
        run_git(&local, &["add", "file.txt"]);
        run_git(&local, &["commit", "-m", "init"]);

        let local_str = local.to_str().unwrap();
        add_remote(local_str, "upstream", upstream_bare.to_str().unwrap()).unwrap();
        run_git(&local, &["config", "branch.main.remote", "upstream"]);

        let mut creds_invoked = false;
        push_with(local_str, None, None, |_| {
            creds_invoked = true;
            None
        })
        .unwrap();
        assert!(!creds_invoked);

        let ab = get_ahead_behind(local_str, "main").unwrap();
        assert!(ab.has_remote);
        assert!(ab.has_upstream);
        assert_eq!(ab.upstream.as_deref(), Some("upstream/main"));
        assert_eq!(ab.unpushed_commits, 0);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn list_unpushed_tags_detects_annotated_and_lightweight_tags() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("forge-unpushed-tags-{nanos}"));
        let bare = root.join("origin.git");
        let local = root.join("local");
        std::fs::create_dir_all(&bare).unwrap();
        std::fs::create_dir_all(&local).unwrap();

        let run_git = |cwd: &std::path::Path, args: &[&str]| {
            let out = crate::system::command_no_window("git")
                .args(args)
                .current_dir(cwd)
                .output()
                .unwrap();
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
        std::fs::write(local.join("file.txt"), "hello\n").unwrap();
        run_git(&local, &["add", "file.txt"]);
        run_git(&local, &["commit", "-m", "init"]);

        let local_str = local.to_str().unwrap();
        add_remote(local_str, "origin", bare.to_str().unwrap()).unwrap();
        push(local_str, Some("origin"), Some("main"), None).unwrap();

        // No tags yet -> empty without needing remote tags
        assert!(list_unpushed_tags(local_str, Some("origin"), None).unwrap().is_empty());

        // Annotated tag created -> detected and pushed by --follow-tags
        run_git(&local, &["tag", "-a", "v1.0.0", "-m", "v1.0.0"]);
        let before_push = list_unpushed_tags(local_str, Some("origin"), None).unwrap();
        assert_eq!(
            before_push,
            vec![UnpushedTagInfo {
                name: "v1.0.0".into(),
                is_annotated: true,
                is_reachable: true,
            }]
        );

        push(local_str, Some("origin"), Some("main"), None).unwrap();
        assert!(list_unpushed_tags(local_str, Some("origin"), None).unwrap().is_empty());

        // Lightweight tag -> detected, NOT pushed by --follow-tags
        run_git(&local, &["tag", "v1.0.1-lw"]);
        let lw_before = list_unpushed_tags(local_str, Some("origin"), None).unwrap();
        assert_eq!(
            lw_before,
            vec![UnpushedTagInfo {
                name: "v1.0.1-lw".into(),
                is_annotated: false,
                is_reachable: true,
            }]
        );

        push(local_str, Some("origin"), Some("main"), None).unwrap();
        let lw_after = list_unpushed_tags(local_str, Some("origin"), None).unwrap();
        assert_eq!(
            lw_after,
            vec![UnpushedTagInfo {
                name: "v1.0.1-lw".into(),
                is_annotated: false,
                is_reachable: true,
            }]
        );

        // Push lightweight tag explicitly
        push_tags(local_str, Some("origin"), &["v1.0.1-lw".into()], None).unwrap();
        assert!(list_unpushed_tags(local_str, Some("origin"), None).unwrap().is_empty());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn test_sync_fork_missing_remote_fails_gracefully() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("forge-sync-fork-missing-{nanos}"));
        let local = root.join("local");
        std::fs::create_dir_all(&local).unwrap();

        let run_git = |cwd: &std::path::Path, args: &[&str]| {
            let out = crate::system::command_no_window("git")
                .args(args)
                .current_dir(cwd)
                .output()
                .unwrap();
            assert!(out.status.success());
        };

        run_git(&local, &["init", "-b", "main"]);
        let local_str = local.to_str().unwrap();

        let res = sync_fork(local_str, Some("upstream"), None, None);
        assert!(res.is_err());
        let err = res.unwrap_err();
        assert!(err.contains("belum dikonfigurasi") || err.contains("tidak ditemukan"));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn test_sanitize_remote_branch_name_and_delete_remote_branch() {
        assert_eq!(sanitize_remote_branch_name("main", "origin").unwrap(), "main");
        assert_eq!(sanitize_remote_branch_name("origin/main", "origin").unwrap(), "main");
        assert_eq!(sanitize_remote_branch_name("feat/login", "origin").unwrap(), "feat/login");
        assert_eq!(sanitize_remote_branch_name("origin/feat/login", "origin").unwrap(), "feat/login");
        assert!(sanitize_remote_branch_name(" ", "origin").is_err());
        assert!(sanitize_remote_branch_name("-D", "origin").is_err());
        assert!(sanitize_remote_branch_name("--delete", "origin").is_err());
        assert!(sanitize_remote_branch_name("origin/", "origin").is_err());
        assert!(sanitize_remote_branch_name("feat..bad", "origin").is_err());
        assert!(sanitize_remote_branch_name("feat\\bad", "origin").is_err());

        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("forge-delete-remote-branch-{nanos}"));
        let bare = root.join("bare.git");
        let local = root.join("local");
        std::fs::create_dir_all(&bare).unwrap();
        std::fs::create_dir_all(&local).unwrap();

        let run_git = |cwd: &std::path::Path, args: &[&str]| {
            let out = crate::system::command_no_window("git")
                .args(args)
                .current_dir(cwd)
                .output()
                .unwrap();
            assert!(out.status.success(), "git failed: {}", String::from_utf8_lossy(&out.stderr));
        };

        run_git(&bare, &["init", "--bare"]);
        run_git(&local, &["init", "-b", "main"]);
        run_git(&local, &["config", "user.name", "Tester"]);
        run_git(&local, &["config", "user.email", "tester@example.com"]);
        run_git(&local, &["remote", "add", "origin", bare.to_str().unwrap()]);
        std::fs::write(local.join("file.txt"), "hello\n").unwrap();
        run_git(&local, &["add", "file.txt"]);
        run_git(&local, &["commit", "-m", "init"]);
        run_git(&local, &["push", "-u", "origin", "main"]);

        run_git(&local, &["checkout", "-b", "feat/test-delete"]);
        std::fs::write(local.join("file2.txt"), "feat\n").unwrap();
        run_git(&local, &["add", "file2.txt"]);
        run_git(&local, &["commit", "-m", "feat"]);
        run_git(&local, &["push", "-u", "origin", "feat/test-delete"]);

        let local_str = local.to_str().unwrap();
        let res = delete_remote_branch(local_str, Some("origin"), "origin/feat/test-delete", |_| None);
        assert!(res.is_ok(), "delete_remote_branch failed: {:?}", res);

        // Deleting the same remote branch again should still return Ok and clean up gracefully
        let res2 = delete_remote_branch(local_str, Some("origin"), "origin/feat/test-delete", |_| None);
        assert!(res2.is_ok(), "delete_remote_branch second run (already deleted) should succeed: {:?}", res2);

        let out = crate::system::command_no_window("git")
            .args(&["ls-remote", "--heads", "origin", "feat/test-delete"])
            .current_dir(&local)
            .output()
            .unwrap();
        assert!(out.stdout.is_empty(), "remote branch should have been deleted");

        let _ = std::fs::remove_dir_all(&root);
    }

    fn make_diverged_clone(label: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("forge-pull-{label}-{nanos}"));
        let bare = root.join("bare.git");
        let clone_a = root.join("clone-a");
        let clone_b = root.join("clone-b");
        std::fs::create_dir_all(&bare).unwrap();
        std::fs::create_dir_all(&clone_a).unwrap();
        let run_git = |cwd: &std::path::Path, args: &[&str]| {
            let out = crate::system::command_no_window("git").args(args).current_dir(cwd).output().unwrap();
            assert!(out.status.success(), "git {:?} in {:?} failed: {}", args, cwd, String::from_utf8_lossy(&out.stderr));
        };
        run_git(&bare, &["init", "--bare", "-b", "main"]);
        run_git(&clone_a, &["init", "-b", "main"]);
        run_git(&clone_a, &["config", "user.name", "Tester"]);
        run_git(&clone_a, &["config", "user.email", "tester@example.com"]);
        run_git(&clone_a, &["config", "pull.rebase", "false"]);
        std::fs::write(clone_a.join("base.txt"), "base\n").unwrap();
        run_git(&clone_a, &["add", "base.txt"]);
        run_git(&clone_a, &["commit", "-m", "initial"]);
        run_git(&clone_a, &["remote", "add", "origin", bare.to_str().unwrap()]);
        run_git(&clone_a, &["push", "-u", "origin", "main"]);
        run_git(&root, &["clone", bare.to_str().unwrap(), clone_b.to_str().unwrap()]);
        run_git(&clone_b, &["config", "user.name", "Tester"]);
        run_git(&clone_b, &["config", "user.email", "tester@example.com"]);
        std::fs::write(clone_b.join("remote.txt"), "remote\n").unwrap();
        run_git(&clone_b, &["add", "remote.txt"]);
        run_git(&clone_b, &["commit", "-m", "remote commit"]);
        run_git(&clone_b, &["push"]);
        std::fs::write(clone_a.join("local.txt"), "local\n").unwrap();
        run_git(&clone_a, &["add", "local.txt"]);
        run_git(&clone_a, &["commit", "-m", "local commit"]);
        (root, clone_a)
    }

    #[test]
    fn test_pull_with_message_uses_custom_merge_message() {
        let (root, clone_a) = make_diverged_clone("custom");
        let repo = clone_a.to_str().unwrap();
        let res = pull(repo, None, None, Some("pesan merge kustom"), None);
        assert!(res.is_ok(), "pull with custom message failed: {res:?}");
        let subject = cli::run(repo, &["log", "-1", "--format=%s"]).unwrap();
        assert_eq!(subject.trim(), "pesan merge kustom");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn test_pull_with_empty_message_uses_default_merge_message() {
        let (root, clone_a) = make_diverged_clone("empty");
        let repo = clone_a.to_str().unwrap();
        let res = pull(repo, None, None, Some(""), None);
        assert!(res.is_ok(), "pull with empty message failed: {res:?}");
        let subject = cli::run(repo, &["log", "-1", "--format=%s"]).unwrap();
        assert!(subject.trim().starts_with("Merge branch"), "unexpected subject: {subject}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
