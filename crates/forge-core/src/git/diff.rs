use super::cli;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Stdio;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageDiffData {
    pub old_image_url: Option<String>,
    pub new_image_url: Option<String>,
    pub extension: String,
}

#[derive(Debug, Clone, Default)]
pub struct ImageDiffBytes {
    pub old_bytes: Option<Vec<u8>>,
    pub new_bytes: Option<Vec<u8>>,
    pub extension: String,
}

/// Returns true when `path` has a supported previewable image extension.
pub fn is_image_path(path: &str) -> bool {
    let ext = Path::new(path.trim())
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" | "bmp"
    )
}

fn validate_image_rel_path(file_path: &str) -> Result<(&str, String), String> {
    let p = file_path.trim();
    if p.is_empty() || p.starts_with('-') || p.contains("..") {
        return Err("Path file tidak valid".into());
    }
    let ext = Path::new(p)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" | "bmp"
    ) {
        return Err("Bukan file format gambar yang didukung".into());
    }
    Ok((p, ext))
}

fn image_mime_for_ext(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "bmp" => "image/bmp",
        _ => "application/octet-stream",
    }
}

/// Loads raw old/new bytes for a working-tree or staged image diff.
pub fn get_working_image_bytes(
    repo: &str,
    file_path: &str,
    staged: bool,
) -> Result<ImageDiffBytes, String> {
    let (p, ext) = validate_image_rel_path(file_path)?;
    let old_bytes = cli::run_bytes(repo, &["show", &format!("HEAD:{p}")]).ok();
    let new_bytes = if staged {
        cli::run_bytes(repo, &["show", &format!(":{p}")]).ok()
    } else {
        fs::read(Path::new(repo).join(p)).ok()
    };
    Ok(ImageDiffBytes {
        old_bytes,
        new_bytes,
        extension: ext,
    })
}

/// Loads raw parent/commit bytes for an image changed in commit `sha` (local or pushed).
/// Handles root commits (no parent), added, deleted, modified, and renamed images.
pub fn get_commit_image_bytes(
    repo: &str,
    sha: &str,
    file_path: &str,
    old_path: Option<&str>,
) -> Result<ImageDiffBytes, String> {
    let s = sha.trim();
    if s.is_empty()
        || s.starts_with('-')
        || !s.bytes().all(|b| b.is_ascii_hexdigit() || b == b'^' || b == b'~')
    {
        return Err("SHA commit tidak valid".into());
    }
    let (p, ext) = validate_image_rel_path(file_path)?;
    let old_rel = match old_path {
        Some(op) if !op.trim().is_empty() => validate_image_rel_path(op)?.0,
        _ => p,
    };
    let old_bytes = cli::run_bytes(repo, &["show", &format!("{s}^:{old_rel}")]).ok();
    let new_bytes = cli::run_bytes(repo, &["show", &format!("{s}:{p}")]).ok();
    Ok(ImageDiffBytes {
        old_bytes,
        new_bytes,
        extension: ext,
    })
}

/// Loads raw base/target bytes for comparing an image between two Git refs.
pub fn get_compare_image_bytes(
    repo: &str,
    base: &str,
    target: &str,
    file_path: &str,
    old_path: Option<&str>,
    three_dot: bool,
) -> Result<ImageDiffBytes, String> {
    let b = base.trim();
    let tg = target.trim();
    if b.is_empty() || b.starts_with('-') || tg.is_empty() || tg.starts_with('-') {
        return Err("Referensi Git tidak valid".into());
    }
    let (p, ext) = validate_image_rel_path(file_path)?;
    let old_rel = match old_path {
        Some(op) if !op.trim().is_empty() => validate_image_rel_path(op)?.0,
        _ => p,
    };
    let old_ref = if three_dot {
        cli::run(repo, &["merge-base", b, tg])
            .ok()
            .map(|out| out.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| b.to_string())
    } else {
        b.to_string()
    };
    let old_bytes = cli::run_bytes(repo, &["show", &format!("{old_ref}:{old_rel}")]).ok();
    let new_bytes = cli::run_bytes(repo, &["show", &format!("{tg}:{p}")]).ok();
    Ok(ImageDiffBytes {
        old_bytes,
        new_bytes,
        extension: ext,
    })
}

