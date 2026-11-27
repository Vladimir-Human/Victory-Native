# Batch status

See `TESTING.md` for the method. Baseline and batches are filled in as they are made.

## Baseline

| Main commit | Contents | Runs (spread) |
|---|---|---|
| pending | main + reintegrated work + validated `MERGE` | pending |

## Proposed batches

Static planning base is `88bd037`. Execution base stays pending until the validated MERGE lot lands and three identical T3 controls establish the spread. Run T0 on the actual base before each batch or half. All tiers are pending. Rows with OR are separate comparison arms. Small batches isolate risk or require distinct hardware.

| Batch | Native PRs | Target scene | Constraints |
|---|---|---|---|
| batch/compile-1 | 33, 62, 63 | Warm + intro video | Keep build-profile comparison separate inside T0; #189 first |
| batch/compile-recovery-1 | 45 OR 132 | Boat cutscene, cold cache | Separate contender runs; compare Native #48 |
| batch/descriptors-1 | 10, 15, 41, 158 | Boat cutscene ? Mangroves | #10 conflict; record slot misses and retained descriptors |
| batch/descriptors-2 | 11 OR 191, then 12 | Town ? Mangroves | Compare allocators independently before fence reclamation |
| batch/coherence-1 | 22, 35, 151 | Boat cutscene ? Town | Separate overlap/readback checks at T0; #35 conflict |
| batch/coherence-2 | 133, 134 | Boat cutscene ? Mangroves | Run each alone before joint run; reconcile alias changes and port 7 |
| batch/shader-1 | 39, 52, 55, 60 | Prison ? Boat cutscene | Validate #60 prerequisite and isolate overlapping lane analyses |
| batch/memory-1 | 96, 115, 170 | Town | Constrained commit/RAM; compare both #170 modes independently |
| batch/memory-pressure-1 | 17 OR 58 OR 81 OR 160 | Town ? Mangroves | Competing policies; add #188 only after isolated measurements |
| batch/memory-pressure-2 | 29 OR 77 OR 78, then 135 | Town ? Boat cutscene | Split bundles and compare eviction policies before refresh deltas |
| batch/rt-1 | 144 | Mangroves ? Sailing | AMD RT units; compare against emulated path with identical imagery |
| batch/hardware-wave32-1 | 7, 8, 9, 18, 27, 34 | Boat cutscene ? Mangroves | HARDWARE TESTING; separate RDNA1 mesh and competing barrier/first-lane changes into individual arms |
| batch/hardware-wine-1 | 109, 159 | Prison ? Mangroves | HARDWARE TESTING; test independently before combining |
| batch/hardware-ui-1 | 127 | Intro video ? Prison | 720p UI and RT parity |
| batch/simulation-1 | 6 | Intro video ? Sailing | Isolate timing switch; verify elapsed simulation and content order |

## Inventory (71 open NEEDS TESTING, 2026-11-27)

Numbers refer to Victory Native. Patch-equivalence uses git cherry against 88bd037. A textual conflict is from a full imported-head merge probe; T0 must recheck authored commits only. Switches listed as candidates still need confirmation against the final cherry-picked delta. AMD RX 7800 XT / Windows is the default unless another target is stated. HARDWARE TESTING means the reported platform or architecture must be available.

### Memory and allocation

