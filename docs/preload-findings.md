# Pipeline preload and shader cache

Static review of dfd3446. The cause of the intermittent facial detail loss and terrain hole remains open.

- Warm and live requests share HostPipeline::new and root-signature construction. Warm reconstructs shader stages, target formats, depth/stencil, sample settings and input layout from the book. Equivalence depends on matching recorded inputs and host capabilities.
- Warm workers inherit the environment and write to the same shader cache as live requests. The key includes the console container, wave limit, view heap limit, raw twins, effective RDNA settings and the translation options enumerated in shader_cache.rs.
- The default key uses TRANSLATOR_VERSION. It can serve an entry with a different source marker. Between 2de9980 and dfd3446 the marker changed with hit/miss accounting and the lockfile, while translator code stayed the same. Compare emitted DXIL by input identity before attributing a regression to the marker.
- VICTORY_SHADER_KEY=source also changes the warm journals' fingerprint. VICTORY_SHADER_FRESH=1 refreshes stale entries on access and keeps the same journal key. A fresh VICTORY_CACHE_DIR also changes the pipeline book, PSO library and loader image cache.
- VICTORY_LAUNCH_WARM=0 skips the loading window, saved placement and worker. The GPU window search excludes the loading window class. Keep warm off in both arms to isolate shader key changes. To investigate window effects, compare an external warm followed by warm-off against an already-warm journal with the window enabled.

Relevant paths include apps/victory/src/launch.rs and warm.rs and crates/victory-gpu/src/shader_cache.rs and pipeline/known.rs. This review used static evidence.
