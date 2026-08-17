//! Path tree (view 3), per `design/README.md`'s "3. Path tree" section, against the chrome/
//! modal/hit-test/color mechanisms [Shared chrome + Splash + Scanner reference
//! screen](../../../.scratch/aikill/issues/39-ratatui-chrome-splash-scanner.md) established.
//!
//! `AppState` has no tree-specific state — this view builds a directory tree fresh every frame
//! from `visible_targets()`, the same source Scanner reads, and reuses its `list_index`
//! selection/marking mechanism unchanged (a leaf row's flat position in `visible_targets()`, not
//! its position in the tree). That means `↑`/`↓` still walk the current sort order, not the
//! visual tree order — a deliberate simplification matching this ticket's framing as "the most
//! mechanical repeat" of Scanner's pattern, not a new navigation model.

use std::collections::BTreeMap;
use std::path::Component;
use std::rc::Rc;

use aikill_core::{AgentId, Kind, OrphanStatus, Target};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::Span;
use ratatui::widgets::{Block, Paragraph, Wrap};
use ratatui::Frame;

use super::hittest::{HitAction, HitRegistry};
use super::RowBuilder;
use crate::app::AppState;
use crate::theme::{self, Palette};

pub fn key_hints(_state: &AppState) -> Vec<(String, String)> {
    vec![
        ("1-5".into(), "layout".into()),
        ("↑↓".into(), "move".into()),
        ("space".into(), "mark".into()),
        ("a".into(), "safe".into()),
        ("n".into(), "clear".into()),
        ("d".into(), "delete".into()),
        ("/".into(), "filter".into()),
        ("r".into(), "rescan".into()),
        ("t".into(), "theme".into()),
        ("T".into(), "accent".into()),
        ("?".into(), "help".into()),
        ("q".into(), "quit".into()),
    ]
}

// ---- tree building -----------------------------------------------------------------------

enum Node<'a> {
    Dir {
        name: String,
        size: u64,
        agent: Option<AgentId>,
        children: Vec<Node<'a>>,
    },
    Leaf {
        index: usize,
        target: &'a Target,
    },
}

#[derive(Default)]
struct Building<'a> {
    leaves: Vec<(usize, &'a Target)>,
    dirs: BTreeMap<String, Building<'a>>,
}

fn insert<'a>(node: &mut Building<'a>, components: &[String], index: usize, target: &'a Target) {
    if components.len() <= 1 {
        node.leaves.push((index, target));
        return;
    }
    let (head, rest) = components.split_first().expect("checked len > 1 above");
    insert(
        node.dirs.entry(head.clone()).or_default(),
        rest,
        index,
        target,
    );
}

/// Groups `visible` (already paired with its own index into `AppState::visible_targets()`, the
/// index `list_index`/marking/hit-testing all key off of) into a directory tree relative to
/// `home`, aggregating each directory's size from its descendants and inferring a single agent
/// chip only when every leaf underneath shares one agent (mixed subtrees show no chip — in
/// practice this rarely happens, since each agent's state lives under its own dot-directory).
fn build_tree<'a>(home: &std::path::Path, visible: &[(usize, &'a Target)]) -> Vec<Node<'a>> {
    let mut root = Building::default();
    for &(index, target) in visible {
        let relative = target
            .path
            .strip_prefix(home)
            .unwrap_or(target.path.as_path());
        let components: Vec<String> = relative
            .components()
            .filter_map(|c| match c {
                Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect();
        if components.is_empty() {
            continue;
        }
        insert(&mut root, &components, index, target);
    }
    finalize(root)
}

fn finalize<'a>(building: Building<'a>) -> Vec<Node<'a>> {
    let mut nodes: Vec<Node<'a>> = Vec::new();

    for (index, target) in building.leaves {
        nodes.push(Node::Leaf { index, target });
    }
    for (name, child) in building.dirs {
        let children = finalize(child);
        let mut size = 0u64;
        let mut agent: Option<AgentId> = None;
        let mut mixed = false;
        for node in &children {
            let (node_size, node_agent) = match node {
                Node::Leaf { target, .. } => (target.size_bytes, Some(target.agent)),
                Node::Dir { size, agent, .. } => (*size, *agent),
            };
            size += node_size;
            if !mixed {
                match (agent, node_agent) {
                    (_, None) => mixed = true,
                    (None, Some(a)) => agent = Some(a),
                    (Some(a), Some(b)) if a == b => {}
                    _ => mixed = true,
                }
            }
        }
        nodes.push(Node::Dir {
            name,
            size,
            agent: if mixed { None } else { agent },
            children,
        });
    }

    nodes.sort_by(|a, b| {
        let rank = |n: &Node| matches!(n, Node::Leaf { .. }) as u8;
        let name_of = |n: &Node| match n {
            Node::Dir { name, .. } => name.clone(),
            Node::Leaf { target, .. } => target
                .path
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default(),
        };
        rank(a)
            .cmp(&rank(b))
            .then_with(|| name_of(a).cmp(&name_of(b)))
    });
    nodes
}

