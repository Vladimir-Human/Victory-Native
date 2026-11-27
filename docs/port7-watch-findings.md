# Port 7 standing write-watch isolation

The standing write-watch snapshot is process-wide. On 88bd037 the port 7
stress test and the refresh-fast test both install and end it. The latter
explicitly calls ask_once_end before its first assertion. Native 02c5bd7
serializes those two tests, but other callers still bypassed the test lock.

The other direct callers are the host refresh submission helper (used by
refreshed_ranges_hold_title_memory and
landings_title_writes_and_light_refreshes_at_once), unchanged_ranges_are_known,
the watch test for the second part of an asking, and the ignored refresh
benchmark. The host submission entry point also runs in some tests. They now
use the same test-only lock. The known-range regression checks its first
snapshot directly, with the retry loop removed.

In the stress test, a foreign ask_once_end between its ask_once and wrote can
clear the global kept flag. The subsequent wrote then deliberately makes no
standing note. This explains how a test can invalidate the assertion's
precondition without distinguishing a production data loss. Runtime host
submissions already serialize their snapshot lifetime under Host::submitted.
This change touches only test code. It does not establish or rule out a
separate production race, and there is no evidence tying this test to RT
flicker. Validate with the original stress test and the related CPU tests in
parallel, then repeat the original suite under coordinator control.
