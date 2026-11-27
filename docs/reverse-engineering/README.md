# Targeted engine investigation

Scope is build 1.0.2.1. Record addresses as RVAs relative to the executable
image base. Keep the binary, Ghidra project and all decompiler output in
the local analysis directory. This document contains only observations,
links to Victory code and questions to test.

## Streaming and descriptor publication

The first anchors are XMemMapPhysicalPages and XMemMapPhysicalPagesScatter
in victory-hle/src/modules/xmem.rs:1237 and :1304. The HLE serializes host
remapping through title_memory_remapping, registers the new view with
title_memory_view, and separately reports remapped ranges. The title-side
order relative to descriptor publication remains to be established.
Follow import or export thunks to callers, identify the request and
completion paths, and correlate the descriptor write site with the
same resource identity. Membership in a mapped range alone gives no
evidence that its IO and decode have completed.

Victory's title_memory_view (victory-gpu/src/inplace.rs:340) and texture
refresh (victory-gpu/src/texture.rs:1242) are the other ends of this trace.
The run notes on f6c73df supersede the initial #125 attribution. The
porcelain symptom occurred with neither #72 nor #125 present, and
blocking texture reads through remap correlated with a clean result.
The old-mapping hypothesis was tested in old0a. All 5,890 one-shot reads
matched the bytes after the remap. NO_WAIT still correlates with the
artifact (4/5 versus 0/3). Follow the producer and fence before the bake.
The next hypothesis is a first read before queued work fills the source.
Establish separately the order of map, decompression completion,
descriptor publication and first sample, including changes of mip range.

## Follow-up targets

1. Find submitters for the four bake pixel shader IDs listed in
   victory-gpu/src/draw.rs:224. Trace bound input textures and the copy
   that publishes the baked output.
2. Trace writes and fences for culling output consumed by indirect
   execution. Identify argument resource, queue and ordering boundary
   before comparing with the port 1 candidate.

These are investigation anchors from Victory source and run notes.
Import table RVAs below are verified. Engine caller RVAs and structures remain open.

## Local setup

A Temurin JDK 21 was already installed. WinGet did not return a Ghidra
package. The official Ghidra 12.1.4 release supports JDK 21 and its archive
was verified against the published SHA-256. The project and analysis
scratch directory are outside this repository.

## Verified import anchors

Read directly from the PE32+ import directory in build 1.0.2.1. Preferred
image base is 0x140000000 and the import directory starts at +0x6791ab4.
These are IAT slots, not callers.

| Import | IAT RVA |
|---|---|
| XMemMapPhysicalPages | +0x6793a40 |
| XMemMapPhysicalPagesScatter | +0x6793a48 |
| XMemVirtualAlloc | +0x6793a58 |
| VirtualFree | +0x6793a70 |
| DStorageGetFactory | +0x6793fb8 |

Correlate callers of the mapping imports with DirectStorage request
construction or GPU copy/decode command recording. Trace the associated
completion token and wait through to the descriptor published for each
bake input. The presence of a DirectStorage import does not identify the
producer of any particular texture.