enum Row<'a> {
    Dir {
        name: String,
        size: u64,
        agent: Option<AgentId>,
    },
    Leaf {
        index: usize,
        target: &'a Target,
    },
}

fn flatten<'a>(nodes: &'a [Node<'a>], depth: usize, out: &mut Vec<(usize, Row<'a>)>) {
    for node in nodes {
        match node {
            Node::Dir {
                name,
                size,
                agent,
                children,
            } => {
                out.push((
                    depth,
                    Row::Dir {
                        name: name.clone(),
                        size: *size,
                        agent: *agent,
                    },
                ));
                flatten(children, depth + 1, out);
            }
            Node::Leaf { index, target } => {
                out.push((
                    depth,
                    Row::Leaf {
                        index: *index,
                        target,
                    },
                ));
            }
        }
    }
}

/// The `list_index` a click/drag landing on tree row `i` should select, for every row in a
/// frame's flattened tree: a `Leaf` row's own index, or — since `list_index` can't point at a
/// directory — its first descendant leaf's. [`flatten`] always emits a `Dir`'s children
/// immediately after it, so "first descendant leaf" is just "the next row's own answer", which
/// lets this fill right-to-left in one pass and always terminate in a real leaf (every `Dir` has
/// at least one, per [`finalize`]).
fn row_to_leaf_mapping(rows: &[(usize, Row)]) -> Vec<usize> {
    let mut out = vec![0usize; rows.len()];
    for i in (0..rows.len()).rev() {
        out[i] = match &rows[i].1 {
            Row::Leaf { index, .. } => *index,
            Row::Dir { .. } => out.get(i + 1).copied().unwrap_or(0),
        };
    }
    out
}

/// A Path tree track/thumb hit region: the shared scrollbar geometry plus this frame's
/// row→`list_index` mapping ([`row_to_leaf_mapping`]), captured so a drag can keep resolving rows
/// without re-walking the tree on every event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathTreeTrack {
    pub scroll: super::scroll::ScrollTrack,
    pub row_to_leaf: Rc<[usize]>,
}

impl PathTreeTrack {
    /// The `list_index` for the absolute row (within the full, not just visible, tree) that
    /// `row` — a raw terminal row, already known to fall in or near this track — maps to.
    pub fn list_index_for_row(&self, row: u16) -> usize {
        let row_pos = super::scroll::row_to_index(
            self.scroll.row_in_track(row),
            self.scroll.track.height,
            self.scroll.total,
        );
        self.row_to_leaf.get(row_pos).copied().unwrap_or(0)
    }
}

fn register_tree_hits(
    hit: &mut HitRegistry,
    area: Rect,
    rows: &[(usize, Row)],
    total: usize,
    capacity: usize,
) {
    let Some((up, down, track)) = super::scroll::hit_regions(area, total, capacity) else {
        return;
    };
    hit.register(up, HitAction::NudgeListIndex(-1));
    hit.register(down, HitAction::NudgeListIndex(1));
    hit.register(
        track,
        HitAction::ScrubPathTree(PathTreeTrack {
            scroll: super::scroll::ScrollTrack { track, total },
            row_to_leaf: row_to_leaf_mapping(rows).into(),
        }),
    );
}

