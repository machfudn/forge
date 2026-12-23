use crate::components::commit_avatar_badge;
use forge_core::git::CommitInfo;
use forge_theme::ForgeTokens;
use rune::shape::{LineCap, Path, Shape};
use rune::{el, Color, El};
use std::collections::HashSet;

pub const GRAPH_PALETTE: [u32; 8] = [
    0x58A6FF, // blue
    0x3FB950, // green
    0xBC8CFF, // purple
    0xF0883E, // orange
    0xF778BA, // pink
    0x79C0FF, // sky
    0xD29922, // amber
    0x56D364, // mint
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentKind {
    Vertical,
    BranchIn,
    MergeOut,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphSegment {
    pub from_lane: usize,
    pub to_lane: usize,
    pub color_index: usize,
    pub kind: SegmentKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GraphRowLayout {
    pub lane: usize,
    pub color_index: usize,
    pub branch_name: Option<String>,
    pub max_lanes: usize,
    pub incoming_lanes: Vec<(usize, usize)>, // (lane, color_index)
    pub outgoing_lanes: Vec<(usize, usize)>, // (lane, color_index)
    pub segments: Vec<GraphSegment>,
}

fn infer_merge_branch_name(summary: &str) -> Option<String> {
    for prefix in [
        "Merge branch '",
        "Merge remote-tracking branch '",
        "merge branch '",
        "merge remote-tracking branch '",
    ] {
        if let Some(rest) = summary.strip_prefix(prefix) {
            if let Some((name, _)) = rest.split_once('\'') {
                let clean = name.trim().strip_prefix("refs/heads/").unwrap_or(name.trim());
                if !clean.is_empty() {
                    return Some(clean.to_string());
                }
            }
        }
    }
    if let Some(idx) = summary.find(" from ") {
        if summary.to_ascii_lowercase().starts_with("merge pull request #") {
            let rest = summary[idx + 6..].trim();
            if let Some(tok) = rest.split_whitespace().next() {
                let clean = tok.strip_prefix("refs/heads/").unwrap_or(tok);
                if !clean.is_empty() {
                    return Some(clean.to_string());
                }
            }
        }
    }
    None
}

/// Computes multi-lane rail coordinates for newest-first commits.
pub fn compute_commit_graph(commits: &[CommitInfo]) -> Vec<GraphRowLayout> {
    let sha_set: HashSet<&str> = commits.iter().map(|c| c.sha.as_str()).collect();
    let mut active_slots: Vec<Option<String>> = Vec::new();
    let mut lane_colors: Vec<usize> = Vec::new();
    let mut lane_branches: Vec<Option<String>> = Vec::new();
    let mut next_color: usize = 0;

    let mut alloc_color = || {
        let c = next_color % GRAPH_PALETTE.len();
        next_color += 1;
        c
    };

    let mut rows = Vec::with_capacity(commits.len());

    for commit in commits {
        let incoming_lanes: Vec<(usize, usize)> = active_slots
            .iter()
            .enumerate()
            .filter_map(|(i, slot)| slot.as_ref().map(|_| (i, lane_colors.get(i).copied().unwrap_or(0))))
            .collect();

        let mut lane = active_slots
            .iter()
            .position(|slot| slot.as_deref() == Some(commit.sha.as_str()));

        if lane.is_none() {
            if let Some(free_idx) = active_slots.iter().position(|slot| slot.is_none()) {
                active_slots[free_idx] = Some(commit.sha.clone());
                if free_idx >= lane_colors.len() {
                    lane_colors.resize(free_idx + 1, 0);
                }
                if free_idx >= lane_branches.len() {
                    lane_branches.resize(free_idx + 1, None);
                }
                lane_colors[free_idx] = alloc_color();
                lane = Some(free_idx);
            } else {
                let idx = active_slots.len();
                active_slots.push(Some(commit.sha.clone()));
                lane_colors.push(alloc_color());
                lane_branches.push(None);
                lane = Some(idx);
            }
        }

        let lane = lane.unwrap_or(0);
        if lane >= lane_branches.len() {
            lane_branches.resize(lane + 1, None);
        }
        if let Some(branch_ref) = commit
            .refs
            .iter()
            .find(|r| r.kind == "branch" || r.kind == "remote")
        {
            lane_branches[lane] = Some(branch_ref.name.clone());
        }
        let row_branch_name = lane_branches.get(lane).cloned().flatten();
        let node_color = lane_colors.get(lane).copied().unwrap_or(0);
        let mut segments = Vec::new();

        // Any secondary slots pointing to this commit converge into `lane`
        for i in 0..active_slots.len() {
            if i != lane && active_slots[i].as_deref() == Some(commit.sha.as_str()) {
                segments.push(GraphSegment {
                    from_lane: i,
                    to_lane: lane,
                    color_index: lane_colors.get(i).copied().unwrap_or(node_color),
                    kind: SegmentKind::BranchIn,
                });
                active_slots[i] = None;
                if i < lane_branches.len() {
                    lane_branches[i] = None;
                }
            }
        }

        let valid_parents: Vec<&str> = commit
            .parents
            .iter()
            .map(|p| p.as_str())
            .filter(|p| sha_set.contains(p))
            .collect();

        if valid_parents.is_empty() {
            active_slots[lane] = None;
            if lane < lane_branches.len() {
                lane_branches[lane] = None;
            }
        } else {
            active_slots[lane] = Some(valid_parents[0].to_string());
            segments.push(GraphSegment {
                from_lane: lane,
                to_lane: lane,
                color_index: node_color,
                kind: SegmentKind::Vertical,
            });

            for &parent_sha in valid_parents.iter().skip(1) {
                let p_lane = if let Some(existing) = active_slots
                    .iter()
                    .position(|s| s.as_deref() == Some(parent_sha))
                {
                    existing
                } else if let Some(free) = active_slots.iter().position(|s| s.is_none()) {
                    active_slots[free] = Some(parent_sha.to_string());
                    if free >= lane_colors.len() {
                        lane_colors.resize(free + 1, 0);
                    }
                    if free >= lane_branches.len() {
                        lane_branches.resize(free + 1, None);
                    }
                    lane_colors[free] = alloc_color();
                    free
                } else {
                    let idx = active_slots.len();
                    active_slots.push(Some(parent_sha.to_string()));
                    lane_colors.push(alloc_color());
                    lane_branches.push(None);
                    idx
                };

                if p_lane < lane_branches.len() && lane_branches[p_lane].is_none() {
                    lane_branches[p_lane] = infer_merge_branch_name(&commit.summary);
                }

                segments.push(GraphSegment {
                    from_lane: lane,
                    to_lane: p_lane,
                    color_index: lane_colors.get(p_lane).copied().unwrap_or(node_color),
                    kind: SegmentKind::MergeOut,
                });
            }
        }

        let outgoing_lanes: Vec<(usize, usize)> = active_slots
            .iter()
            .enumerate()
            .filter_map(|(i, slot)| slot.as_ref().map(|_| (i, lane_colors.get(i).copied().unwrap_or(0))))
            .collect();

        // Trim trailing empty slots
        while active_slots.last().is_some_and(|s| s.is_none()) {
            active_slots.pop();
        }

        let max_lanes = incoming_lanes
            .iter()
            .map(|(l, _)| *l + 1)
            .chain(outgoing_lanes.iter().map(|(l, _)| *l + 1))
            .chain(std::iter::once(lane + 1))
            .max()
            .unwrap_or(1);

        rows.push(GraphRowLayout {
            lane,
            color_index: node_color,
            branch_name: row_branch_name,
            max_lanes,
            incoming_lanes,
            outgoing_lanes,
            segments,
        });
    }

    rows
}

pub fn lane_color_rgba(color_index: usize) -> [f32; 4] {
    let hex = GRAPH_PALETTE[color_index % GRAPH_PALETTE.len()];
    let r = ((hex >> 16) & 0xFF) as f32 / 255.0;
    let g = ((hex >> 8) & 0xFF) as f32 / 255.0;
    let b = (hex & 0xFF) as f32 / 255.0;
    [r, g, b, 1.0]
}

fn lane_color(color_index: usize) -> Color {
    let hex = GRAPH_PALETTE[color_index % GRAPH_PALETTE.len()];
    let r = ((hex >> 16) & 0xFF) as u8;
    let g = ((hex >> 8) & 0xFF) as u8;
    let b = (hex & 0xFF) as u8;
    Color::srgba_u8(r, g, b, 255)
}

/// Computes the responsive graph column width in points for a given visible lane count and viewport width.
pub fn compute_graph_col_width(max_lanes: usize, win_w: f32) -> f32 {
    const LANE_STEP: f32 = 16.0;
    const LEFT_PAD: f32 = 14.0;
    let lanes = max_lanes.clamp(1, 8);
    let natural = (LEFT_PAD * 2.0 + ((lanes - 1) as f32) * LANE_STEP).max(54.0);
    if win_w < 760.0 {
        let cap = (win_w * 0.28).clamp(54.0, 120.0);
        natural.min(cap)
    } else {
        natural
    }
}

/// Renders one row's multi-lane rail & commit avatar node cell within `col_width`.
pub fn render_commit_graph_cell(
    graph: &GraphRowLayout,
    author: &str,
    avatar_pixels: Option<&rune::Pixels>,
    is_head: bool,
    row_height: f32,
    col_width: f32,
    max_lanes: usize,
    t: ForgeTokens,
) -> El {
    const LANE_STEP: f32 = 16.0;
    const LEFT_PAD: f32 = 14.0;
    let lanes = max_lanes.max(graph.max_lanes).clamp(1, 8);
    let width = col_width.max(54.0);
    let lane_step = if lanes > 1 {
        ((width - LEFT_PAD * 2.0) / (lanes - 1) as f32).clamp(7.0, LANE_STEP)
    } else {
        LANE_STEP
    };
    let mid_y = row_height * 0.5;
    let stroke_w = 2.0;

    let mut shape = Shape::new();

    // Pass-through top half rails
    for &(l, col_idx) in &graph.incoming_lanes {
        if l >= lanes {
            continue;
        }
        let x = LEFT_PAD + (l as f32) * lane_step;
        let path = Path::new().move_to([x, 0.0]).line_to([x, mid_y]);
        shape = shape.stroke_path(&path, stroke_w, LineCap::Butt, lane_color(col_idx));
    }

    // Pass-through bottom half rails
    for &(l, col_idx) in &graph.outgoing_lanes {
        if l >= lanes {
            continue;
        }
        let x = LEFT_PAD + (l as f32) * lane_step;
        let path = Path::new().move_to([x, mid_y]).line_to([x, row_height]);
        shape = shape.stroke_path(&path, stroke_w, LineCap::Butt, lane_color(col_idx));
    }

    // Branch-in and merge-out curved connectors
    for seg in &graph.segments {
        if seg.from_lane >= lanes || seg.to_lane >= lanes {
            continue;
        }
        let x1 = LEFT_PAD + (seg.from_lane as f32) * lane_step;
        let x2 = LEFT_PAD + (seg.to_lane as f32) * lane_step;
        let col = lane_color(seg.color_index);
        match seg.kind {
            SegmentKind::Vertical => {
                let path = Path::new().move_to([x1, mid_y]).line_to([x1, row_height]);
                shape = shape.stroke_path(&path, stroke_w, LineCap::Butt, col);
            }
            SegmentKind::BranchIn => {
                let path = Path::new()
                    .move_to([x1, 0.0])
                    .cubic_to([x1, mid_y * 0.6], [x2, mid_y * 0.4], [x2, mid_y]);
                shape = shape.stroke_path(&path, stroke_w, LineCap::Round, col);
            }
            SegmentKind::MergeOut => {
                let path = Path::new()
                    .move_to([x1, mid_y])
                    .cubic_to(
                        [x1, mid_y + (row_height - mid_y) * 0.6],
                        [x2, mid_y + (row_height - mid_y) * 0.4],
                        [x2, row_height],
                    );
                shape = shape.stroke_path(&path, stroke_w, LineCap::Round, col);
            }
        }
    }

    let nx = (LEFT_PAD + (graph.lane.min(lanes - 1) as f32) * lane_step)
        .min((width - LEFT_PAD).max(LEFT_PAD));
    let ring_rgba = lane_color_rgba(graph.color_index);
    let avatar_size = (row_height - 10.0).clamp(16.0, 20.0);
    let outer_size = if is_head { avatar_size + 4.0 } else { avatar_size };
    let avatar_el = commit_avatar_badge(author, avatar_pixels, avatar_size, ring_rgba, is_head, t)
        .absolute(nx - outer_size * 0.5, mid_y - outer_size * 0.5);

    el().w(width)
        .h(row_height)
        .clip_soft(0.0)
        .child(el::canvas(shape).w(width).h(row_height))
        .child(avatar_el)
}
