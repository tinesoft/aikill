//! Mouse hit-test registry: `design/README.md`'s "every row, card, agent and stat is clickable"
//! interaction, implemented the way the HTML prototype does it (a `reg(x, y, w, h, cb)` list
//! rebuilt every frame) — except in Rust the callback is data (a [`HitAction`]) rather than a
//! closure, since a per-frame `FnMut(&mut AppState)` would fight the borrow checker for no real
//! benefit here.
//!
//! Each view ticket (39 for Scanner, 40-43 for the rest) registers its own regions into the same
//! registry during its render pass; the event loop clears and rebuilds it every frame, then
//! resolves one click against whatever was registered on the frame just drawn.

use aikill_core::Kind;
use ratatui::layout::Rect;

/// What a click resolves to. New variants are added by later view tickets as their own regions
/// need them — kept flat rather than per-view enums so one registry/dispatch site handles every
/// view.
///
/// `Clone`, not `Copy`: [`HitAction::ScrubPathTree`] carries an `Rc` (Path tree's per-frame
/// row→leaf mapping), which every other variant's cheap `Copy` fields don't need.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HitAction {
    /// Select this row in the current view's flat list (Scanner's/Path tree's `list_index`).
    SelectListIndex(usize),
    /// Clicked a status-bar stat or the marked-share bar. `design/README.md` says these are
    /// "clickable (selects it)" but `AppState`'s State Management shape has no concept of a
    /// selected *stat* — there's nothing to select. Registered (so the region exists and is
    /// visually consistent with the spec) but intentionally inert; flagged in this ticket's
    /// resolution as a judgment call rather than silently dropped.
    StatusBarNoop,
    /// Path tree's `[A]` bulk-action button.
    MarkAllSafe,
    /// Path tree's `[C]`/`[S]` bulk-action buttons.
    MarkAllKind(Kind),
    /// Path tree's `[O]` bulk-action button.
    MarkAllOrphaned,
    /// Path tree's `[N]` bulk-action button.
    ClearMarks,
    /// Path tree's "+ add pattern `[k]`" row — opens `config.toml` in `$EDITOR`. Mouse-only: the
    /// keyboard `k` is already the global vim-style "move up" alias (see `path_tree.rs`'s note on
    /// why this doesn't rebind it).
    OpenKeepListEditor,
    /// Agent split's sidebar row — selects that agent (`AppState::select_agent_index`).
    SelectAgentIndex(usize),
    /// Agent split's Detail block "`[space] mark`" action hint.
    ToggleMarkSelected,
    /// Agent split's Detail block "`[d] delete`" action hint.
    OpenDeleteConfirm,
    /// Triage's card grid — selects that card (`AppState::select_card_index`), found-only unlike
    /// Agent split's [`HitAction::SelectAgentIndex`].
    SelectCardIndex(usize),
    /// A scrollbar arrow: nudge the current view's list-index selection one step (`-1` up, `1`
    /// down) via `AppState::move_selection`. Fires once on `Down` — no press-and-hold
    /// auto-repeat, per the mouse-scrollbar map's interaction spec.
    NudgeListIndex(isize),
    /// A scrollbar track/thumb: jumps the current view's list-index selection to the row under
    /// the cursor on a bare click, and keeps doing so on every subsequent `Drag` event the event
    /// loop feeds it while the button stays held (registered here, driven from `main.rs`'s
    /// transient drag state — this variant alone doesn't distinguish click from drag).
    ScrubListIndex(super::scroll::ScrollTrack),
    /// Path tree's track/thumb: like [`HitAction::ScrubListIndex`], but a tree row may be a `Dir`,
    /// which has no `list_index` of its own — carries the frame's row→leaf mapping (see
    /// [`super::path_tree::PathTreeTrack`]) so a `Dir`-row click still resolves to a real target.
    ScrubPathTree(super::path_tree::PathTreeTrack),
    /// Triage's card grid scrollbar arrow: nudges `card_index` by one grid row (`-1` up, `1`
    /// down), landing on that row's first card, via `AppState::nudge_card_row`. Its own variant
    /// rather than a reuse of [`HitAction::NudgeListIndex`] since the grid windows by row-of-cards
    /// against `card_index`, not `list_index`.
    NudgeCardRow(isize),
    /// Triage's card grid track/thumb: like [`HitAction::ScrubListIndex`], but resolves a row to
    /// the first card in it rather than a `list_index` (see [`super::triage::CardGridTrack`]).
    ScrubCardRow(super::triage::CardGridTrack),
    /// Agent split's sidebar scrollbar arrow: nudges `agent_index` by one step (`-1` up, `1`
    /// down) via `AppState::move_agent_selection` — the same transition `←`/`→` already drive on
    /// this view, since a sidebar row *is* an agent, unlike [`HitAction::NudgeCardRow`]'s
    /// grid-row grouping.
    NudgeAgentIndex(isize),
    /// Agent split's sidebar scrollbar track/thumb: like [`HitAction::ScrubListIndex`], but
    /// resolves a row straight to an `agent_index` via `AppState::select_agent_index` — no
    /// grid-row grouping needed (one agent per sidebar row), so a bare [`super::scroll::ScrollTrack`]
    /// is enough, unlike [`HitAction::ScrubCardRow`]'s `row_width`-carrying
    /// [`super::triage::CardGridTrack`].
    ScrubAgentIndex(super::scroll::ScrollTrack),
}