fn clip(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max {
        return text.to_string();
    }
    let tail: String = chars[chars.len() - (max - 1)..].iter().collect();
    format!("…{tail}")
}

// ---- rendering ----------------------------------------------------------------------------

pub fn draw(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    palette: &Palette,
    truecolor: bool,
    hit: &mut HitRegistry,
) {
    let cols = Layout::new(
        Direction::Horizontal,
        [
            Constraint::Percentage(62),
            Constraint::Length(1),
            Constraint::Percentage(38),
        ],
    )
    .split(area);

    draw_filesystem_block(frame, cols[0], state, palette, truecolor, hit);

    let right_rows = Layout::new(
        Direction::Vertical,
        [Constraint::Length(14), Constraint::Min(0)],
    )
    .split(cols[2]);
    draw_bulk_actions(frame, right_rows[0], state, palette, hit);
    draw_protected(frame, right_rows[1], state, palette, hit);
}

fn draw_filesystem_block(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    palette: &Palette,
    truecolor: bool,
    hit: &mut HitRegistry,
) {
    let visible = state.visible_targets();
    let indexed: Vec<(usize, &Target)> = visible.iter().enumerate().map(|(i, t)| (i, *t)).collect();
    let tree = build_tree(state.home(), &indexed);
    let mut rows = Vec::new();
    flatten(&tree, 0, &mut rows);

    let roots = state.config.project_scan_roots.len();
    let title = format!(
        " Filesystem · {} ({roots} roots, {} targets) ",
        crate::display_home(state.home()),
        visible.len()
    );
    let block = Block::bordered()
        .title(Span::styled(
            title,
            Style::new().fg(palette.accent).add_modifier(Modifier::BOLD),
        ))
        .border_style(Style::new().fg(palette.border));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height < 2 {
        return;
    }
    let inner = Rect {
        y: inner.y + 1,
        height: inner.height - 1,
        ..inner
    };

    let total = rows.len();
    let capacity = inner.height as usize;
    let selected_pos = rows
        .iter()
        .position(|(_, row)| matches!(row, Row::Leaf { index, .. } if *index == state.selection.list_index))
        .unwrap_or(0);
    let offset = super::scroll::window_offset(selected_pos, total, capacity);
    let scrolls = total > capacity;
    let row_width = if scrolls {
        inner.width.saturating_sub(1)
    } else {
        inner.width
    };
    let count = capacity.min(total.saturating_sub(offset));
    for (row_i, (depth, row)) in rows.iter().skip(offset).take(count).enumerate() {
        let row_area = Rect {
            x: inner.x,
            y: inner.y + row_i as u16,
            width: row_width,
            height: 1,
        };
        let indent = depth * 3;
        let mut builder = RowBuilder::new();
        builder.pad_to(indent);

        match row {
            Row::Dir { name, size, agent } => {
                builder.push("▾ ", Style::new().fg(palette.faint));
                builder.push(
                    name.clone(),
                    Style::new().fg(palette.fg).add_modifier(Modifier::BOLD),
                );
                if let Some(agent) = agent {
                    builder.push(" ", Style::new());
                    let (fg, bg) = theme::agent_chip(*agent, state.config.ui.theme, truecolor);
                    builder.push(
                        format!(" {} ", agent.as_str()),
                        Style::new().fg(fg).bg(bg).add_modifier(Modifier::BOLD),
                    );
                }
                let size_text = crate::format_bytes(*size);
                let target_col = (row_width as usize).saturating_sub(size_text.chars().count());
                builder.pad_to(target_col);
                builder.push(size_text, Style::new().fg(palette.dim));
                frame.render_widget(Paragraph::new(builder.line()), row_area);
            }
            Row::Leaf { index, target } => {
                let selected = *index == state.selection.list_index;
                let marked = state.marked.contains(&target.id);
                builder.push("├─ ", Style::new().fg(palette.border));
                let checkbox_style = if marked {
                    Style::new().fg(palette.bad).add_modifier(Modifier::BOLD)
                } else {
                    Style::new().fg(palette.faint)
                };
                builder.push(if marked { "[✓] " } else { "[ ] " }, checkbox_style);
                builder.push(
                    format!("{} ", theme::kind_glyph(target.kind)),
                    Style::new().fg(palette.dim),
                );

                let name = target
                    .path
                    .file_name()
                    .map(|f| f.to_string_lossy().into_owned())
                    .unwrap_or_else(|| target.path.display().to_string());
                let name_style = if marked {
                    Style::new().fg(palette.bad)
                } else if selected {
                    Style::new().fg(palette.sel_fg).add_modifier(Modifier::BOLD)
                } else {
                    Style::new().fg(palette.fg)
                };
                let name_budget = (row_width as usize)
                    .saturating_sub(builder_len(&builder))
                    .saturating_sub(24);
                builder.push(clip(&name, name_budget.max(4)), name_style);

                let now = std::time::SystemTime::now();
                let age = crate::format_age(target.last_used, now);
                let size = crate::format_bytes(target.size_bytes);
                let risk_glyph = theme::risk_glyph(target.risk);
                let cluster = format!("{age}  {size} {risk_glyph}");
                let target_col = (row_width as usize).saturating_sub(cluster.chars().count());
                builder.pad_to(target_col);
                builder.push(age, Style::new().fg(palette.dim));
                builder.push("  ", Style::new());
                builder.push(
                    size,
                    Style::new().fg(palette.fg).add_modifier(Modifier::BOLD),
                );
                builder.push(" ", Style::new());
                builder.push(
                    risk_glyph.to_string(),
                    Style::new().fg(palette.risk_color(target.risk)),
                );

                let bg = if selected { palette.sel } else { palette.bg };
                frame.render_widget(
                    Paragraph::new(builder.line()).style(Style::new().bg(bg)),
                    row_area,
                );
                hit.register(row_area, HitAction::SelectListIndex(*index));
            }
        }
    }

    if scrolls {
        super::scroll::draw_scrollbar(frame, inner, offset, total, capacity, palette);
        register_tree_hits(hit, inner, &rows, total, capacity);
    }
}