fn to_base64(data: &[u8]) -> String {
    const CHARSET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut result = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0];
        let b1 = if chunk.len() > 1 { chunk[1] } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] } else { 0 };
        result.push(CHARSET[(b0 >> 2) as usize] as char);
        result.push(CHARSET[(((b0 & 3) << 4) | (b1 >> 4)) as usize] as char);
        if chunk.len() > 1 {
            result.push(CHARSET[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            result.push('=');
        }
        if chunk.len() > 2 {
            result.push(CHARSET[(b2 & 0x3f) as usize] as char);
        } else {
            result.push('=');
        }
    }
    result
}

pub fn get_image_diff(repo: &str, file_path: &str) -> Result<ImageDiffData, String> {
    let raw = get_working_image_bytes(repo, file_path, false)?;
    let mime = image_mime_for_ext(&raw.extension);
    Ok(ImageDiffData {
        old_image_url: raw.old_bytes.map(|b| format!("data:{mime};base64,{}", to_base64(&b))),
        new_image_url: raw.new_bytes.map(|b| format!("data:{mime};base64,{}", to_base64(&b))),
        extension: raw.extension,
    })
}

pub fn get_file_diff(
    repo: &str,
    file_path: &str,
    staged: bool,
    ignore_whitespace: bool,
) -> Result<String, String> {
    let p = file_path.trim();
    if p.is_empty() || p.starts_with('-') || p.contains("..") {
        return Err("Path file tidak boleh kosong atau tidak valid".into());
    }

    let mut args = vec!["diff"];
    if ignore_whitespace {
        args.push("-w");
    }
    if staged {
        args.push("--cached");
    }
    args.push("--");
    args.push(p);

    let diff_out = cli::run(repo, &args)?;
    if !diff_out.is_empty() || staged {
        return Ok(diff_out);
    }

    let full_path = Path::new(repo).join(p);
    if full_path.exists() && full_path.is_file() {
        if let Ok(meta) = fs::metadata(&full_path) {
            // Guard against large untracked files (> 2MB)
            if meta.len() > 2 * 1024 * 1024 {
                return Ok(format!(
                    "--- /dev/null\n+++ b/{p}\n@@ -0,0 +1,1 @@\n+[File terlalu besar untuk ditampilkan di diff viewer (ukuran: {:.1} MB)]",
                    meta.len() as f64 / (1024.0 * 1024.0)
                ));
            }
        }
        if let Ok(bytes) = fs::read(&full_path) {
            // Handle binary files with null bytes
            if bytes.iter().take(8000).any(|&b| b == 0)
                && !bytes.starts_with(&[0xFF, 0xFE])
                && !bytes.starts_with(&[0xFE, 0xFF])
            {
                return Ok(format!("Binary files /dev/null and b/{p} differ"));
            }
            let content = if bytes.starts_with(&[0xFF, 0xFE]) {
                let u16_chars: Vec<u16> = bytes[2..]
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                String::from_utf16_lossy(&u16_chars)
            } else if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
                String::from_utf8_lossy(&bytes[3..]).into_owned()
            } else {
                String::from_utf8_lossy(&bytes).into_owned()
            };
            let lines: Vec<String> = content.lines().map(|l| format!("+{l}")).collect();
            return Ok(format!(
                "--- /dev/null\n+++ b/{p}\n@@ -0,0 +1,{} @@\n{}",
                lines.len(),
                lines.join("\n")
            ));
        }
    }
    Ok(String::new())
}

