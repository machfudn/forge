use std::path::{Path, PathBuf};
use clap::{Parser, Subcommand};
use forge_core::ai::AiManager;
use forge_core::diagnostics;
use forge_core::git::{self, AccountManager};
use forge_i18n::{I18n, Locale};

#[derive(Parser, Debug)]
#[command(name = "forge", version, about = "Forge CLI & Interactive TUI (cross-platform)")]
pub struct Cli {
    /// Path to Git repository (defaults to current directory)
    #[arg(short = 'C', long = "repo", global = true, default_value = ".")]
    pub repo: String,

    /// UI language override (en or id)
    #[arg(long = "lang", global = true)]
    pub lang: Option<String>,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Launch Interactive TUI (default when no subcommand is given)
    Tui,
    /// Show repository status
    Status,
    /// Stage a file (or all files with --all)
    Stage {
        #[arg(short, long)]
        all: bool,
        path: Option<String>,
    },
    /// Unstage a file (or all files with --all)
    Unstage {
        #[arg(short, long)]
        all: bool,
        path: Option<String>,
    },
    /// Commit staged changes
    Commit {
        #[arg(short, long)]
        message: String,
    },
    /// Undo last commit (soft reset)
    Undo,
    /// Show diff for a file
    Diff {
        path: String,
        #[arg(long)]
        staged: bool,
    },
    /// Show commit history
    Log {
        #[arg(short, long, default_value_t = 20)]
        limit: usize,
    },
    /// Branch operations (list, switch, create, delete)
    Branch {
        #[command(subcommand)]
        action: Option<BranchAction>,
    },
    /// Fetch from remote (default: upstream of current branch)
    Fetch {
        remote: Option<String>,
    },
    /// Pull from remote (default: upstream of current branch)
    Pull {
        remote: Option<String>,
    },
    /// Push to remote (default: upstream of current branch)
    Push {
        remote: Option<String>,
    },
    /// Clone a repository
    Clone {
        url: String,
        dest: String,
        /// Account id to use for credentials (default: repo-bound/default for host)
        #[arg(long)]
        account: Option<String>,
    },
    /// Stash operations (list, push, pop)
    Stash {
        #[command(subcommand)]
        action: Option<StashAction>,
    },
    /// Account management (list, login-github)
    Account {
        #[command(subcommand)]
        action: Option<AccountAction>,
    },
    /// AI assistant commands (commit-msg)
    Ai {
        #[command(subcommand)]
        action: AiAction,
    },
    /// Run system & git diagnostics
    Diag,
    /// Manage git worktrees (list)
    Worktree {
        #[command(subcommand)]
        action: Option<WorktreeAction>,
    },
    /// Manage git submodules (list)
    Submodule {
        #[command(subcommand)]
        action: Option<SubmoduleAction>,
    },
    /// Inspect Git LFS status
    Lfs,
    /// Inspect GPG/SSH commit signing configuration
    Signing,
}

#[derive(Subcommand, Debug)]
pub enum WorktreeAction {
    List,
}

#[derive(Subcommand, Debug)]
pub enum SubmoduleAction {
    List,
}