#[derive(Default)]
pub struct HitRegistry {
    regions: Vec<(Rect, HitAction)>,
}

impl HitRegistry {
    pub fn clear(&mut self) {
        self.regions.clear();
    }

    pub fn register(&mut self, rect: Rect, action: HitAction) {
        self.regions.push((rect, action));
    }

    /// Last-registered region wins on overlap (mirrors the prototype's registry, and matches
    /// draw order: later-drawn = on top).
    pub fn hit(&self, col: u16, row: u16) -> Option<HitAction> {
        self.regions
            .iter()
            .rev()
            .find(|(rect, _)| rect_contains(*rect, col, row))
            .map(|(_, action)| action.clone())
    }
}

fn rect_contains(rect: Rect, col: u16, row: u16) -> bool {
    col >= rect.x && col < rect.x + rect.width && row >= rect.y && row < rect.y + rect.height
}

#[cfg(test)]
mod tests {
    use super::{HitAction, HitRegistry};
    use ratatui::layout::Rect;

    fn rect(x: u16, y: u16, width: u16, height: u16) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn hit_returns_none_outside_any_registered_region() {
        let mut hit = HitRegistry::default();
        hit.register(rect(5, 5, 3, 3), HitAction::SelectListIndex(0));
        assert_eq!(hit.hit(0, 0), None);
        assert_eq!(
            hit.hit(8, 5),
            None,
            "one column past the region's right edge"
        );
        assert_eq!(hit.hit(5, 8), None, "one row past the region's bottom edge");
    }

    #[test]
    fn hit_matches_the_regions_full_inclusive_bounds() {
        let mut hit = HitRegistry::default();
        hit.register(rect(5, 5, 3, 3), HitAction::SelectListIndex(7));
        assert_eq!(
            hit.hit(5, 5),
            Some(HitAction::SelectListIndex(7)),
            "top-left corner"
        );
        assert_eq!(
            hit.hit(7, 7),
            Some(HitAction::SelectListIndex(7)),
            "bottom-right corner"
        );
    }

    #[test]
    fn hit_prefers_the_last_registered_region_on_overlap() {
        let mut hit = HitRegistry::default();
        hit.register(rect(0, 0, 10, 10), HitAction::SelectListIndex(1));
        hit.register(rect(2, 2, 4, 4), HitAction::SelectListIndex(2));
        assert_eq!(
            hit.hit(3, 3),
            Some(HitAction::SelectListIndex(2)),
            "the later, smaller region drawn on top wins"
        );
        assert_eq!(
            hit.hit(9, 9),
            Some(HitAction::SelectListIndex(1)),
            "outside the overlap, the earlier region still resolves"
        );
    }

    #[test]
    fn clear_removes_every_registered_region() {
        let mut hit = HitRegistry::default();
        hit.register(rect(0, 0, 5, 5), HitAction::SelectListIndex(1));
        hit.clear();
        assert_eq!(hit.hit(0, 0), None);
    }
}