| PR | In main / status | Dependency, overlap, or competing path | Switches / test settings | Hardware | Conflict paths |
|---|---|---|---|---|---|
| [#17](https://github.com/Sr-0w/Victory-Native/pull/17) victory-gpu: fence-tracked LRU VRAM GC and upload buffer pooling | Candidate | Alternative GC with #29/#78/#188 policy interaction | VICTORY_GC=1, VICTORY_UPLOAD_POOL=1 | Reference | gpu/host.rs |
| [#58](https://github.com/Sr-0w/Victory-Native/pull/58) victory-gpu: size-tiered card-buffer headroom and fence-safe LRU demotion | Candidate | Compare #81/#160 budgets and #188 pressure policy separately | VICTORY_CARD_ALL=1, VICTORY_CARD_DEMOTE=1; record budget/reserve bounds | Reference | ? |
| [#77](https://github.com/Sr-0w/Victory-Native/pull/77) perf(gpu): reduce host RAM footprint via VM decommit and pool/shader trimming | Candidate | Split unrelated trimming; overlaps #78/#96 | VICTORY_RESIDENCY, VICTORY_RAM_TRIM | Reference | gpu/watch.rs |
| [#78](https://github.com/Sr-0w/Victory-Native/pull/78) Memory: free idle textures under PC memory pressure; stop placed-view shapes from filling up | Candidate | Large bundle; isolate low-memory options from lifetime changes; overlaps #17/#29/#77/#160 | -LowMemory; enumerate effective switches at T0 | Reference | ? |
| [#81](https://github.com/Sr-0w/Victory-Native/pull/81) Card buffers on 10-12 GB cards: every title buffer, 1536 MiB (2.5 -> 6.9 fps on an RTX 3060 12 GB) | HARDWARE TESTING | Alternative to #58; VRAM pressure on original adapter | No added switch detected | NVIDIA 10?12 GB | ? |
| [#82](https://github.com/Sr-0w/Victory-Native/pull/82) Low hanging memory leaks and perf issues | Candidate | Mixed bundle; split hardening and exclude #92 and already accepted pieces | No added switch detected | Reference | hle/modules/xmem.rs, loader/descriptor_sites.rs |
| [#92](https://github.com/Sr-0w/Victory-Native/pull/92) xmem: check n * PAGE and base + len overflow in XMemMapPhysicalPages (#224) | Already represented | Overflow fix already on main; overlaps #82 | No added switch detected | Reference | ? |
| [#96](https://github.com/Sr-0w/Victory-Native/pull/96) 16 GB PCs: idle host lists sized by the memory shared with the card, refused upload buffers retried after letting go of what is kept | Candidate | Host-list and upload pressure; compare #17/#77 | VICTORY_LIST_POOL_MOST | Reference | ? |
| [#115](https://github.com/Sr-0w/Victory-Native/pull/115) Windows on the card with their CPU side in plain memory (VICTORY_WINDOW_PLAIN=1): 7.7 -> 6.1 GB of memory shared with the card on a 16 GB PC | Candidate | Placed windows; compare #160 and #58 under low RAM | VICTORY_WINDOW_PLAIN | Reference | ? |
| [#143](https://github.com/Sr-0w/Victory-Native/pull/143) XMem: physical page numbers freed are given out again before they pass the title's 21 bits (#233) | Already represented | Physical page-number reuse already on main | No added switch detected | Reference | hle/modules/xmem.rs |
| [#160](https://github.com/Sr-0w/Victory-Native/pull/160) Keep large buffers in VRAM and enable GPU-side in-place buffer operations | Candidate | Port 1 + GPU copy/fill; compare #24/#58/#115; split if fidelity differs | VICTORY_PORT_BUFFERS=1, VICTORY_PORT_CONSTANTS=1 | Reference | ? |
| [#170](https://github.com/Sr-0w/Victory-Native/pull/170) xmem: opt-in lazy/file-backed physical pages for commit-limit pressure | Candidate | Commit-limit constrained host; separately test lazy and file-backed modes | VICTORY_LAZY_PHYSICAL=1 and VICTORY_FILE_PHYSICAL=1 in separate arms | Reference | hle/modules/xmem.rs |
| [#188](https://github.com/Sr-0w/Victory-Native/pull/188) GPU: allow memory fault budget to recover per frame and exempt title buffers (#102) | Candidate | Compare #17/#58 fault and residency pressure policies separately | No added switch detected | Reference | ? |

### Descriptors and resource lifetime

| PR | In main / status | Dependency, overlap, or competing path | Switches / test settings | Hardware | Conflict paths |
|---|---|---|---|---|---|
| [#1](https://github.com/Sr-0w/Victory-Native/pull/1) Renderer port 5: table constant buffers in host copies read through their raw twin (VICTORY_PORT_CBV_COPIES=1) | Already represented | CBV raw port prerequisites on main | VICTORY_PORT_CBV_COPIES=1 | Reference | ? |
| [#3](https://github.com/Sr-0w/Victory-Native/pull/3) Renderer port 2: tables the title fills whole mark every slot they overlap (#301) | Already represented | Port 2; whole-table hooks | VICTORY_PORT_DESCRIPTORS=1 | Reference | ? |
| [#4](https://github.com/Sr-0w/Victory-Native/pull/4) Renderer port 2: a marked heap that goes takes its fallback pages with it (stale pages became inverted ranges) | Already represented | Port 2; heap teardown | VICTORY_PORT_DESCRIPTORS=1 | Reference | ? |
| [#10](https://github.com/Sr-0w/Victory-Native/pull/10) Give render and depth descriptors private slots during threaded recording | Candidate | Private RTV/DSV slots; inspect #12 lifetime interaction | No added switch detected | Reference | gpu/host.rs |
| [#11](https://github.com/Sr-0w/Victory-Native/pull/11) Search free ranges when allocating dynamic descriptor tables | Candidate | Alternative to upstream #96 / Native #191 allocator; compare separately | No added switch detected | Reference | ? |
| [#12](https://github.com/Sr-0w/Victory-Native/pull/12) Reclaim dynamic descriptor ranges at GPU completion | Candidate | Fence-based reclamation; integrate after allocator choice | No added switch detected | Reference | ? |
| [#15](https://github.com/Sr-0w/Victory-Native/pull/15) gpu: select direct-heap root-signature flags from shader features | Candidate | Root flags; check shader/replay pipeline compatibility | No added switch detected | Reference | ? |
| [#41](https://github.com/Sr-0w/Victory-Native/pull/41) test(gpu): validate descriptor copies through shader execution | Candidate | Test only; physical adapter plus existing software fixture | No added switch detected | Reference | ? |
| [#158](https://github.com/Sr-0w/Victory-Native/pull/158) Cache per-part buffer spans in the heap sweep | Candidate | BufferSweep; compare upstream #376 and verify #55 interaction | No added switch detected | Reference | ? |

### CPU/GPU synchronisation and memory coherence

| PR | In main / status | Dependency, overlap, or competing path | Switches / test settings | Hardware | Conflict paths |
|---|---|---|---|---|---|
| [#22](https://github.com/Sr-0w/Victory-Native/pull/22) Streaming stores for the big copies of the preparing thread (snapshots, sends to card copies, refreshes) | Candidate | Measure with #24 and #35 separately before combining; shared copy paths | VICTORY_STREAM_REFRESH=1, VICTORY_STREAM_COPY=1 | Reference | ? |
| [#24](https://github.com/Sr-0w/Victory-Native/pull/24) Card steps: read fills through placed copies, gather reads, bound the pool | Candidate | Placed buffers and card steps; compare #160 | VICTORY_PLACED_FORWARD=1, VICTORY_PLACED_ORDER=1, VICTORY_CARD_GATHER=1 | Reference | ? |
| [#35](https://github.com/Sr-0w/Victory-Native/pull/35) Validate overlapping GPU readback by default | Candidate | Overlap validation; conflict with main upcheck changes | VICTORY_CARD_BUFFERS_MIN_MB=1 is fixture setup | Reference | gpu/host/upcheck.rs |
| [#65](https://github.com/Sr-0w/Victory-Native/pull/65) Test XMem mappings across caller-split placeholders | Already represented | Already represented in main; confirm placeholder fixtures | No added switch detected | Reference | hle/modules/xmem.rs |
| [#112](https://github.com/Sr-0w/Victory-Native/pull/112) Tests: memory the suite makes anew tells the watch nothing of the old at its address | Already represented | Main test harness helper | No added switch detected | Reference | ? |
| [#133](https://github.com/Sr-0w/Victory-Native/pull/133) watch: VICTORY_MAP_LOCK_FINE=1 takes the mapping lock by range (off by default) | Candidate | Map-lock granularity; dependency on stable alias handling; separate from #134 first | VICTORY_MAP_LOCK_FINE | Reference | hle/modules/xmem.rs |
| [#134](https://github.com/Sr-0w/Victory-Native/pull/134) watch: writes of ours into title memory go to the journal, landings too (VICTORY_NOTE_WRITES, port-7 adapted) | Candidate | Port 7; reconcile #162 / upstream #347 watch edits before testing | VICTORY_NOTE_WRITES=1, VICTORY_PORT_JOURNAL=1 | Reference | gpu/watch.rs |
| [#142](https://github.com/Sr-0w/Victory-Native/pull/142) Tests: what_the_title_puts_in_beside_a_guard_is_told fails after 30 s of Cannot instead of hanging the suite until the job times out | Already represented | Guard test timeout already on main | No added switch detected | Reference | ? |
| [#151](https://github.com/Sr-0w/Victory-Native/pull/151) fence: block with WaitOnAddress instead of failing (wake on set) | Candidate | Fence wakeup; exercise blocked waits with #133 separately first | No added switch detected | Reference | ? |

### Shader translation

| PR | In main / status | Dependency, overlap, or competing path | Switches / test settings | Hardware | Conflict paths |
|---|---|---|---|---|---|
| [#8](https://github.com/Sr-0w/Victory-Native/pull/8) Assign unique compute thread IDs on tiled wave32 GPUs | HARDWARE TESTING | Audit emitter conflict; compare #7 without assuming equivalence | Automatic on affected wave32; no WARP override on hardware | NVIDIA / physical wave32 | shader/emit/lower.rs |
| [#18](https://github.com/Sr-0w/Victory-Native/pull/18) wave64: never emit a barrier a group cannot reach, and cover the whole group in the wave-wide decision | HARDWARE TESTING | Compare barrier rewrites with #27 and #39 | VICTORY_WAVE_WIDE=1 for alternate path | NVIDIA / narrow-wave host | ? |
| [#27](https://github.com/Sr-0w/Victory-Native/pull/27) Shaders: guard divergent single-console-wave barriers on narrow-wave (NVIDIA) GPUs | HARDWARE TESTING | Compare #18 barrier policy; fresh shader cache | No added switch detected | NVIDIA | shader/emit/lower.rs, shader/emit/wave64_tests.rs |
| [#39](https://github.com/Sr-0w/Victory-Native/pull/39) Reuse group barriers across Wave32 LDS reads | Candidate | Compare #18/#27 and upstream #204 LDS ordering | No added switch detected | Reference | ? |
| [#52](https://github.com/Sr-0w/Victory-Native/pull/52) Shaders: retire VICTORY_FIRSTLANE_OWN, first-lane reads only of values shown alike (#101) | Candidate | Mixed ancestry; isolate first-lane behavior; compare #34 and #60 | No added switch detected | Reference | ? |
| [#55](https://github.com/Sr-0w/Victory-Native/pull/55) Shaders: trace descriptors under the access's EXEC guard, not just its block | Candidate | EXEC analysis can change descriptor discovery; check #60 and #158 | No added switch detected | Reference | ? |
| [#60](https://github.com/Sr-0w/Victory-Native/pull/60) Shaders: wave-uniformity proof: values from loops the lanes leave apart, and writes in part (follow-up to #173) | Candidate | Follow-up to upstream #173; identify prerequisite in T0; overlap #52/#55 | No added switch detected | Reference | ? |

### Compilation and caches

| PR | In main / status | Dependency, overlap, or competing path | Switches / test settings | Hardware | Conflict paths |
|---|---|---|---|---|---|
| [#33](https://github.com/Sr-0w/Victory-Native/pull/33) release: thin LTO and one codegen unit for the compute-bound translator | Candidate | Isolate build-profile timing and memory from runtime optimizations | No added switch detected | Reference | ? |
| [#45](https://github.com/Sr-0w/Victory-Native/pull/45) Pipelines: recover when a host compile thread dies (VICTORY_PIPE_FIX=1) | HARDWARE TESTING | Alternative recovery to #132 and Native #48; require independent compilation recovery | VICTORY_PIPE_FIX=1 | Wine or affected driver | ? |
| [#49](https://github.com/Sr-0w/Victory-Native/pull/49) CI: clippy clean and the depth bounds test on WARP, so main's checks can pass | Already represented | Covered by main Clippy and depth-bounds fixes | No added switch detected | Reference | ? |
| [#53](https://github.com/Sr-0w/Victory-Native/pull/53) Count a shader-cache hit from this call's flag, not the shared miss counter (#32) | Already represented | Main de094f1 has the cache hit-accounting fix | No added switch detected | Reference | gpu/shader_cache.rs |
| [#62](https://github.com/Sr-0w/Victory-Native/pull/62) Warm: wake pipeline worker watchdog immediately on completion | Candidate | Warm watchdog; run after #189, compare #45 recovery only if needed | No added switch detected | Reference | ? |
| [#63](https://github.com/Sr-0w/Victory-Native/pull/63) Translate: stop scanning shader archives at warm-up deadline | Candidate | Archive scan deadline; ensure no silent skipped shaders | No added switch detected | Reference | ? |
| [#85](https://github.com/Sr-0w/Victory-Native/pull/85) Validate PE relocation blocks | Already represented | PE parser already on main | No added switch detected | Reference | ? |
| [#86](https://github.com/Sr-0w/Victory-Native/pull/86) Fix prepared image cache publication | Already represented | Prepared cache publication already on main | No added switch detected | Reference | ? |
| [#99](https://github.com/Sr-0w/Victory-Native/pull/99) Loader: the illegal-instruction handler reads no byte past the faulting page (ud2 at a page end faulted inside it) | Already represented | Page-end instruction handling already on main | No added switch detected | Reference | ? |
| [#100](https://github.com/Sr-0w/Victory-Native/pull/100) Loader: write IAT slots as bytes, so an IAT at an odd RVA is not UB (debug builds aborted at load) | Already represented | Unaligned IAT handling already on main | No added switch detected | Reference | ? |
| [#132](https://github.com/Sr-0w/Victory-Native/pull/132) Pipelines: a wait budget per pipeline over all frames; a panic while making one is a refusal (#73) | HARDWARE TESTING | Compare #45 and Native #48 without layering wait policies | VICTORY_PIPELINE_WAIT_EACH_MS, VICTORY_SCREEN_WAIT_MS | Wine affected driver | ? |
| [#163](https://github.com/Sr-0w/Victory-Native/pull/163) PE: reject unterminated and oversized TLS callback arrays | Already represented | PE TLS validation already on main | No added switch detected | Reference | ? |
| [#174](https://github.com/Sr-0w/Victory-Native/pull/174) Fix the three clippy warnings that fail the diagnostics build | Already represented | Main 3c773b2 covers the Clippy fixes; adjacent loader annotation changed | No added switch detected | Reference | loader/descriptor_sites.rs |

### Streaming and textures

| PR | In main / status | Dependency, overlap, or competing path | Switches / test settings | Hardware | Conflict paths |
|---|---|---|---|---|---|
| [#29](https://github.com/Sr-0w/Victory-Native/pull/29) GPU: scale texture pool spares() by remaining DXGI VRAM headroom (#94) | Candidate | Texture spare policy overlaps #17/#78 | No added switch detected | Reference | ? |
| [#71](https://github.com/Sr-0w/Victory-Native/pull/71) Restart the idle texture sweep when its cursor passes the last texture | Already represented | Idle sweep fix already represented; overlaps #78 | No added switch detected | Reference | ? |
| [#135](https://github.com/Sr-0w/Victory-Native/pull/135) texture: VICTORY_PARTIAL_DELTA=1 and VICTORY_REFRESH_ONCE=1 (Scarlett deltas, off by default) | Candidate | Run delta and refresh-once separately, then together; check #71/#78 streaming pressure | VICTORY_PARTIAL_DELTA=1, VICTORY_REFRESH_ONCE=1 | Reference | ? |

### Ray tracing and BVH

| PR | In main / status | Dependency, overlap, or competing path | Switches / test settings | Hardware | Conflict paths |
|---|---|---|---|---|---|
| [#2](https://github.com/Sr-0w/Victory-Native/pull/2) Memory: track private BVH arena writes | Already represented | BVH builder; already present as c6e21e7 | VICTORY_PORT_BVH_ARENA_WRITES=1 | Reference | README.md |
| [#34](https://github.com/Sr-0w/Victory-Native/pull/34) Translate BVH prefix scans on wave32 GPUs | HARDWARE TESTING | Import only own BVH/first-lane commits; compare #52; discard inherited switches | No added runtime switch in owned commits | NVIDIA / physical wave32 | ? |
| [#83](https://github.com/Sr-0w/Victory-Native/pull/83) Preserve full guest addresses when deduplicating BVH builder memory operations | Already represented | Full-address dedup already on main | No added switch detected | Reference | ? |
| [#144](https://github.com/Sr-0w/Victory-Native/pull/144) feat(rt): AMD hardware BVH ray-node intersection via IntersectBvhNode (VICTORY_HW_BVH=1) | Candidate | AMD RDNA3/4 and driver extension; compare emulated intersections and captures | VICTORY_HW_BVH=1 | Reference | ? |

### Hardware and Wine/Proton compatibility

| PR | In main / status | Dependency, overlap, or competing path | Switches / test settings | Hardware | Conflict paths |
|---|---|---|---|---|---|
| [#6](https://github.com/Sr-0w/Victory-Native/pull/6) Loader: the simulation's longest step (VICTORY_LONGEST_STEP) | Candidate | Changes simulation timing; isolate from intro pacing work | VICTORY_LONGEST_STEP | Reference | README.md |
| [#7](https://github.com/Sr-0w/Victory-Native/pull/7) Split wide indirect dispatches on 32-lane GPUs | HARDWARE TESTING | Compare #8/#9 on indirect wave32 workloads | VICTORY_DISPATCH_SPLIT=1 | NVIDIA or physical wave32 | shader/emit/lower.rs, shader/emit/mod.rs |
| [#9](https://github.com/Sr-0w/Victory-Native/pull/9) GPU: Add mesh-to-compute fallback for RDNA1 | HARDWARE TESTING | RDNA1 mesh fallback; isolate from scheduling changes | VICTORY_MESH_FALLBACK=1 | AMD RDNA1 | gpu/draw.rs |
| [#73](https://github.com/Sr-0w/Victory-Native/pull/73) Known holes under Wine: a placeholder told by VirtualQuery when class 7 is not answered (#59) | Already represented | Wine mapping workaround already represented | No added switch detected | Wine | ? |
| [#74](https://github.com/Sr-0w/Victory-Native/pull/74) LAND_ECHO off by default under Wine: faces lose their skin there with it (#59) | Already represented | Wine default guard already represented; preserve explicit override | Default off under Wine; test explicit LAND_ECHO toggle only as a controlled comparison | Wine | ? |
| [#89](https://github.com/Sr-0w/Victory-Native/pull/89) Close profiler thread handles when report writing fails | Already represented | Profiler handle cleanup already on main | No added switch detected | Reference | ? |
| [#90](https://github.com/Sr-0w/Victory-Native/pull/90) XAsync: cleanup waits for provider calls under way; XTaskQueueTerminate honours wait and cancels only its own (part of #228) | Already represented | XAsync fix already on main | No added switch detected | Reference | ? |
| [#98](https://github.com/Sr-0w/Victory-Native/pull/98) Files: .. on a virtual drive stops at its root in short paths too (G:\..\x left the package folder) | Already represented | VFS root handling already on main | No added switch detected | Reference | ? |
| [#109](https://github.com/Sr-0w/Victory-Native/pull/109) Linux: renderer port 1 opens no region when a heap on a section's view does not show the card its bytes (#163) | HARDWARE TESTING | Port 1 and section visibility; run with port requested on Wine | VICTORY_PORT_CONSTANTS=1 | Linux / Wine / RADV | ? |
| [#116](https://github.com/Sr-0w/Victory-Native/pull/116) victory-gpu: seven diagnostics writers refuse a path inside the source tree (capture, timeline, pop, memory dump, fault book, light probe, texture store) | Already represented | Diagnostic path validation already on main | VICTORY_FAULT_BOOK, VICTORY_POP_FOLDER, VICTORY_TEST, VICTORY_TEXTURE_STORE, VICTORY_TIMELINE | Reference | ? |
| [#127](https://github.com/Sr-0w/Victory-Native/pull/127) Fix subtitle, opening-credit and pause-menu layout at 720p | Candidate | Exercise Series X at 720p; distinguish UI plane and viewport variants | VICTORY_UI_VIEWBOX=1, VICTORY_UI_PLANE_720=1; 720p output | Reference | ? |
| [#159](https://github.com/Sr-0w/Victory-Native/pull/159) Wine/vkd3d-proton: the built-in shaders' ladder that renders the world on Linux | HARDWARE TESTING | Compare upstream built-in paths and shader model fallbacks on Wine | No added switch detected | Linux / Wine / vkd3d-proton | ? |
| [#179](https://github.com/Sr-0w/Victory-Native/pull/179) Profiler and crash reports no longer crash under Wine | Already represented | Wine profiler fixes already on main | No added switch detected | Wine | ? |
