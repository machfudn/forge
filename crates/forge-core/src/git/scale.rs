use super::cli;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct VirtualWindow {
    pub start_index: usize,
    pub end_index: usize,
    pub total_items: usize,
}

/// Compute a virtualized slice window for large diff or commit history lists.
pub fn compute_virtual_window(
    total_items: usize,
    scroll_offset: usize,
    viewport_rows: usize,
    overscan: usize,
) -> VirtualWindow {
    if total_items == 0 || viewport_rows == 0 {
        return VirtualWindow {
            start_index: 0,
            end_index: 0,
            total_items,
        };
    }
    let clamped_offset = scroll_offset.min(total_items.saturating_sub(1));
    let start_index = clamped_offset.saturating_sub(overscan);
    let end_index = (clamped_offset + viewport_rows + overscan).min(total_items);
    VirtualWindow {
        start_index,
        end_index,
        total_items,
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum CloneFilter {
    Full,
    BlobNone,
    TreeZero,
}

impl CloneFilter {
    pub fn as_git_arg(self) -> Option<&'static str> {
        match self {
            CloneFilter::Full => None,
            CloneFilter::BlobNone => Some("--filter=blob:none"),
            CloneFilter::TreeZero => Some("--filter=tree:0"),
        }
    }
}

pub fn sparse_checkout_init(repo: &str, cone: bool) -> Result<String, String> {
    if cone {
        cli::run(repo, &["sparse-checkout", "init", "--cone"])
    } else {
        cli::run(repo, &["sparse-checkout", "init", "--no-cone"])
    }
}

pub fn sparse_checkout_set(repo: &str, paths: &[&str]) -> Result<String, String> {
    let mut args = vec!["sparse-checkout", "set"];
    args.extend_from_slice(paths);
    cli::run(repo, &args)
}

pub fn sparse_checkout_disable(repo: &str) -> Result<String, String> {
    cli::run(repo, &["sparse-checkout", "disable"])
}