pub fn add_to_gitignore(repo: &str, pattern: &str) -> Result<(), String> {
    let pat = pattern.trim();
    if pat.is_empty() {
        return Err("Pattern gitignore tidak boleh kosong".into());
    }
    let gi_path = Path::new(repo).join(".gitignore");
    let mut current = if gi_path.exists() {
        fs::read_to_string(&gi_path).map_err(|e| format!("Gagal membaca .gitignore: {e}"))?
    } else {
        String::new()
    };
    if !current.ends_with('\n') && !current.is_empty() {
        current.push('\n');
    }
    current.push_str(pat);
    current.push('\n');
    fs::write(gi_path, current).map_err(|e| format!("Gagal menyimpan .gitignore: {e}"))?;
    let _ = cli::run(repo, &["rm", "--cached", "-r", "-q", "--", pat]);
    Ok(())
}

pub fn stage_hunk(repo: &str, patch_text: &str, reverse: bool) -> Result<(), String> {
    if !Path::new(repo).join(".git").exists() {
        return Err("Folder bukan repository Git".into());
    }
    if patch_text.trim().is_empty() {
        return Err("Patch text tidak boleh kosong".into());
    }
    let mut args = vec!["-C", repo, "apply", "--cached", "--whitespace=nowarn"];
    if reverse {
        args.push("--reverse");
    }
    args.push("-");

    let mut child = crate::system::command_no_window("git")
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Gagal menjalankan git apply: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(patch_text.as_bytes())
            .map_err(|e| format!("Gagal menulis patch ke stdin: {e}"))?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Gagal menyelesaikan git apply: {e}"))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if err.is_empty() {
            "Gagal melakukan apply hunk ke index".into()
        } else {
            err
        });
    }
    Ok(())
}

pub fn apply_patch_to_worktree(repo: &str, patch_text: &str) -> Result<(), String> {
    if !Path::new(repo).join(".git").exists() {
        return Err("Folder bukan repository Git".into());
    }
    if patch_text.trim().is_empty() {
        return Err("Patch text tidak boleh kosong".into());
    }
    let args = vec!["-C", repo, "apply", "--whitespace=nowarn", "-"];

    let mut child = crate::system::command_no_window("git")
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Gagal menjalankan git apply: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(patch_text.as_bytes())
            .map_err(|e| format!("Gagal menulis patch ke stdin: {e}"))?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Gagal menyelesaikan git apply: {e}"))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if err.is_empty() {
            "Gagal melakukan apply hunk ke working tree".into()
        } else {
            err
        });
    }
    Ok(())
}

fn parse_hunk_starts(header: &str) -> Option<(usize, usize)> {
    // @@ -oldStart[,oldCount] +newStart[,newCount] @@...
    let rest = header.strip_prefix("@@ -")?;
    let (old_part, after_old) = rest.split_once(" +")?;
    let (new_part, _) = after_old.split_once(" @@")?;
    let old_start = old_part
        .split_once(',')
        .map(|(s, _)| s)
        .unwrap_or(old_part)
        .trim()
        .parse::<usize>()
        .ok()?;
    let new_start = new_part
        .split_once(',')
        .map(|(s, _)| s)
        .unwrap_or(new_part)
        .trim()
        .parse::<usize>()
        .ok()?;
    Some((old_start, new_start))
}

