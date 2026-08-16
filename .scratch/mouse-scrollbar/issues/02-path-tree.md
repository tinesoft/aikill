Type: task
Status: open
Blocked by: 01

## Question

Apply [the shared mechanism + Scanner reference](01-shared-mechanism-scanner-reference.md)'s
pattern to Path tree's Filesystem block (`ui/path_tree.rs`).

Same row→index mapping shape as Scanner (a flat row viewport), but Path tree's rendered rows mix
`Dir` and `Leaf` entries, and `list_index` is keyed to a leaf's position in `visible_targets()`,
not its row position in the rendered (flattened) tree — mirrors the `selected_pos` lookup already
added to `draw_filesystem_block` this session (`rows.iter().position(...)` matching the selected
leaf). A drag/click landing on a `Dir` row (not a `Leaf`) needs a rule, since `list_index` can't
point at a directory: decide during this ticket (nearest leaf below, nearest leaf above, or first
descendant leaf are all reasonable — pick one, document the call in the resolution) rather than
treating it as open fog.

Verify end-to-end the same way [the reference ticket](01-shared-mechanism-scanner-reference.md)
did: arrow click, bare track click, a full drag sequence, and wheel scroll — against a target set
with enough nested depth to exercise both `Dir` and `Leaf` rows in the drag path.
