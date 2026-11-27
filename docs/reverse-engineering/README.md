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
The candidate is the one-shot staging path accepting an intermediate
mapping. Establish separately the order of map, decompression completion,
descriptor publication and first sample, including changes of mip range.

## Follow-up targets

1. Find submitters for the four bake pixel shader IDs listed in
   victory-gpu/src/draw.rs:224. Trace bound input textures and the copy
   that publishes the baked output.
2. Trace writes and fences for culling output consumed by indirect
   execution. Identify argument resource, queue and ordering boundary
   before comparing with the port 1 candidate.

These are investigation anchors from Victory source and run notes.
No new engine RVAs or structures have been verified yet.

## Local setup

A Temurin JDK 21 was already installed. WinGet did not return a Ghidra
package. The official Ghidra 12.1.4 release supports JDK 21 and its archive
was verified against the published SHA-256. The project and analysis
scratch directory are outside this repository.