pub fn build_selective_hunk_patch(
    hunk_patch: &str,
    selected_indices: &[usize],
    reverse: bool,
) -> Result<String, String> {
    use std::collections::HashSet;
    let selected: HashSet<usize> = selected_indices.iter().copied().collect();
    if selected.is_empty() {
        return Err("Pilih minimal satu baris perubahan".into());
    }

    let normalized = hunk_patch.replace("\r\n", "\n");
    let raw_lines: Vec<&str> = normalized.split('\n').collect();
    let mut header_lines: Vec<&str> = Vec::new();
    let mut hunk_header_idx: Option<usize> = None;

    for (i, line) in raw_lines.iter().enumerate() {
        if line.starts_with("@@ ") {
            hunk_header_idx = Some(i);
            break;
        }
        header_lines.push(line);
    }

    let h_idx = hunk_header_idx.ok_or_else(|| "Header hunk @@ tidak ditemukan".to_string())?;
    let hunk_header = raw_lines[h_idx];
    let (old_start, new_start) =
        parse_hunk_starts(hunk_header).ok_or_else(|| "Format header hunk tidak valid".to_string())?;
    let suffix = hunk_header
        .find(" @@")
        .map(|pos| &hunk_header[pos + 3..])
        .unwrap_or("");

    let mut body_slice = &raw_lines[h_idx + 1..];
    if body_slice.last() == Some(&"") {
        body_slice = &body_slice[..body_slice.len() - 1];
    }

    let mut out_body: Vec<String> = Vec::new();
    let mut old_count: usize = 0;
    let mut new_count: usize = 0;
    let mut has_changes = false;
    let mut last_kept = false;

    for (idx, line) in body_slice.iter().enumerate() {
        if line.starts_with('\\') {
            if last_kept {
                out_body.push((*line).to_string());
            }
            continue;
        }

        if let Some(rest) = line.strip_prefix('+') {
            let is_sel = selected.contains(&idx);
            if !reverse {
                if is_sel {
                    out_body.push(format!("+{rest}"));
                    new_count += 1;
                    has_changes = true;
                    last_kept = true;
                } else {
                    last_kept = false;
                }
            } else if is_sel {
                out_body.push(format!("+{rest}"));
                new_count += 1;
                has_changes = true;
                last_kept = true;
            } else {
                out_body.push(format!(" {rest}"));
                old_count += 1;
                new_count += 1;
                last_kept = true;
            }
        } else if let Some(rest) = line.strip_prefix('-') {
            let is_sel = selected.contains(&idx);
            if !reverse {
                if is_sel {
                    out_body.push(format!("-{rest}"));
                    old_count += 1;
                    has_changes = true;
                    last_kept = true;
                } else {
                    out_body.push(format!(" {rest}"));
                    old_count += 1;
                    new_count += 1;
                    last_kept = true;
                }
            } else if is_sel {
                out_body.push(format!("-{rest}"));
                old_count += 1;
                has_changes = true;
                last_kept = true;
            } else {
                last_kept = false;
            }
        } else {
            out_body.push((*line).to_string());
            old_count += 1;
            new_count += 1;
            last_kept = true;
        }
    }

    if !has_changes {
        return Err("Tidak ada baris perubahan yang dipilih".into());
    }

    let adj_old_start = if old_count == 0 && old_start > 0 {
        old_start
    } else {
        old_start
    };
    let adj_new_start = if new_count == 0 && new_start > 0 {
        new_start
    } else {
        new_start
    };

    let mut out = String::new();
    for h in header_lines {
        out.push_str(h);
        out.push('\n');
    }
    out.push_str(&format!(
        "@@ -{adj_old_start},{old_count} +{adj_new_start},{new_count} @@{suffix}\n"
    ));
    for l in out_body {
        out.push_str(&l);
        out.push('\n');
    }
    Ok(out)
}

pub fn stage_lines(
    repo: &str,
    hunk_patch: &str,
    selected_indices: Vec<usize>,
    reverse: bool,
) -> Result<(), String> {
    let selective_patch = build_selective_hunk_patch(hunk_patch, &selected_indices, reverse)?;
    stage_hunk(repo, &selective_patch, reverse)
}

