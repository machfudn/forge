use crate::Locale;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitErrorKind {
    MergeConflict,
    AuthFailed,
    NonFastForward,
    ProtectedBranch,
    LargeFile,
    SecretDetected,
    NetworkError,
    DirtyWorkingTree,
    HashAlgorithmMismatch,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedGitError {
    pub kind: GitErrorKind,
    pub raw: String,
    pub localized: String,
}

pub fn parse_git_error(raw: &str) -> GitErrorKind {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("conflict") || lower.contains("unmerged") {
        GitErrorKind::MergeConflict
    } else if lower.contains("authentication failed")
        || lower.contains("could not read username")
        || lower.contains("permission denied (publickey)")
        || lower.contains("401")
        || lower.contains("403")
    {
        GitErrorKind::AuthFailed
    } else if lower.contains("non-fast-forward") || lower.contains("fetch first") {
        GitErrorKind::NonFastForward
    } else if lower.contains("protected branch") || lower.contains("gh006") {
        GitErrorKind::ProtectedBranch
    } else if lower.contains("exceeds github's file size limit") || lower.contains("large file") {
        GitErrorKind::LargeFile
    } else if lower.contains("push protection") || lower.contains("gh013") || lower.contains("secret") {
        GitErrorKind::SecretDetected
    } else if lower.contains("could not resolve host")
        || lower.contains("connection timed out")
        || lower.contains("failed to connect")
    {
        GitErrorKind::NetworkError
    } else if lower.contains("your local changes") || lower.contains("would be overwritten") {
        GitErrorKind::DirtyWorkingTree
    } else if lower.contains("does not support this repository's hash algorithm")
        || lower.contains("incompatible object format")
    {
        GitErrorKind::HashAlgorithmMismatch
    } else {
        GitErrorKind::Unknown
    }
}

pub fn localize_git_error(raw: &str, locale: Locale) -> ParsedGitError {
    let kind = parse_git_error(raw);
    let localized = match (&kind, locale) {
        (GitErrorKind::MergeConflict, Locale::En) => {
            "Merge conflict detected. Resolve conflicted files before continuing."
        }
        (GitErrorKind::MergeConflict, Locale::Id) => {
            "Konflik merge terdeteksi. Selesaikan file yang berkonflik sebelum melanjutkan."
        }
        (GitErrorKind::AuthFailed, Locale::En) => {
            "Authentication failed. Check your credentials or SSH key."
        }
        (GitErrorKind::AuthFailed, Locale::Id) => {
            "Autentikasi gagal. Periksa kredensial atau kunci SSH Anda."
        }
        (GitErrorKind::NonFastForward, Locale::En) => {
            "Remote has newer commits. Pull or rebase before pushing."
        }
        (GitErrorKind::NonFastForward, Locale::Id) => {
            "Remote memiliki commit lebih baru. Lakukan pull atau rebase sebelum push."
        }
        (GitErrorKind::ProtectedBranch, Locale::En) => {
            "Push rejected by branch protection rules."
        }
        (GitErrorKind::ProtectedBranch, Locale::Id) => {
            "Push ditolak oleh aturan proteksi branch."
        }
        (GitErrorKind::LargeFile, Locale::En) => {
            "File exceeds remote size limit. Consider Git LFS or removing the large file."
        }
        (GitErrorKind::LargeFile, Locale::Id) => {
            "Ukuran file melebihi batas remote. Gunakan Git LFS atau hapus file besar tersebut."
        }
        (GitErrorKind::SecretDetected, Locale::En) => {
            "Push blocked: secret or token detected in commit."
        }
        (GitErrorKind::SecretDetected, Locale::Id) => {
            "Push diblokir: secret atau token terdeteksi di dalam commit."
        }
        (GitErrorKind::NetworkError, Locale::En) => {
            "Network error while contacting remote repository."
        }
        (GitErrorKind::NetworkError, Locale::Id) => {
            "Terjadi gangguan jaringan saat menghubungi repositori remote."
        }
        (GitErrorKind::DirtyWorkingTree, Locale::En) => {
            "Working tree has uncommitted changes that would be overwritten."
        }
        (GitErrorKind::DirtyWorkingTree, Locale::Id) => {
            "Working tree memiliki perubahan yang belum di-commit dan akan tertimpa."
        }
        (GitErrorKind::HashAlgorithmMismatch, Locale::En) => {
            "Remote does not support this repository's hash algorithm (SHA-256). Most remotes (e.g. GitHub) only support SHA-1."
        }
        (GitErrorKind::HashAlgorithmMismatch, Locale::Id) => {
            "Remote tidak mendukung algoritma hash repositori ini (SHA-256). Sebagian besar remote (misalnya GitHub) hanya mendukung SHA-1."
        }
        (GitErrorKind::Unknown, _) => raw,
    };

    ParsedGitError {
        kind,
        raw: raw.to_string(),
        localized: localized.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_localizes_git_errors() {
        let err = localize_git_error("error: failed to push some refs (non-fast-forward)", Locale::Id);
        assert_eq!(err.kind, GitErrorKind::NonFastForward);
        assert!(err.localized.contains("pull atau rebase"));

        let hash_err = localize_git_error(
            "fatal: the receiving end does not support this repository's hash algorithm",
            Locale::Id,
        );
        assert_eq!(hash_err.kind, GitErrorKind::HashAlgorithmMismatch);
        assert!(hash_err.localized.contains("SHA-256"));
    }
}