#[derive(Subcommand, Debug)]
pub enum BranchAction {
    List,
    Switch { name: String },
    Create { name: String },
    Delete { name: String, #[arg(short, long)] force: bool },
}

#[derive(Subcommand, Debug)]
pub enum StashAction {
    List,
    Push { #[arg(short, long)] message: Option<String> },
    Pop,
}

#[derive(Subcommand, Debug)]
pub enum AccountAction {
    List,
    LoginGithub {
        #[arg(long)]
        host: Option<String>,
        #[arg(long)]
        client_id: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum AiAction {
    CommitMsg,
}

/// Desktop data dir: Tauri identifier `com.forge-desktop` under OS data dir.
pub fn app_data_dir_in(base: &Path) -> PathBuf {
    base.join("com.forge-desktop")
}

pub fn app_data_dir() -> PathBuf {
    directories::BaseDirs::new()
        .map(|b| app_data_dir_in(b.data_dir()))
        .unwrap_or_else(|| std::env::temp_dir().join("forge-desktop"))
}

/// Legacy CLI dir (`ProjectDirs com.machfudin.forge-desktop`); migration only.
pub fn legacy_app_data_dir() -> PathBuf {
    directories::ProjectDirs::from("com", "machfudin", "forge-desktop")
        .map(|d| d.data_dir().to_path_buf())
        .unwrap_or_else(|| std::env::temp_dir().join("forge-desktop"))
}

/// One-time copy legacy -> desktop dir. Never overwrites, never deletes legacy.
pub fn migrate_legacy_data_dir(new_dir: &Path, legacy_dir: &Path) {
    if new_dir == legacy_dir || !legacy_dir.is_dir() {
        return;
    }
    fn copy_missing(src: &Path, dst: &Path) {
        let Ok(entries) = std::fs::read_dir(src) else { return };
        for entry in entries.flatten() {
            let from = entry.path();
            let to = dst.join(entry.file_name());
            if from.is_dir() {
                copy_missing(&from, &to);
            } else if !to.exists() {
                if let Some(parent) = to.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::copy(&from, &to);
            }
        }
    }
    copy_missing(legacy_dir, new_dir);
}

pub fn creds_for_url(accounts: &AccountManager, repo: &str, url: &str) -> Option<(String, String)> {
    let host = git::extract_host_from_url(url)?;
    let (profile, token) = accounts.resolve_account_for_repo(Some(repo), &host)?;
    Some((profile.login, token))
}

pub fn cred_resolver<'a>(
    accounts: &'a AccountManager,
    repo: &'a str,
) -> impl Fn(&str) -> Option<(String, String)> + 'a {
    move |url| creds_for_url(accounts, repo, url)
}

pub fn resolve_github_client_id(flag: Option<&str>, host: &str, data_dir: &Path) -> Result<String, String> {
    if let Some(id) = flag.map(str::trim).filter(|s| !s.is_empty()) {
        return Ok(id.to_string());
    }
    if let Ok(id) = std::env::var("FORGE_GITHUB_CLIENT_ID") {
        if !id.trim().is_empty() {
            return Ok(id.trim().to_string());
        }
    }
    if let Ok(text) = std::fs::read_to_string(data_dir.join("forge-settings.json")) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
            for key in [format!("forge_oauth_client_id:{host}"), format!("oauth_client_id:{host}")] {
                if let Some(id) = v.get(&key).and_then(|x| x.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
                    return Ok(id.to_string());
                }
            }
        }
    }
    Err(format!(
        "GitHub OAuth client ID tidak dikonfigurasi untuk {host}. Berikan --client-id, env FORGE_GITHUB_CLIENT_ID, atau atur di Settings."
    ))
}

pub fn parse_locale_code(raw: &str) -> Option<Locale> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "en" | "english" => Some(Locale::En),
        "id" | "indonesian" | "bahasa" => Some(Locale::Id),
        _ => None,
    }
}

pub fn resolve_locale(cli_lang: Option<&str>, data_dir: &Path) -> Locale {
    if let Some(raw) = cli_lang {
        if let Some(loc) = parse_locale_code(raw) {
            return loc;
        }
    }
    if let Ok(env_val) = std::env::var("FORGE_LANG") {
        if let Some(loc) = parse_locale_code(&env_val) {
            return loc;
        }
    }
    let prefs_path = data_dir.join("prefs.json");
    if let Ok(raw) = std::fs::read_to_string(prefs_path) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(loc_str) = val.get("locale").and_then(|v| v.as_str()) {
                if let Some(loc) = parse_locale_code(loc_str) {
                    return loc;
                }
            }
        }
    }
    Locale::En
}