pub fn discard_hunk(repo: &str, patch_text: &str) -> Result<(), String> {
    if patch_text.trim().is_empty() {
        return Err("Patch text tidak boleh kosong".into());
    }
    let args = vec!["-C", repo, "apply", "--reverse", "--whitespace=nowarn", "-"];
    let mut child = crate::system::command_no_window("git")
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Gagal menjalankan git apply: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(patch_text.as_bytes())
            .map_err(|e| format!("Gagal menulis patch ke stdin: {e}"))?;
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Gagal menyelesaikan git apply: {e}"))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if err.is_empty() {
            "Gagal membuang perubahan hunk".into()
        } else {
            err
        });
    }
    Ok(())
}

pub fn discard_lines(
    repo: &str,
    hunk_patch: &str,
    selected_indices: &[usize],
) -> Result<(), String> {
    let selective_patch = build_selective_hunk_patch(hunk_patch, selected_indices, false)?;
    discard_hunk(repo, &selective_patch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_empty_file_path() {
        assert!(get_file_diff("/tmp", "  ", false, false).is_err());
    }

    #[test]
    fn reject_empty_gitignore_pattern() {
        assert!(add_to_gitignore("/tmp", "   ").is_err());
    }

    #[test]
    fn reject_empty_stage_hunk() {
        assert!(stage_hunk("/tmp", "   ", false).is_err());
    }

    #[test]
    fn selective_stage_and_unstage_lines_on_real_repo() {
        use std::time::{SystemTime, UNIX_EPOCH};

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("forge-line-stage-{nanos}"));
        std::fs::create_dir_all(&root).unwrap();
        let run_git = |args: &[&str]| {
            let out = crate::system::command_no_window("git")
                .args(args)
                .current_dir(&root)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "git {:?} failed: {}",
                args,
                String::from_utf8_lossy(&out.stderr)
            );
        };

        run_git(&["init"]);
        run_git(&["config", "user.name", "Tester"]);
        run_git(&["config", "user.email", "tester@example.com"]);
        std::fs::write(root.join("code.txt"), "line1\nline2\nline3\n").unwrap();
        run_git(&["add", "code.txt"]);
        run_git(&["commit", "-m", "init"]);

        std::fs::write(root.join("code.txt"), "line1\nline2_mod\nline3\nline4_add\n").unwrap();
        let diff = get_file_diff(root.to_str().unwrap(), "code.txt", false, false).unwrap();
        let hunk_start = diff.find("@@ ").unwrap();
        let patch = format!("--- a/code.txt\n+++ b/code.txt\n{}", &diff[hunk_start..]);
        // Body lines: 0=' line1', 1='-line2', 2='+line2_mod', 3=' line3', 4='+line4_add'
        // Stage only line4_add (index 4)
        stage_lines(root.to_str().unwrap(), &patch, vec![4], false).unwrap();
        let staged_diff = get_file_diff(root.to_str().unwrap(), "code.txt", true, false).unwrap();
        assert!(staged_diff.contains("+line4_add"));
        assert!(!staged_diff.contains("+line2_mod"));

        // Now unstage line4_add
        let staged_hunk = staged_diff.find("@@ ").unwrap();
        let staged_patch = format!("--- a/code.txt\n+++ b/code.txt\n{}", &staged_diff[staged_hunk..]);
        let body_lines: Vec<&str> = staged_diff[staged_hunk..].lines().skip(1).collect();
        let add_idx = body_lines.iter().position(|l| *l == "+line4_add").unwrap();
        stage_lines(root.to_str().unwrap(), &staged_patch, vec![add_idx], true).unwrap();
        let after_unstage = get_file_diff(root.to_str().unwrap(), "code.txt", true, false).unwrap();
        assert!(after_unstage.trim().is_empty());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn image_bytes_helpers_cover_working_commit_and_compare() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("forge-img-diff-{nanos}"));
        std::fs::create_dir_all(&root).unwrap();
        let run_git = |args: &[&str]| {
            let out = crate::system::command_no_window("git")
                .args(args)
                .current_dir(&root)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "git {:?} failed: {}",
                args,
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };

        assert!(is_image_path("assets/logo.PNG"));
        assert!(is_image_path("icons/app.svg"));
        assert!(!is_image_path("src/main.rs"));

        run_git(&["init", "-b", "main"]);
        run_git(&["config", "user.name", "Tester"]);
        run_git(&["config", "user.email", "tester@example.com"]);

        let v1 = b"PNG-V1-DATA".to_vec();
        let v2 = b"PNG-V2-UPDATED".to_vec();
        let v3 = b"PNG-V3-STAGED".to_vec();
        let v4 = b"PNG-V4-WORKTREE".to_vec();

        // Commit 1 (root): add logo.png
        std::fs::write(root.join("logo.png"), &v1).unwrap();
        run_git(&["add", "logo.png"]);
        run_git(&["commit", "-m", "add logo"]);
        let c1 = run_git(&["rev-parse", "HEAD"]);

        let repo_s = root.to_str().unwrap();
        let added = get_commit_image_bytes(repo_s, &c1, "logo.png", None).unwrap();
        assert!(added.old_bytes.is_none());
        assert_eq!(added.new_bytes.as_deref(), Some(v1.as_slice()));

        // Commit 2: modify logo.png
        std::fs::write(root.join("logo.png"), &v2).unwrap();
        run_git(&["add", "logo.png"]);
        run_git(&["commit", "-m", "update logo"]);
        let c2 = run_git(&["rev-parse", "HEAD"]);

        let modified = get_commit_image_bytes(repo_s, &c2, "logo.png", None).unwrap();
        assert_eq!(modified.old_bytes.as_deref(), Some(v1.as_slice()));
        assert_eq!(modified.new_bytes.as_deref(), Some(v2.as_slice()));

        // Compare c1..c2
        let cmp = get_compare_image_bytes(repo_s, &c1, &c2, "logo.png", None, false).unwrap();
        assert_eq!(cmp.old_bytes.as_deref(), Some(v1.as_slice()));
        assert_eq!(cmp.new_bytes.as_deref(), Some(v2.as_slice()));

        // Staged vs unstaged working tree image bytes
        std::fs::write(root.join("logo.png"), &v3).unwrap();
        run_git(&["add", "logo.png"]);
        std::fs::write(root.join("logo.png"), &v4).unwrap();

        let staged_img = get_working_image_bytes(repo_s, "logo.png", true).unwrap();
        assert_eq!(staged_img.old_bytes.as_deref(), Some(v2.as_slice()));
        assert_eq!(staged_img.new_bytes.as_deref(), Some(v3.as_slice()));

        let unstaged_img = get_working_image_bytes(repo_s, "logo.png", false).unwrap();
        assert_eq!(unstaged_img.old_bytes.as_deref(), Some(v2.as_slice()));
        assert_eq!(unstaged_img.new_bytes.as_deref(), Some(v4.as_slice()));

        // Commit 3: rename logo.png -> brand.png
        run_git(&["checkout", "-f", "HEAD", "--", "logo.png"]);
        run_git(&["mv", "logo.png", "brand.png"]);
        run_git(&["commit", "-m", "rename logo"]);
        let c3 = run_git(&["rev-parse", "HEAD"]);

        let renamed = get_commit_image_bytes(repo_s, &c3, "brand.png", Some("logo.png")).unwrap();
        assert_eq!(renamed.old_bytes.as_deref(), Some(v2.as_slice()));
        assert_eq!(renamed.new_bytes.as_deref(), Some(v2.as_slice()));

        // Commit 4: delete brand.png
        run_git(&["rm", "brand.png"]);
        run_git(&["commit", "-m", "remove brand"]);
        let c4 = run_git(&["rev-parse", "HEAD"]);

        let deleted = get_commit_image_bytes(repo_s, &c4, "brand.png", None).unwrap();
        assert_eq!(deleted.old_bytes.as_deref(), Some(v2.as_slice()));
        assert!(deleted.new_bytes.is_none());

        let _ = std::fs::remove_dir_all(&root);
    }
}