/// A `RowBuilder` doesn't expose its running column count, but the leaf row needs to know how
/// much width is already spent before it can budget what's left for the filename — cheap enough
/// to just re-render the line to a plain string and count it rather than plumb a getter through.
fn builder_len(builder: &RowBuilder) -> usize {
    builder.width()
}

struct BulkAction {
    key: &'static str,
    label: &'static str,
    summary: Option<(usize, u64)>,
    action: HitAction,
}

impl BulkAction {
    fn new(
        key: &'static str,
        label: &'static str,
        summary: Option<(usize, u64)>,
        action: HitAction,
    ) -> Self {
        BulkAction {
            key,
            label,
            summary,
            action,
        }
    }
}

fn draw_bulk_actions(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    palette: &Palette,
    hit: &mut HitRegistry,
) {
    let block = Block::bordered()
        .title(Span::styled(" Bulk actions ", Style::new().fg(palette.fg)))
        .border_style(Style::new().fg(palette.border));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height < 2 {
        return;
    }
    let inner = Rect {
        y: inner.y + 1,
        height: inner.height - 1,
        ..inner
    };

    let visible = state.visible_targets();
    let safe = summarize(&visible, |t| t.risk == aikill_core::Risk::Safe);
    let caches = summarize(&visible, |t| t.kind == Kind::Cache);
    let sessions = summarize(&visible, |t| t.kind == Kind::Sessions);
    let orphans = summarize(&visible, |t| {
        matches!(t.orphaned, OrphanStatus::Orphaned { .. })
    });

    let actions = [
        BulkAction::new(
            "A",
            "mark everything tagged ● safe",
            Some(safe),
            HitAction::MarkAllSafe,
        ),
        BulkAction::new(
            "C",
            "mark caches & indexes only",
            Some(caches),
            HitAction::MarkAllKind(Kind::Cache),
        ),
        BulkAction::new(
            "S",
            "mark session transcripts",
            Some(sessions),
            HitAction::MarkAllKind(Kind::Sessions),
        ),
        BulkAction::new(
            "O",
            "mark orphans (repo gone)",
            Some(orphans),
            HitAction::MarkAllOrphaned,
        ),
        BulkAction::new("N", "clear all marks", None, HitAction::ClearMarks),
    ];

    let mut y = inner.y;
    for BulkAction {
        key,
        label,
        summary,
        action,
    } in actions
    {
        if y >= inner.y + inner.height {
            break;
        }
        let label_area = Rect {
            x: inner.x,
            y,
            width: inner.width,
            height: 1,
        };
        let mut row = RowBuilder::new();
        row.push(
            format!("[{key}] "),
            Style::new().fg(palette.accent).add_modifier(Modifier::BOLD),
        );
        row.push(label, Style::new().fg(palette.fg));
        frame.render_widget(Paragraph::new(row.line()), label_area);
        hit.register(label_area, action.clone());
        y += 1;

        if y >= inner.y + inner.height {
            break;
        }
        let sub_area = Rect {
            x: inner.x,
            y,
            width: inner.width,
            height: 1,
        };
        if let Some((count, size)) = summary {
            let sub_text = format!("  {count} paths · {}", crate::format_bytes(size));
            frame.render_widget(
                Paragraph::new(Span::styled(sub_text, Style::new().fg(palette.dim))),
                sub_area,
            );
            hit.register(sub_area, action);
        }
        y += 1;
    }
}