pub fn run_command(
    cmd: Commands,
    repo: &str,
    data_dir: &PathBuf,
    i18n: &I18n,
    locale: Locale,
) -> Result<(), String> {
    let accounts = AccountManager::new(data_dir.clone());
    let ai = AiManager::new(data_dir.clone());

    match cmd {
        Commands::Tui => unreachable!("Handled in main"),
        Commands::Status => {
            let st = git::inspect(repo)?;
            println!("{}", i18n.t_with(locale, "cli.branchLabel", &[("branch", &st.branch)]));
            if st.files.is_empty() {
                println!("{}", i18n.t(locale, "cli.workingTreeClean"));
            } else {
                for f in &st.files {
                    let mark = if f.staged { "S" } else { " " };
                    println!("  [{}] {:2} {}", mark, f.status_code, f.path);
                }
            }
        }
        Commands::Stage { all, path } => {
            if all {
                git::stage_all(repo)?;
                println!("{}", i18n.t(locale, "cli.stagedAll"));
            } else if let Some(p) = path {
                git::stage_file(repo, &p)?;
                println!("{}", i18n.t_with(locale, "cli.stagedPath", &[("path", &p)]));
            } else {
                return Err("Provide a file path or --all".into());
            }
        }
        Commands::Unstage { all, path } => {
            if all {
                git::unstage_all(repo)?;
                println!("{}", i18n.t(locale, "cli.unstagedAll"));
            } else if let Some(p) = path {
                git::unstage_file(repo, &p)?;
                println!("{}", i18n.t_with(locale, "cli.unstagedPath", &[("path", &p)]));
            } else {
                return Err("Provide a file path or --all".into());
            }
        }
        Commands::Commit { message } => {
            let out = git::commit(repo, &message, None, false)?;
            println!("{out}");
        }
        Commands::Undo => {
            git::undo_last_commit(repo)?;
            println!("{}", i18n.t(locale, "cli.undoSuccess"));
        }
        Commands::Diff { path, staged } => {
            let diff = git::get_file_diff(repo, &path, staged, false)?;
            println!("{diff}");
        }
        Commands::Log { limit } => {
            let commits = git::get_history(repo, limit)?;
            for c in commits {
                println!("{} {} - {} ({})", c.short_sha, c.summary, c.author, c.date);
            }
        }
        Commands::Branch { action } => match action.unwrap_or(BranchAction::List) {
            BranchAction::List => {
                for b in git::list_branches(repo)? {
                    let cur = if b.is_current { "*" } else { " " };
                    println!("{cur} {}", b.name);
                }
            }
            BranchAction::Switch { name } => {
                git::switch_branch(repo, &name, None)?;
                println!("{}", i18n.t_with(locale, "cli.switchedBranch", &[("name", &name)]));
            }
            BranchAction::Create { name } => {
                git::create_branch(repo, &name)?;
                println!("{}", i18n.t_with(locale, "cli.createdBranch", &[("name", &name)]));
            }
            BranchAction::Delete { name, force } => {
                git::delete_branch(repo, &name, force)?;
                println!("{}", i18n.t_with(locale, "cli.deletedBranch", &[("name", &name)]));
            }
        },
        Commands::Fetch { remote } => {
            let out = git::fetch_with(repo, remote.as_deref(), cred_resolver(&accounts, repo))?;
            println!("{out}");
        }
        Commands::Pull { remote } => {
            let out = git::pull_with(repo, remote.as_deref(), None, None, cred_resolver(&accounts, repo))?;
            println!("{out}");
        }
        Commands::Push { remote } => {
            let out = git::push_with(repo, remote.as_deref(), None, cred_resolver(&accounts, repo))?;
            println!("{out}");
        }
        Commands::Clone { url, dest, account } => {
            let creds = match (&account, git::extract_host_from_url(&url)) {
                (Some(id), Some(host)) => accounts
                    .resolve_account(Some(id), None, &host)
                    .map(|(p, t)| (p.login, t)),
                (_, Some(_)) => creds_for_url(&accounts, repo, &url),
                _ => None,
            };
            let out = git::clone_repository(&url, &dest, creds.as_ref().map(|(u, t)| (u.as_str(), t.as_str())))?;
            println!("{}", i18n.t_with(locale, "cli.clonedTo", &[("path", &out)]));
        }
        Commands::Stash { action } => match action.unwrap_or(StashAction::List) {
            StashAction::List => {
                for s in git::list_stashes(repo)? {
                    println!("{s}");
                }
            }
            StashAction::Push { message } => {
                git::stash_save(repo, message.as_deref())?;
                println!("{}", i18n.t(locale, "cli.stashCreated"));
            }
            StashAction::Pop => {
                git::stash_pop(repo)?;
                println!("{}", i18n.t(locale, "cli.stashPopped"));
            }
        },
        Commands::Account { action } => match action.unwrap_or(AccountAction::List) {
            AccountAction::List => {
                let ov = accounts.list_overview(Some(repo));
                if ov.accounts.is_empty() {
                    println!("{}", i18n.t(locale, "cli.noAccounts"));
                } else {
                    for a in ov.accounts {
                        println!("{} ({}) - {}", a.login, a.host, a.id);
                    }
                }
            }
            AccountAction::LoginGithub { host, client_id } => {
                let host_owned = host.unwrap_or_else(|| git::GITHUB_PUBLIC_HOST.to_string());
                let client_id = resolve_github_client_id(client_id.as_deref(), &host_owned, data_dir)?;
                let init = git::start_device_flow(Some(&host_owned), &client_id)?;
                println!("Open: {}", init.verification_uri);
                println!("Code: {}", init.user_code);
                let _ = open::that(&init.verification_uri);
                println!("Waiting for authorization...");
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(init.interval.max(5)));
                    let res = git::poll_and_connect_device_flow(&accounts, Some(&host_owned), &client_id, &init.device_code, None, false)?;
                    match res.status.as_str() {
                        "authorized" => {
                            let login = res.profile.map(|p| p.login).unwrap_or_default();
                            println!("Authorized as {login}. Account saved.");
                            break;
                        }
                        "pending" | "slow_down" => continue,
                        _ => return Err(format!("Authorization failed: {}", res.error.unwrap_or_default())),
                    }
                }
            }
        },
        Commands::Ai { action } => match action {
            AiAction::CommitMsg => {
                let diff = git::get_file_diff(repo, ".", true, false).unwrap_or_default();
                let res = ai.run_task("commit_message", &diff, None, None)?;
                println!("{}", res.content);
            }
        },
        Commands::Diag => {
            let report = diagnostics::generate_report(Some(repo));
            println!("{}", serde_json::to_string_pretty(&report).unwrap_or_default());
        }
        Commands::Worktree { action } => {
            let _ = action;
            let list = git::list_worktrees(repo)?;
            for wt in list {
                println!("{} [{}]", wt.path, wt.branch.unwrap_or_else(|| "detached".to_string()));
            }
        }
        Commands::Submodule { action } => {
            let _ = action;
            let list = git::list_submodules(repo)?;
            for sm in list {
                println!("{} ({})", sm.path, sm.sha);
            }
        }
        Commands::Lfs => {
            let status = git::get_lfs_status(repo);
            println!("installed={} tracked={:?}", status.installed, status.tracked_patterns);
        }
        Commands::Signing => {
            let cfg = git::get_signing_config(repo);
            println!("gpg_sign={} format={:?} key={:?}", cfg.gpg_sign, cfg.format, cfg.signing_key);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("forge-s0-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn migration_copies_legacy_when_new_empty() {
        let base = fixture("migrate");
        let legacy = base.join("legacy");
        let new = app_data_dir_in(&base);
        std::fs::create_dir_all(legacy.join("sub")).unwrap();
        std::fs::write(legacy.join("accounts.json"), "{}").unwrap();
        std::fs::write(legacy.join("sub/ai.json"), "x").unwrap();
        migrate_legacy_data_dir(&new, &legacy);
        assert_eq!(std::fs::read_to_string(new.join("accounts.json")).unwrap(), "{}");
        assert_eq!(std::fs::read_to_string(new.join("sub/ai.json")).unwrap(), "x");
        assert!(legacy.join("accounts.json").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn migration_never_overwrites_existing() {
        let base = fixture("nooverwrite");
        let legacy = base.join("legacy");
        let new = app_data_dir_in(&base);
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(legacy.join("accounts.json"), "legacy").unwrap();
        std::fs::write(new.join("accounts.json"), "new").unwrap();
        migrate_legacy_data_dir(&new, &legacy);
        assert_eq!(std::fs::read_to_string(new.join("accounts.json")).unwrap(), "new");
        migrate_legacy_data_dir(&new, &new);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn resolve_locale_respects_cli_and_prefs_precedence() {
        let dir = fixture("locale");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("prefs.json"), r#"{"locale":"id"}"#).unwrap();

        assert_eq!(resolve_locale(Some("en"), &dir), Locale::En);
        assert_eq!(resolve_locale(Some("id"), &dir), Locale::Id);
        // When no CLI flag and no FORGE_LANG, reads prefs.json
        if std::env::var("FORGE_LANG").is_err() {
            assert_eq!(resolve_locale(None, &dir), Locale::Id);
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}
