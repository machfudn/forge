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
    pub max_lanes: usize,
    pub incoming_lanes: Vec<(usize, usize)>, // (lane, color_index)
    pub outgoing_lanes: Vec<(usize, usize)>, // (lane, color_index)
    pub segments: Vec<GraphSegment>,
}

/// Computes multi-lane rail coordinates for newest-first commits.
pub fn compute_commit_graph(commits: &[CommitInfo]) -> Vec<GraphRowLayout> {
    let sha_set: HashSet<&str> = commits.iter().map(|c| c.sha.as_str()).collect();
    let mut active_slots: Vec<Option<String>> = Vec::new();
    let mut lane_colors: Vec<usize> = Vec::new();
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
                lane_colors[free_idx] = alloc_color();
                lane = Some(free_idx);
            } else {
                let idx = active_slots.len();
                active_slots.push(Some(commit.sha.clone()));
                lane_colors.push(alloc_color());
                lane = Some(idx);
            }
        }

        let lane = lane.unwrap_or(0);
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
                    lane_colors[free] = alloc_color();
                    free
                } else {
                    let idx = active_slots.len();
                    active_slots.push(Some(parent_sha.to_string()));
                    lane_colors.push(alloc_color());
                    idx
                };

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
            max_lanes,
            incoming_lanes,
            outgoing_lanes,
            segments,
        });
    }

    rows
}

fn lane_color(color_index: usize) -> Color {
    let hex = GRAPH_PALETTE[color_index % GRAPH_PALETTE.len()];
    let r = ((hex >> 16) & 0xFF) as u8;
    let g = ((hex >> 8) & 0xFF) as u8;
    let b = (hex & 0xFF) as u8;
    Color::srgba_u8(r, g, b, 255)
}

fn circle_path(cx: f32, cy: f32, r: f32) -> Path {
    let k = 0.552_284_8 * r;
    Path::new()
        .move_to([cx, cy - r])
        .cubic_to([cx + k, cy - r], [cx + r, cy - k], [cx + r, cy])
        .cubic_to([cx + r, cy + k], [cx + k, cy + r], [cx, cy + r])
        .cubic_to([cx - k, cy + r], [cx - r, cy + k], [cx - r, cy])
        .cubic_to([cx - r, cy - k], [cx - k, cy - r], [cx, cy - r])
}

/// Renders one row's multi-lane rail & commit node cell using vector shapes.
pub fn render_commit_graph_cell(
    graph: &GraphRowLayout,
    is_head: bool,
    row_height: f32,
    t: ForgeTokens,
) -> El {
    const LANE_STEP: f32 = 14.0;
    const LEFT_PAD: f32 = 12.0;
    let lanes = graph.max_lanes.clamp(1, 7);
    let width = (LEFT_PAD * 2.0 + ((lanes - 1) as f32) * LANE_STEP).max(52.0);
    let mid_y = row_height * 0.5;
    let stroke_w = 2.0;

    let mut shape = Shape::new();

    // Pass-through top half rails
    for &(l, col_idx) in &graph.incoming_lanes {
        if l >= 7 {
            continue;
        }
        let x = LEFT_PAD + (l as f32) * LANE_STEP;
        let path = Path::new().move_to([x, 0.0]).line_to([x, mid_y]);
        shape = shape.stroke_path(&path, stroke_w, LineCap::Butt, lane_color(col_idx));
    }

    // Pass-through bottom half rails (skip active node lane if Vertical segment draws it)
    for &(l, col_idx) in &graph.outgoing_lanes {
        if l >= 7 {
            continue;
        }
        let x = LEFT_PAD + (l as f32) * LANE_STEP;
        let path = Path::new().move_to([x, mid_y]).line_to([x, row_height]);
        shape = shape.stroke_path(&path, stroke_w, LineCap::Butt, lane_color(col_idx));
    }

    // Branch-in and merge-out curved connectors
    for seg in &graph.segments {
        if seg.from_lane >= 7 || seg.to_lane >= 7 {
            continue;
        }
        let x1 = LEFT_PAD + (seg.from_lane as f32) * LANE_STEP;
        let x2 = LEFT_PAD + (seg.to_lane as f32) * LANE_STEP;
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
                    .cubic_to([x1, mid_y + (row_height - mid_y) * 0.6], [x2, mid_y + (row_height - mid_y) * 0.4], [x2, row_height]);
                shape = shape.stroke_path(&path, stroke_w, LineCap::Round, col);
            }
        }
    }

    // Commit node circle
    let nx = LEFT_PAD + (graph.lane.min(6) as f32) * LANE_STEP;
    let node_col = lane_color(graph.color_index);
    let bg_col = Color::srgba_u8(
        (t.surface_elevated[0].clamp(0.0, 1.0) * 255.0) as u8,
        (t.surface_elevated[1].clamp(0.0, 1.0) * 255.0) as u8,
        (t.surface_elevated[2].clamp(0.0, 1.0) * 255.0) as u8,
        255,
    );
    let border_col = Color::srgba_u8(
        (t.border[0].clamp(0.0, 1.0) * 255.0) as u8,
        (t.border[1].clamp(0.0, 1.0) * 255.0) as u8,
        (t.border[2].clamp(0.0, 1.0) * 255.0) as u8,
        255,
    );

    if is_head {
        let outer = circle_path(nx, mid_y, 8.0);
        shape = shape.stroke_path(&outer, 2.0, LineCap::Round, node_col);
    }
    let dot_bg = circle_path(nx, mid_y, 5.5);
    shape = shape.fill_path(&dot_bg, bg_col);
    let dot_ring = circle_path(nx, mid_y, 5.0);
    shape = shape.stroke_path(&dot_ring, 2.0, LineCap::Round, if is_head { node_col } else { border_col });
    let dot_core = circle_path(nx, mid_y, 3.0);
    shape = shape.fill_path(&dot_core, node_col);

    el::canvas(shape)
        .w(width)
        .h(row_height)
}
