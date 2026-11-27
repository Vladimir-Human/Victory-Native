# Requested versus published texture mips

## Evidence

In the affected capture, approximately 121 BC textures are published by
the title with first mip 1-3 rather than 0. The set includes 1024-square
BC1/BC4 and 2048-square BC7 images. The host translation recorded zero
views truncated relative to the title. For those resources the decisive
value is already present in the title descriptor.

The device maps byte slot 0x230 to CreatePlacedSRV
(victory-gpu/src/device.rs:457). In the x64 ABI RCX is the device, RDX
points to the resource description, R8 points to the view description,
and R9 is the destination handle. The HLE records the input at
victory-gpu/src/descriptor.rs:1574. For a 2D view the console descriptor's
first mip is dword 4, offset 0x10 (victory-gpu/src/resource.rs:1260).
That is the guest-side field to trace, prior to translating the
descriptor to the host structure.

A local byte scan of executable sections yielded 153 candidates for an
indirect memory call at displacement 0x230, before checking instruction
boundaries or the receiver. Other vtables use this displacement too.
Use observed return RVAs to identify the actual callers and their
enclosing functions in Ghidra, then backtrack the store to [R8+0x10].
Also check descriptor copies and direct record stores, which may publish
a refined view without another device call for the final handle.

## Competing explanations and discriminators

- CPU decision: the desired mip comes from a CPU distance, coverage, or
  budget calculation even when all pages are resident. Trace both the
  requested mip and the published first resident mip. The latter alone
  cannot establish policy.
- Storage or residency delay: the desired value reaches 0 while the
  published view remains coarse. Match the mip's physical page set to
  EnqueueRequest, Submit, final completion result and first observed
  status. Check whether a successful status causes a finer descriptor
  to be created and whether that descriptor reaches the sampled slot.
- GPU feedback: a shader writes a texture/mip key into a UAV, which is
  copied or mapped for CPU polling, and the CPU scheduler consumes the
  result. Identify the write pass, buffer VA and offset, readback/copy
  fence and CPU reader. An image_get_lod instruction alone is a level
  query and does not establish GPU-to-CPU feedback. The sampler-feedback
  region fields in resource descriptions do not establish use of a
  feedback path either.

## Coordinator measurement

At the same clean and porcelain shots, sample the bake source views
only. For each CreatePlacedSRV record QPC, frame, thread, return RVAs
(top two title frames if available), handle, texture VA, format, size,
first mip and mip count. Keep previous and new values on descriptor
rewrites. Capture a short pre-roll so a missing refinement can be
distinguished from one that happened before the shot. Correlate the
sampled handle with copies/direct writes to the bound heap.

For a small subset of matched texture VAs, correlate requested versus
published mip with mapping generation, completion of the physical-page
requests, and whether the status was observed. Use a second stage to
trace a suspected feedback buffer only if the value provenance leads
there. Key everything by resource generation and mip, since virtual
addresses and descriptor handles are reused.

Ghidra project import has finished. Headless analysis was started with
two workers, below-normal process priority and GPU-lock supervision.
No engine caller or producer has yet been confirmed from this scan.
