# Testing contributions

How Victory Native absorbs pull requests without testing each one alone with a full run, and without giving up fidelity. Test together, isolate alone, land step by step. Translate, don't fake.

## Baseline

Batches are tested on a fixed baseline: main after our reintegrated work and the validated `MERGE` pull requests. Every batch names the exact main commit it starts from. Before landing, the batch is checked again on the latest main; if main moved significantly, the relevant tiers run again.

The baseline's natural spread is measured first: at least three identical T3 runs (same build, save, input sequence, switches, cache state). The thresholds below come from that spread, not from guesses.

## Batches

- 5 to 8 pull requests of one domain: memory and allocation; descriptors and resource lifetime; CPU/GPU synchronisation and memory coherence; shader translation; compilation and caches; streaming and textures; ray tracing and BVH; hardware and Wine/Proton compatibility. Riskier domains get smaller batches.
- Never two pull requests that solve the same problem differently in one batch; they are compared against each other instead.
- Dependencies are kept together; a pull request already in main or duplicated is taken out first.
- Each batch is a temporary branch `batch/<domain>-<n>` from a named main commit, with the original commits and authors.
- Switches a pull request adds are turned **on** in its batch's runs: a batch that passes with its new code off has not been tested.

## Tiers

| Tier | What | When |
|---|---|---|
| T0 | build, clippy `-D warnings`, unit tests, semantic conflict check | every batch, every half |
| T1 | 60 s smoke: launch, intro, menus, no critical error | every batch |
| T2 | ~180 s targeted at the changed features | batches whose domain has a targeted scene |
| T3 | 490 s benchmark with video, logs and metrics | every batch before landing |
| T4 | 30-60 min endurance | memory, streaming and synchronisation batches |

A run that shows an obvious regression is stopped there.

## Isolation

A batch that passes lands whole. A batch that fails is split in two halves (dependencies kept together) and both are tested, down to the pull request at fault; then the batch is rebuilt without it and validated again. If both halves pass alone and fail together, it is an **interaction**: it is looked for between them, no pull request is blamed arbitrarily.

## Measured

Against the baseline, same conditions:

- fps mean, frame time median, P95, P99;
- CPU preparation time and GPU time, separately;
- RAM and VRAM, and how they grow over the run;
- skipped draws and dispatches;
- shader translation errors;
- GPU page faults and device loss;
- missed descriptors;
- synchronisation and streaming errors;
- picture regressions.

A speed gain with a fidelity loss is not a gain. A fidelity fix may cost speed when it brings back work that was skipped. A large gain in a batch must not hide a regression from another pull request of the same batch: targeted counters and microbenchmarks where needed.

## Picture checks

Scenes, matched by what is on screen (the same moment of the scene), not by time since launch:

| Scene | Looked at |
|---|---|
| Intro video | stutter, jumps back and forth |
| Prison | indirect light, shadows, faces |
| Boat cutscene | skin detail, textures, geometry |
| Mangroves | flicker, LOD, ground, black rectangles |
| Sailing | water, reflections, artifacts |
| Town | streaming, object density, memory |

Tools (in progress): frame alignment by image matching, SSIM against the baseline, a black-rectangle detector, temporal flicker analysis.

## The machine

One game run at a time; no Rust build, external precompilation or other heavy task during a run (`gpu.lock`). Builds and runs go through one queue. Each agent works in its own worktree.

## Statuses

`NEEDS TESTING`, `BATCH TESTING`, `BATCH PASSED`, `REGRESSION`, `INTERACTION`, `HARDWARE TESTING` (needs hardware we lack, e.g. NVIDIA: the author is asked), `MERGE`. Results are written on each pull request, in English, with run references and metrics. Batches are tracked in `BATCH_STATUS.md`.
