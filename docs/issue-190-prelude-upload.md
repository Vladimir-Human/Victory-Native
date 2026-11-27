# Issue #190: Prelude Texture Upload Synchronization

## Root Cause

`texture::upload_from` previously decided whether to record `CopyTextureRegion` at command-list record time (`staging.uploaded && !staging.dirty`), while `staging.refresh()` only ran later at submission time. On multi-buffered video rings (e.g. 3-buffer Bink intro video), a repeated/held frame cleared `dirty = false`, causing the next ring cycle to skip `CopyTextureRegion` and display a 3-frame-old picture (backward/forward jumps at 30 FPS), and racing under `VICTORY_JOIN_PARTS` / `VICTORY_THIN`.

## Fix (`fix/issue-190-prelude-upload`)

Cleanly adapted from upstream commit `5d6bd841` (author `beloooo <belobug69@gmail.com>`, credit preserved) onto `native/main` (`0f39c6a`):

- Moves `CopyTextureRegion` (plus `texstore` prefill, pool aliasing barrier, and `COPY_DEST` transitions) into `HostList::prelude()` after `batch.refresh_textures()` completes at submission time.
- Uses `claim_upload` (`AcqRel` swap on `uploaded`/`dirty`, paired with `Release` in `Staging::detile`) so every changed texture uploads on the exact same submission (0 frames late) with zero redundant copies on unchanged frames.
- Flushes pending `batch.refresh_textures()` before mid-list `Step::Copy` / `Step::Placed` / `Step::Run` title writes.
- Deliberately **omits** the unrelated `bvh_rt_on`/`over_cap` hunk in `resource.rs` and keeps `host/panel.rs` separate.

## Verification

- Pure-CPU unit tests (`prelude_upload_tests`) and `cargo clippy -D warnings` (default + `diagnostics`): pending lift of `gpu.lock`.
- In-game RX 7800 XT A/B run (intro video #190, mangroves flicker, LOD/texture stability, CPU/GPU/RAM/VRAM): queued in `reports/run-requests.md`.
