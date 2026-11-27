# DirectStorage and one-shot bake inputs

## Established from the HLE

The PE import slot for DStorageGetFactory is +0x6793fb8. The title does
not use a separate import for each operation on the queue or status
array. Follow the returned interfaces and identify the receiver before
classifying any indirect call. Offset 0x18 means EnqueueRequest on a
queue and IsComplete on a status array.

| Interface | Slot | Operation |
|---|---|---|
| Queue | 0x18 | EnqueueRequest |
| Queue | 0x20 | EnqueueStatus |
| Queue | 0x30 | Submit |
| Status array | 0x18 | IsComplete |
| Status array | 0x20 | Get result |

Existing source annotations in victory-hle/src/modules/dstorage.rs:1293
identify a batch submission at +0xe88f0. Its mapping helper at +0xf2c470
precedes status and Submit. The annotation links page-list writes to
+0x55aa6a0. These RVAs are prior observations, pending reconfirmation in
Ghidra. The IsComplete wrapper at :493 records an existing observation
that the title polls entry zero in a Sleep(1) loop. No loop RVA or
resource-specific connection to that poll has been verified here.

PAGE_DESTINATION uses physical page IDs and a first-page offset, rather
than a virtual address the texture can be identified by directly.
BCPack runs after zlib in the HLE worker and writes into those physical
pages (dstorage.rs:1375, :1599 and xmem.rs:886). Lane::flush
(dstorage.rs:940) publishes a status with Release ordering only after
earlier reads of that lane finish. IsComplete acquires that state.
A successful wait on the matching status should therefore observe all
earlier CPU HLE writes for that queue. A completed status can also carry
a failure. An IsComplete poll alone establishes completion, while the
result records whether the writes succeeded.

## What would establish the race

Identify the call site for the poll that gates descriptor publication or
the bake, then match its array and entry to the batch covering the
physical pages of the sampled mip. A completion on a different batch,
queue or generation cannot establish readiness. In particular, the
existing mapping helper's order is evidence about valid page lists at
submission, not evidence about when the consumer sees decoded bytes.

With VICTORY_TEXTURE_ONCE=1, a picked-by-index texture can use one
staging refresh without write-watch (victory-gpu/src/texture.rs:673 and
:1242). If a subset of those physical pages is filled after that read,
the staging copy can remain incomplete. Turning ONCE off changes when
the texture can be reread. An A/B result alone cannot identify the
writer or show that its matching status was unobserved.

Use the existing VICTORY_DSTORAGE_LOG records R (work timing/result),
S (status publication) and P (first observed completion). Correlate
physical page IDs and offsets from the request trace with the texture's
mapping generation and actual mip span. Compare the final write,
observed completion, descriptor publication and first staging read for
the same generation. If the write follows the read, distinguish missing
title wait, incorrect HLE status association, and a host read that runs
early relative to work ordered on the GPU queue.
