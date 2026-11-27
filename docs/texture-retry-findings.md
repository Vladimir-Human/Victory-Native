# Texture retry and the return of glossy skin

Static comparison of 02c5bd7 and the combined #72/#125 branch. This review
does not assign the visual regression to either patch without a matched run.

| Native PR | Changes | Source of texture bytes |
|---|---|---|
| #72 (ad8f14d) | Removes an old pressure hold when the same descriptor generation gets a new recheck, partial upload deadline, or retry. | It does not recreate a texture or alter bytes. It changes when the queue checks a texture, so the timing of an existing race can change. |
| #125 (5638dd5) | Retries a refused host allocation after 500 ms, keeps the pick due and invalidates the cached null SRV. | A successful retry creates a new host allocation. It restores neither its prior contents nor any missed GPU writes. Normal sampled textures then stage from title memory. |
| #176 (c5d9d0f on main) | Prunes dead shadow IDs from the up-copy check's diagnostic KNOWN map. | The map is diagnostic metadata. It neither owns nor evicts textures and does not move GPU or title bytes. |

## Reconstructible resources

Idle eviction in resource.rs (let_go_idle) excludes textures marked
host-written, checks both host reference counts and clears staging while
holding the resource's host-copy lock. Staging in texture.rs is keyed by
host serial and mip range. A new allocation therefore gets a fresh staging
entry from texture_memory and the console layout, rather than reading the
old host texture. The upload can only reconstruct bytes that are mapped
and current in title memory. Host-written textures deliberately bypass
upload_from. The existing list.rs comments identify a partial baked
texture copied by the title GPU as one way facial detail is populated.

## A concrete write-loss path to check

If host_resource(dst) fails in list.rs::copy_texture_region, the code
attempts the texture-to-buffer readback path and returns. A texture
destination that failed allocation does not get its original copy queued
for retry. If allocation later succeeds with #125, the new SRV can be
bound even though that earlier GPU copy never ran. Likewise a render
target, depth texture or UAV is classified as host-owned by draw.rs and
does not get an upload from title memory. A later successful allocation
does not reconstruct commands that were skipped while the output was
absent. The added test injects an allocation failure and checks that the
host texture can be made later. It does not issue a write during the
failure or check the eventual texels.

A DirectStorage write has a different path. The destination is title
memory. The HLE prepares direct writes with kernel_will_write and
write_physical handles page-list destinations. Neither #72 nor #125
changes that path. If the retry races a remap, the upload may read the
currently mapped bytes or stage only the held mips. A stale landing or
missed refresh remains possible independently of these patches. #347's
earlier problem was missed sibling invalidation, which is distinct from
silently skipping a GPU producer.

## Evidence to correlate in the coordinator runs

Compare main, main plus #72 alone, and main plus #125 alone at the same
shot, using the combined run as an interaction check. Around the first
glossy frame, correlate allocation refusal and retry with the affected SRV:
title resource/VA, descriptor generation, host serial, format, first mip,
mapped page count and upload fence. Identify its last producer and whether
it was a DirectStorage completion, a copy, or a render/UAV write. For a GPU
copy, check the destination's allocation status at recording and whether
the copy landed on the same serial the draw sampled. A new allocation
without the producing write is evidence of missing content, even if the
slot now binds successfully. A clean run without refusals on the affected
resources would weaken the #125 write-loss hypothesis.

No build or runtime validation was performed in this review.
