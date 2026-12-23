use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntaxLanguage {
    Rust,
    TypeScript,
    JavaScript,
    Python,
    Markdown,
    Json,
    Toml,
    PlainText,
}

pub fn detect_language(path: &str) -> SyntaxLanguage {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "rs" => SyntaxLanguage::Rust,
        "ts" | "tsx" => SyntaxLanguage::TypeScript,
        "js" | "jsx" | "mjs" => SyntaxLanguage::JavaScript,
        "py" => SyntaxLanguage::Python,
        "md" | "markdown" => SyntaxLanguage::Markdown,
        "json" => SyntaxLanguage::Json,
        "toml" => SyntaxLanguage::Toml,
        _ => SyntaxLanguage::PlainText,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WordDiffKind {
    Equal,
    Removed,
    Added,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordDiffSpan {
    pub kind: WordDiffKind,
    pub text: String,
}

/// Computes a simple token/word-level diff between `old_line` and `new_line`
/// by stripping common prefix and suffix tokens.
pub fn compute_word_diff(old_line: &str, new_line: &str) -> Vec<WordDiffSpan> {
    let old_tokens: Vec<&str> = old_line.split_inclusive(char::is_whitespace).collect();
    let new_tokens: Vec<&str> = new_line.split_inclusive(char::is_whitespace).collect();

    let mut prefix = 0;
    while prefix < old_tokens.len()
        && prefix < new_tokens.len()
        && old_tokens[prefix] == new_tokens[prefix]
    {
        prefix += 1;
    }

    let mut suffix = 0;
    while suffix + prefix < old_tokens.len()
        && suffix + prefix < new_tokens.len()
        && old_tokens[old_tokens.len() - 1 - suffix] == new_tokens[new_tokens.len() - 1 - suffix]
    {
        suffix += 1;
    }

    let mut spans = Vec::new();
    if prefix > 0 {
        spans.push(WordDiffSpan {
            kind: WordDiffKind::Equal,
            text: old_tokens[..prefix].concat(),
        });
    }

    let old_mid_end = old_tokens.len() - suffix;
    if prefix < old_mid_end {
        spans.push(WordDiffSpan {
            kind: WordDiffKind::Removed,
            text: old_tokens[prefix..old_mid_end].concat(),
        });
    }

    let new_mid_end = new_tokens.len() - suffix;
    if prefix < new_mid_end {
        spans.push(WordDiffSpan {
            kind: WordDiffKind::Added,
            text: new_tokens[prefix..new_mid_end].concat(),
        });
    }

    if suffix > 0 {
        spans.push(WordDiffSpan {
            kind: WordDiffKind::Equal,
            text: old_tokens[old_mid_end..].concat(),
        });
    }

    spans
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlameLine {
    pub line_number: usize,
    pub sha: String,
    pub author: String,
    pub timestamp: i64,
    pub content: String,
    pub heat_score: f32,
}

pub fn parse_blame_porcelain(output: &str) -> Vec<BlameLine> {
    let mut lines = Vec::new();
    let mut current_sha = String::new();
    let mut current_author = String::new();
    let mut current_ts: i64 = 0;
    let mut line_no: usize = 0;

    for raw in output.lines() {
        if let Some(content) = raw.strip_prefix('\t') {
            line_no += 1;
            lines.push(BlameLine {
                line_number: line_no,
                sha: current_sha.clone(),
                author: current_author.clone(),
                timestamp: current_ts,
                content: content.to_string(),
                heat_score: 0.5,
            });
        } else if let Some(author) = raw.strip_prefix("author ") {
            current_author = author.to_string();
        } else if let Some(ts) = raw.strip_prefix("author-time ") {
            current_ts = ts.trim().parse::<i64>().unwrap_or(0);
        } else if let Some(oid) = raw.split_whitespace().next() {
            if (oid.len() == 40 || oid.len() == 64) && oid.bytes().all(|b| b.is_ascii_hexdigit()) {
                current_sha = oid[..7].to_string();
            }
        }
    }

    if let (Some(min_ts), Some(max_ts)) = (
        lines.iter().map(|l| l.timestamp).min(),
        lines.iter().map(|l| l.timestamp).max(),
    ) {
        let span = (max_ts - min_ts).max(1) as f32;
        for l in &mut lines {
            l.heat_score = ((l.timestamp - min_ts) as f32 / span).clamp(0.0, 1.0);
        }
    }

    lines
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinaryDiffMeta {
    pub is_image: bool,
    pub format: String,
    pub old_size_bytes: usize,
    pub new_size_bytes: usize,
}

impl BinaryDiffMeta {
    pub fn size_delta_bytes(&self) -> isize {
        self.new_size_bytes as isize - self.old_size_bytes as isize
    }
}

pub fn inspect_binary_diff(path: &str, old_bytes: usize, new_bytes: usize) -> BinaryDiffMeta {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("bin")
        .to_ascii_lowercase();
    let is_image = matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" | "bmp"
    );
    BinaryDiffMeta {
        is_image,
        format: ext,
        old_size_bytes: old_bytes,
        new_size_bytes: new_bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_diff_highlights_changed_token() {
        let spans = compute_word_diff("let count = 1;", "let count = 2;");
        assert_eq!(spans.len(), 3);
        assert_eq!(spans[0].kind, WordDiffKind::Equal);
        assert_eq!(spans[1], WordDiffSpan { kind: WordDiffKind::Removed, text: "1;".into() });
        assert_eq!(spans[2], WordDiffSpan { kind: WordDiffKind::Added, text: "2;".into() });
    }

    #[test]
    fn detect_language_recognizes_rust() {
        assert_eq!(detect_language("src/main.rs"), SyntaxLanguage::Rust);
    }

    #[test]
    fn inspect_binary_diff_detects_image() {
        let meta = inspect_binary_diff("assets/logo.png", 1024, 1536);
        assert!(meta.is_image);
        assert_eq!(meta.size_delta_bytes(), 512);
    }

    #[test]
    fn parse_blame_porcelain_supports_sha1_and_sha256() {
        let sha1 = "0123456789abcdef0123456789abcdef01234567";
        let sha256 = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";
        let raw = format!(
            "{sha1} 1 1 1\nauthor Alice\nauthor-time 1700000000\n\tfirst line\n\
             {sha256} 2 2 1\nauthor Bob\nauthor-time 1700000100\n\tsecond line\n"
        );
        let parsed = parse_blame_porcelain(&raw);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].sha, "0123456");
        assert_eq!(parsed[1].sha, "fedcba9");
    }
}
