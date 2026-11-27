# Black Texture Tiles Under VRAM Pressure and Partial Mapping

## Evidence (`abA.err` vs `abB.err`, base `dfd3446`)

- Both runs enter `!room` during heavy streaming (`abA`: 159 `full_passes`, 6,500 re-uploads of already-made textures, queue spike `28,819` slots / `11,035` due; `abB`: 190 `full_passes`, 5,500 re-uploads).
- `abA` unmakes **77** slots to NULL via `texture_slot_gone` (`STALE[4]`, +26 during the streaming peak) versus **56** in `abB` (+37%).
- `abA` records **199** partial uploads (`mapped < len`), **1,849** skips at `mapped <= prev`, and **18** slots remaining in partial state during the scene.

## Coupled Root Causes

1. **Unmade slot refused under `!room` (`descriptor/host.rs`, `draw.rs`)**: after `AWAY_MS = 3000 ms` unmapped, `texture_slot_gone` calls `unmake(index)` (NULL view, clears `made`/`kept`). When the memory returns under `!room`, `texture_slot_made_from` is `false` even when `placed_known` / `host_resource` still holds a live host copy, so the slot is refused (`texture_slot_held`) despite needing 0 bytes of new VRAM. Meanwhile, waiting 3 s to unmake unmapped slots delays `let_go_idle` from reclaiming VRAM.
2. **Scalar byte-count check for partial uploads (`draw.rs`)**: `mapped <= host.texture_slot_mapped(index)` skips re-uploading when the title unmaps one 64 KiB page and maps another 64 KiB page at the same (or smaller) total byte count, leaving newly mapped rectangular blocks filled with zeros (black).

## Fix (`fix/black-tiles-pressure-mapping`)

1. **Zero-VRAM re-mirror under `!room` (`draw.rs`)**: allow a slot through `!room` when `placed_known` / `host_resource` already has a live host copy.
2. **Immediate purge under `!room` pressure (`descriptor/host.rs`, `draw.rs`)**: pass `pressured = !room` to `texture_slot_gone` so `away_wait_ms` drops to `0` under VRAM pressure (keeping the 3 s grace window while the card has room).
3. **64-bit mapping fingerprint (`inplace.rs`, `texture.rs`, `descriptor/host.rs`, `draw.rs`)**: `mapped_state` pairs `mapped_bytes` with an FNV-1a fingerprint of coalesced mapped sub-ranges so any 64 KiB page swap triggers a re-upload.

## Verification

- `cargo clippy --locked -p victory-gpu --lib --tests -- -D warnings`: pass.
- `cargo clippy --locked -p victory-gpu --lib --tests --features diagnostics -- -D warnings`: pass.
- CPU unit tests (`away_wait_drops_to_zero_under_vram_pressure`, `partial_mapping_fingerprint_tracks_page_swaps_and_resets_on_change`, `mapped_state_distinguishes_swapped_pages_of_same_size`): 3/3 pass.
- Pending: AMD RX 7800 XT in-game A/B run (scheduled with coordinator).