fn summarize(visible: &[&Target], pred: impl Fn(&Target) -> bool) -> (usize, u64) {
    let matching: Vec<&&Target> = visible.iter().filter(|t| pred(t)).collect();
    let count = matching.len();
    let size = matching.iter().map(|t| t.size_bytes).sum();
    (count, size)
}

fn draw_protected(
    frame: &mut Frame,
    area: Rect,
    state: &AppState,
    palette: &Palette,
    hit: &mut HitRegistry,
) {
    let block = Block::bordered()
        .title(Span::styled(" Protected ", Style::new().fg(palette.fg)))
        .border_style(Style::new().fg(palette.border));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 2 {
        return;
    }
    let inner = Rect {
        y: inner.y + 1,
        height: inner.height - 1,
        ..inner
    };

    let explain_area = Rect {
        x: inner.x,
        y: inner.y,
        width: inner.width,
        height: 2.min(inner.height),
    };
    frame.render_widget(
        Paragraph::new(Span::styled(
            "aikill never touches paths matching your keep-list.",
            Style::new().fg(palette.dim),
        ))
        .wrap(Wrap { trim: true }),
        explain_area,
    );

    // `+ add pattern` has no keyboard fallback (`k` is already the global move-up alias), so it's
    // the only way to reach `$EDITOR` here — always reserve its row rather than let a long
    // keep-list silently truncate it away, which would leave no way to add a pattern at all.
    let available_rows = (inner.height - explain_area.height) as usize;
    let total_patterns = state.config.keep_list.len();
    let fits_with_footer = total_patterns <= available_rows.saturating_sub(1);
    let footer_rows = if fits_with_footer { 1 } else { 2 };
    let patterns_shown = available_rows.saturating_sub(footer_rows);

    let mut y = inner.y + explain_area.height;
    for pattern in state.config.keep_list.iter().take(patterns_shown) {
        let row_area = Rect {
            x: inner.x,
            y,
            width: inner.width,
            height: 1,
        };
        let mut row = RowBuilder::new();
        row.push("★ ", Style::new().fg(palette.info));
        row.push(pattern.clone(), Style::new().fg(palette.info));
        frame.render_widget(Paragraph::new(row.line()), row_area);
        y += 1;
    }

    if !fits_with_footer && y < inner.y + inner.height {
        let hidden = total_patterns - patterns_shown;
        let row_area = Rect {
            x: inner.x,
            y,
            width: inner.width,
            height: 1,
        };
        let mut row = RowBuilder::new();
        row.pad_to(1);
        row.push(format!("+ {hidden} more"), Style::new().fg(palette.faint));
        frame.render_widget(Paragraph::new(row.line()), row_area);
        y += 1;
    }

    if y < inner.y + inner.height {
        let row_area = Rect {
            x: inner.x,
            y,
            width: inner.width,
            height: 1,
        };
        let mut row = RowBuilder::new();
        row.push("+ add pattern  ", Style::new().fg(palette.faint));
        // `[k]` isn't wired to a keypress — lowercase `k` is already the global vim-style
        // "move up" alias, and the mock's own `onKey` handler binds `k` to movement even on this
        // view, never to opening an editor (confirmed by reading `Aikill.dc.html`'s source: the
        // `[k]` copy here is decorative, like Scanner's `[b]` tar-backup hint). The underlying
        // feature *is* real, though (Config schema decided it, and this ticket's own note asks
        // for it to be wired) — reachable by click instead, which has no such conflict.
        row.push(
            "[k]",
            Style::new().fg(palette.accent).add_modifier(Modifier::BOLD),
        );
        frame.render_widget(Paragraph::new(row.line()), row_area);
        hit.register(row_area, HitAction::OpenKeepListEditor);
    }
}

