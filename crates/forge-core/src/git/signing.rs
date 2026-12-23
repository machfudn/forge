use super::cli;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SigningConfig {
    pub gpg_sign: bool,
    pub format: String,
    pub signing_key: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum SignatureStatus {
    Good,
    Bad,
    Untrusted,
    Unsigned,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CommitSignature {
    pub status: SignatureStatus,
    pub signer: Option<String>,
    pub key_id: Option<String>,
}

pub fn get_signing_config(repo: &str) -> SigningConfig {
    let gpg_sign = cli::run(repo, &["config", "--get", "commit.gpgsign"])
        .map(|s| s.trim().eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let format = cli::run(repo, &["config", "--get", "gpg.format"])
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "openpgp".to_string());
    let signing_key = cli::run(repo, &["config", "--get", "user.signingkey"])
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    SigningConfig {
        gpg_sign,
        format,
        signing_key,
    }
}

pub fn set_signing_config(
    repo: &str,
    enabled: bool,
    format: &str,
    signing_key: Option<&str>,
) -> Result<(), String> {
    cli::run(
        repo,
        &[
            "config",
            "commit.gpgsign",
            if enabled { "true" } else { "false" },
        ],
    )?;
    if !format.is_empty() {
        cli::run(repo, &["config", "gpg.format", format])?;
    }
    if let Some(key) = signing_key {
        if !key.trim().is_empty() {
            cli::run(repo, &["config", "user.signingkey", key.trim()])?;
        }
    }
    Ok(())
}

pub fn verify_commit_signature(repo: &str, commit_hash: &str) -> CommitSignature {
    let out = cli::run(
        repo,
        &["log", "-1", "--format=%G?%x1f%GS%x1f%GK", commit_hash],
    );
    match out {
        Ok(line) => {
            let parts: Vec<&str> = line.trim().split('\x1f').collect();
            let code = parts.first().copied().unwrap_or("N");
            let status = match code {
                "G" => SignatureStatus::Good,
                "B" => SignatureStatus::Bad,
                "U" | "X" | "Y" => SignatureStatus::Untrusted,
                "N" => SignatureStatus::Unsigned,
                _ => SignatureStatus::Unknown,
            };
            let signer = parts
                .get(1)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let key_id = parts
                .get(2)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            CommitSignature {
                status,
                signer,
                key_id,
            }
        }
        Err(_) => CommitSignature {
            status: SignatureStatus::Unknown,
            signer: None,
            key_id: None,
        },
    }
}
