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
    RemoteNotFound,
    BranchNotFound,
    LockFileExists,
    NothingToCommit,
    DetachedHead,
    NoUpstream,
    EmptyCommitMessage,
    AlreadyUpToDate,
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
    } else if lower.contains("does not appear to be a git repository")
        || lower.contains("no such remote")
    {
        GitErrorKind::RemoteNotFound
    } else if lower.contains("pathspec")
        || lower.contains("not a valid ref")
        || lower.contains("did not match any file")
    {
        GitErrorKind::BranchNotFound
    } else if lower.contains("index.lock")
        || (lower.contains("unable to create") && lower.contains(".lock"))
    {
        GitErrorKind::LockFileExists
    } else if lower.contains("nothing to commit") || lower.contains("working tree clean") {
        GitErrorKind::NothingToCommit
    } else if lower.contains("detached head") {
        GitErrorKind::DetachedHead
    } else if lower.contains("no upstream branch") || lower.contains("has no upstream") {
        GitErrorKind::NoUpstream
    } else if lower.contains("empty commit message") {
        GitErrorKind::EmptyCommitMessage
    } else if lower.contains("already up to date") || lower.contains("already up-to-date") {
        GitErrorKind::AlreadyUpToDate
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
        (GitErrorKind::RemoteNotFound, Locale::En) => {
            "Remote repository not found. Check the remote name or URL."
        }
        (GitErrorKind::RemoteNotFound, Locale::Id) => {
            "Repositori remote tidak ditemukan. Periksa nama atau URL remote."
        }
        (GitErrorKind::BranchNotFound, Locale::En) => {
            "Branch, tag, or path reference could not be found."
        }
        (GitErrorKind::BranchNotFound, Locale::Id) => {
            "Referensi branch, tag, atau path tidak ditemukan."
        }
        (GitErrorKind::LockFileExists, Locale::En) => {
            "Git lock file exists (e.g. .git/index.lock). Wait for another Git process or clear the lock in Maintenance."
        }
        (GitErrorKind::LockFileExists, Locale::Id) => {
            "File lock Git masih ada (misalnya .git/index.lock). Tunggu proses Git lain atau bersihkan lock di menu Pemeliharaan."
        }
        (GitErrorKind::NothingToCommit, Locale::En) => {
            "Nothing to commit, working tree clean."
        }
        (GitErrorKind::NothingToCommit, Locale::Id) => {
            "Tidak ada perubahan untuk di-commit, working tree bersih."
        }
        (GitErrorKind::DetachedHead, Locale::En) => {
            "HEAD is detached. Switch to or create a branch before continuing."
        }
        (GitErrorKind::DetachedHead, Locale::Id) => {
            "HEAD sedang terlepas (detached). Pindah atau buat branch terlebih dahulu sebelum melanjutkan."
        }
        (GitErrorKind::NoUpstream, Locale::En) => {
            "Current branch has no upstream tracking branch configured."
        }
        (GitErrorKind::NoUpstream, Locale::Id) => {
            "Branch saat ini belum memiliki upstream tracking branch."
        }
        (GitErrorKind::EmptyCommitMessage, Locale::En) => {
            "Commit aborted: commit message cannot be empty."
        }
        (GitErrorKind::EmptyCommitMessage, Locale::Id) => {
            "Commit dibatalkan: pesan commit tidak boleh kosong."
        }
        (GitErrorKind::AlreadyUpToDate, Locale::En) => {
            "Already up to date."
        }
        (GitErrorKind::AlreadyUpToDate, Locale::Id) => {
            "Sudah mutakhir (up to date)."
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

        assert_eq!(
            localize_git_error("fatal: 'origin' does not appear to be a git repository", Locale::Id).kind,
            GitErrorKind::RemoteNotFound
        );
        assert_eq!(
            localize_git_error("fatal: Unable to create '.git/index.lock': File exists.", Locale::Id).kind,
            GitErrorKind::LockFileExists
        );
        assert_eq!(
            localize_git_error("nothing to commit, working tree clean", Locale::Id).kind,
            GitErrorKind::NothingToCommit
        );
        assert_eq!(
            localize_git_error("fatal: The current branch feat has no upstream branch.", Locale::Id).kind,
            GitErrorKind::NoUpstream
        );
        assert_eq!(
            localize_git_error("Already up to date.", Locale::Id).kind,
            GitErrorKind::AlreadyUpToDate
        );
        assert_eq!(
            localize_git_error("error: pathspec 'foo' did not match any file(s) known to git", Locale::En).kind,
            GitErrorKind::BranchNotFound
        );
        assert_eq!(
            localize_git_error("You are in 'detached HEAD' state.", Locale::En).kind,
            GitErrorKind::DetachedHead
        );
        assert_eq!(
            localize_git_error("Aborting commit due to empty commit message.", Locale::En).kind,
            GitErrorKind::EmptyCommitMessage
        );
    }
}