#[cfg(test)]
mod tests {
    use super::{row_to_leaf_mapping, PathTreeTrack, Row};
    use aikill_core::{AgentId, Kind, OrphanStatus, Risk, Target};
    use ratatui::layout::Rect;
    use std::path::PathBuf;
    use std::time::SystemTime;

    fn target(name: &str) -> Target {
        Target::new(
            AgentId::Claude,
            PathBuf::from(format!("/home/dev/.claude/{name}")),
            Kind::Cache,
            1_000,
            1,
            SystemTime::now(),
            Risk::Safe,
            OrphanStatus::NotApplicable,
            "scratch",
        )
    }

    fn leaf(index: usize, target: &Target) -> (usize, Row<'_>) {
        (0, Row::Leaf { index, target })
    }

    fn dir(name: &str) -> (usize, Row<'static>) {
        (
            0,
            Row::Dir {
                name: name.to_string(),
                size: 0,
                agent: None,
            },
        )
    }

    #[test]
    fn row_to_leaf_is_the_identity_for_an_all_leaf_tree() {
        let a = target("a");
        let b = target("b");
        let rows = vec![leaf(0, &a), leaf(1, &b)];
        assert_eq!(row_to_leaf_mapping(&rows), vec![0, 1]);
    }

    #[test]
    fn row_to_leaf_maps_a_dir_row_to_its_first_descendant_leaf() {
        // sub/ (dir) -> a (leaf, index 3) -> b (leaf, index 7)
        let a = target("a");
        let b = target("b");
        let rows = vec![dir("sub"), leaf(3, &a), leaf(7, &b)];
        assert_eq!(row_to_leaf_mapping(&rows), vec![3, 3, 7]);
    }

    #[test]
    fn row_to_leaf_walks_through_nested_empty_looking_dirs_to_the_first_real_leaf() {
        // outer/ -> inner/ -> only-leaf (index 5)
        let only = target("only-leaf");
        let rows = vec![dir("outer"), dir("inner"), leaf(5, &only)];
        assert_eq!(row_to_leaf_mapping(&rows), vec![5, 5, 5]);
    }

    #[test]
    fn row_to_leaf_gives_each_dir_its_own_first_descendant_when_siblings_follow() {
        // first/ -> a (index 1); second/ -> b (index 4)
        let a = target("a");
        let b = target("b");
        let rows = vec![dir("first"), leaf(1, &a), dir("second"), leaf(4, &b)];
        assert_eq!(row_to_leaf_mapping(&rows), vec![1, 1, 4, 4]);
    }

    #[test]
    fn list_index_for_row_resolves_through_the_track_and_the_leaf_mapping() {
        let a = target("a");
        let b = target("b");
        // 4-row track: dir, leaf(2), dir, leaf(9) — click the second dir row.
        let rows = vec![dir("first"), leaf(2, &a), dir("second"), leaf(9, &b)];
        let track = super::super::scroll::ScrollTrack {
            track: Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 4,
            },
            total: rows.len(),
        };
        let path_track = PathTreeTrack {
            scroll: track,
            row_to_leaf: row_to_leaf_mapping(&rows).into(),
        };
        // Row 2 (0-indexed) is the "second" dir; its first descendant leaf is index 9.
        assert_eq!(path_track.list_index_for_row(2), 9);
    }
}
