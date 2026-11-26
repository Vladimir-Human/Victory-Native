//! Renderer port #2: the title's writes of descriptor records into its
//! shader-visible heap say which slots they wrote, and the per-frame look at
//! every changed heap page goes (`VICTORY_PORT_DESCRIPTORS=1`, off by
//! default; read in [`on`]).
//!
//! What the title does (game_scarlett_master.exe; `victory-loader`'s
//! `descriptor_sites` has the code): its placed shader-visible view heap is
//! the memory of its frame allocator (image +0x4d9f400), which hands out the
//! draws' and dispatches' descriptor tables and much else (constants, list
//! nodes). The tables are filled one 32-byte record at a time by six stores
//! in two functions (+0x4d9efd0, +0x4eec8e0); views made by our calls
//! (`Create*View`, `CopyDescriptors*`) are mirrored where they are made
//! (`descriptor::mirror`). What the layer did before: the write watch's
//! changed 64 KiB pages of the heap, every slot on them read and compared
//! with the one last seen (~290 pages, ~600,000 slots, 15-16 ms a frame of
//! the heap-sync thread, 5-7 of it asking the watch, run port1-3).
//!
//! What is done here: the six stores are patched (`descriptor_sites`) to set
//! a byte per slot and per 128 slots in maps of ours ([`MARKS`]), and our own
//! mirroring marks too (and so does the end of +0x4d9f200's copy of a ready
//! table, every slot of it: issue #301); `descriptor::sync_heaps` takes the marked slots
//! ([`take`]) in place of the changed pages, and compares and makes only
//! those, as before.
//!
//! Correctness first, the fallback: once a frame a few of the pages the
//! write watch says were written ([`check_budget`], every
//! [`check_every`] frames asked) are looked at whole, as before; a slot found
//! with a new view record that no mark told of is made (so it is right from
//! then on) and counted, with the place in the title's code that last
//! faulted on its 64 KiB block when the guards saw one ([`faulted`]): a writer
//! the patches miss shows in the log. Records that are not views (the
//! allocator's other data) are made as before and counted apart.
//!
//! Assumption: a slot whose view record the title overwrote with other data
//! (not a view) and no mark told of keeps showing its old view on the host
//! until the fallback looks at its page; nothing reads such a slot as a
//! descriptor (the title wrote no descriptor there).

use std::sync::atomic::{AtomicPtr, AtomicU8, AtomicU64, AtomicUsize, Ordering::{AcqRel, Acquire, Relaxed, Release}};

/// Whether renderer port #2 is on.
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    // Read once, here: the switch of renderer port #2.
    *ON.get_or_init(|| std::env::var("VICTORY_PORT_DESCRIPTORS").is_ok_and(|v| v.trim() == "1"))
}

/// What the patched stores read (`victory_loader::descriptor_sites`,
/// `MARKS_LEN` bytes): the heap's first byte, its length (0: none), the map
/// of slots, the map of chunks of [`CHUNK`] slots.
#[repr(C)]
pub struct Marks {
    start: AtomicU64,
    len: AtomicU64,
    slots: AtomicPtr<AtomicU8>,
    chunks: AtomicPtr<AtomicU8>,
}

const _: () = assert!(size_of::<Marks>() == 32);

pub static MARKS: Marks = Marks {
    start: AtomicU64::new(0),
    len: AtomicU64::new(0),
    slots: AtomicPtr::new(std::ptr::null_mut()),
    chunks: AtomicPtr::new(std::ptr::null_mut()),
};

/// Slots a byte of the map of chunks stands for (4 KiB of records).
const CHUNK: usize = 128;

/// Where the stores' cells are, for `descriptor_sites::apply`.
pub fn marks_address() -> usize {
    std::ptr::from_ref(&MARKS) as usize
}

/// The title's image (base, size) and how many of its stores were patched.
static IMAGE: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];

/// Told by the launcher: `patched` of the title's record stores in the image
/// at `base` (`size` bytes) mark their slots.
pub fn hooked(base: usize, size: usize, patched: usize) {
    IMAGE[0].store(base, Relaxed);
    IMAGE[1].store(size, Relaxed);
    IMAGE[2].store(patched, Relaxed);
}

#[cfg(feature = "diagnostics")]
pub(crate) fn title_image() -> (usize, usize) {
    (IMAGE[0].load(Relaxed), IMAGE[1].load(Relaxed))
}

/// Whether [`take`] stands for the heap's changed pages: the switch is on and
/// the stores were patched.
fn working() -> bool {
    on() && IMAGE[2].load(Relaxed) > 0
}

/// The heap whose slots are marked: its slots, and the places in the title's
/// code that last faulted on each of its 64 KiB blocks.
struct Adopted {
    start: u64,
    count: usize,
    slots: &'static [AtomicU8],
    chunks: &'static [AtomicU8],
    writers: &'static [AtomicUsize],
    /// The word on top of the stack at that fault: who called a leaf copy.
    callers: &'static [AtomicUsize],
}

static ADOPTED: std::sync::RwLock<Option<Adopted>> = std::sync::RwLock::new(None);

/// A placed shader-visible view heap of `count` records at `start`: the
/// first such is the one whose slots are marked. Whether it is.
pub(crate) fn adopt(start: u64, count: u32) -> bool {
    working() && adopt_now(start, count)
}

fn adopt_now(start: u64, count: u32) -> bool {
    let mut adopted = ADOPTED.write().unwrap_or_else(|e| e.into_inner());
    if adopted.is_some() {
        tracing::info!(start = format_args!("{start:#x}"), count, "renderer port 2: another placed view heap, looked at by its pages as before");
        return false;
    }
    let count = count as usize;
    let leak = |n: usize| -> &'static [AtomicU8] { Box::leak((0..n).map(|_| AtomicU8::new(0)).collect()) };
    // (Never freed: a store of the title's may be marking while the heap
    // goes; a few MB at most.)
    let slots = leak(count);
    let chunks = leak(count.div_ceil(CHUNK));
    let blocks = (count * 32).div_ceil(1 << 16);
    let writers: &'static [AtomicUsize] = Box::leak((0..blocks).map(|_| AtomicUsize::new(0)).collect());
    let callers: &'static [AtomicUsize] = Box::leak((0..blocks).map(|_| AtomicUsize::new(0)).collect());
    MARKS.slots.store(slots.as_ptr().cast_mut(), Release);
    MARKS.chunks.store(chunks.as_ptr().cast_mut(), Release);
    MARKS.start.store(start, Release);
    // Last: a store that sees a length sees the rest.
    MARKS.len.store(count as u64 * 32, Release);
    *adopted = Some(Adopted { start, count, slots, chunks, writers, callers });
    tracing::info!(
        start = format_args!("{start:#x}"),
        count,
        stores = IMAGE[2].load(Relaxed),
        "renderer port 2: the title's view heap's slots are told by its record stores and our calls, not looked for on its pages (VICTORY_PORT_DESCRIPTORS)"
    );
    true
}

/// The heap at `start` goes: nothing more is marked for it.
pub(crate) fn let_go(start: u64) {
    let mut adopted = ADOPTED.write().unwrap_or_else(|e| e.into_inner());
    if adopted.as_ref().is_some_and(|a| a.start == start) {
        MARKS.len.store(0, Release);
        *adopted = None;
        // The fallback's pages are this heap's: in the next one they would be
        // ranges outside it.
        let mut f = FALLBACK.lock().unwrap_or_else(|e| e.into_inner());
        f.pages.clear();
        f.next = 0;
        drop(f);
        tracing::info!(start = format_args!("{start:#x}"), "renderer port 2: the marked view heap went");
    }
}

/// Whether the heap at `start` is the one whose slots are marked.
pub(crate) fn adopted(start: u64) -> bool {
    ADOPTED.read().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|a| a.start == start)
}

/// Marks the slot at `handle` (a record our own calls wrote), if it is in the
/// marked heap.
#[inline]
pub(crate) fn mark(handle: u64) {
    let len = MARKS.len.load(Acquire);
    if len == 0 {
        return;
    }
    let at = handle.wrapping_sub(MARKS.start.load(Relaxed));
    if at >= len {
        return;
    }
    let slot = (at / 32) as usize;
    // SAFETY: the maps are leaked, as long as the length says.
    unsafe {
        (*MARKS.slots.load(Relaxed).add(slot)).store(1, Release);
        (*MARKS.chunks.load(Relaxed).add(slot / CHUNK)).store(1, Release);
    }
    MARKED_BY_US.fetch_add(1, Relaxed);
}

/// Whether slot `index`'s mark is set (told, not yet taken).
fn marked(a: &Adopted, index: u32) -> bool {
    a.slots.get(index as usize).is_some_and(|s| s.load(Acquire) != 0)
}

/// The marked slots of the heap at `start`, each mark cleared, as runs of
/// slots `(first, count)`; `None` if it is not the marked heap.
pub(crate) fn take(start: u64) -> Option<Vec<(u32, u32)>> {
    let began = std::time::Instant::now();
    let adopted = ADOPTED.read().unwrap_or_else(|e| e.into_inner());
    let a = adopted.as_ref().filter(|a| a.start == start)?;
    let mut runs: Vec<(u32, u32)> = Vec::new();
    let mut n = 0u64;
    for (c, chunk) in a.chunks.iter().enumerate() {
        if chunk.load(Relaxed) == 0 {
            continue;
        }
        // Cleared before its slots are read: a mark set meanwhile sets it again.
        chunk.swap(0, AcqRel);
        let first = c * CHUNK;
        for (i, slot) in a.slots[first..(first + CHUNK).min(a.count)].iter().enumerate() {
            if slot.load(Relaxed) == 0 || slot.swap(0, AcqRel) == 0 {
                continue;
            }
            let index = (first + i) as u32;
            n += 1;
            match runs.last_mut() {
                Some((at, len)) if *at + *len == index => *len += 1,
                _ => runs.push((index, 1)),
            }
        }
    }
    TAKEN[0].fetch_add(n, Relaxed);
    TAKEN[1].fetch_add(1, Relaxed);
    TAKEN[2].fetch_add(began.elapsed().as_nanos() as u64, Relaxed);
    Some(runs)
}

/// The word at `rsp` (the top of a faulting thread's stack), 0 if it cannot
/// be read.
///
/// # Safety
/// `rsp` is a faulting thread's stack pointer.
pub(crate) unsafe fn stack_top(rsp: usize) -> usize {
    if rsp == 0 || !rsp.is_multiple_of(8) {
        return 0;
    }
    // SAFETY: the thread's own stack, mapped where its pointer is.
    unsafe { (rsp as *const usize).read() }
}

/// A write fault of the title's at `at` (from its instruction at `rip`,
/// `top` on its stack), if in the marked heap: who wrote its block last, for
/// [`missed`].
pub(crate) fn faulted(at: usize, rip: usize, top: usize) {
    if MARKS.len.load(Relaxed) == 0 {
        return;
    }
    let Ok(adopted) = ADOPTED.try_read() else { return };
    if let Some(a) = adopted.as_ref() {
        let off = (at as u64).wrapping_sub(a.start);
        if let Some(w) = a.writers.get((off >> 16) as usize) {
            w.store(rip, Relaxed);
        }
        if let Some(c) = a.callers.get((off >> 16) as usize) {
            c.store(top, Relaxed);
        }
    }
}

/// Frames between askings of the write watch for the fallback
/// (`VICTORY_PORT_DESCRIPTORS_EVERY=<frames>`, 8 if not given).
fn check_every() -> u64 {
    static N: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *N.get_or_init(|| std::env::var("VICTORY_PORT_DESCRIPTORS_EVERY").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(8u64).max(1))
}

/// Pages the fallback looks at a frame (`VICTORY_PORT_DESCRIPTORS_CHECK=<pages>`,
/// 16 if not given; 0: none).
fn check_budget() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| std::env::var("VICTORY_PORT_DESCRIPTORS_CHECK").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(16usize))
}

/// The fallback's pages: those the watch said were written, not looked at yet;
/// the frame it last asked in, and the frame it last looked in.
struct Fallback {
    pages: std::collections::BTreeSet<usize>,
    asked: u64,
    looked: u64,
    /// The page it goes on from (round the heap).
    next: usize,
}

static FALLBACK: std::sync::Mutex<Fallback> = std::sync::Mutex::new(Fallback { pages: std::collections::BTreeSet::new(), asked: 0, looked: 0, next: 0 });

/// Whether to ask the write watch of the marked heap this frame.
pub(crate) fn ask_due(frame: u64) -> bool {
    let mut f = FALLBACK.lock().unwrap_or_else(|e| e.into_inner());
    if check_budget() == 0 || f.asked != 0 && frame < f.asked + check_every() {
        return false;
    }
    f.asked = frame.max(1);
    true
}

/// What the watch said was written (byte ranges), for later.
pub(crate) fn asked(ranges: &[(usize, usize)]) {
    let mut f = FALLBACK.lock().unwrap_or_else(|e| e.into_inner());
    for &(from, to) in ranges {
        let mut page = from & !(crate::watch::PAGE - 1);
        while page < to {
            f.pages.insert(page);
            page += crate::watch::PAGE;
        }
    }
}

/// The pages to look at whole this frame (once a frame; none after).
pub(crate) fn to_check(frame: u64) -> Vec<usize> {
    let mut f = FALLBACK.lock().unwrap_or_else(|e| e.into_inner());
    if f.looked == frame {
        return Vec::new();
    }
    f.looked = frame;
    let mut out = Vec::new();
    while out.len() < check_budget() {
        let from = f.next;
        let Some(&page) = f.pages.range(from..).next().or_else(|| f.pages.iter().next()) else {
            break;
        };
        f.pages.remove(&page);
        f.next = page + crate::watch::PAGE;
        out.push(page);
    }
    CHECKED[0].fetch_add(out.len() as u64, Relaxed);
    out
}

/// The fallback found slot `index` (at `handle`) with a new record: a view
/// record that no mark told of is counted and said.
pub(crate) fn missed(index: u32, handle: u64, view: bool, tabled: bool) {
    if !view {
        CHECKED[2].fetch_add(1, Relaxed);
        return;
    }
    if tabled {
        // A draw read it through a table lately: the draw makes it anyway.
        CHECKED[5].fetch_add(1, Relaxed);
    }
    let adopted = ADOPTED.read().unwrap_or_else(|e| e.into_inner());
    let Some(a) = adopted.as_ref() else { return };
    if marked(a, index) {
        // Told, not taken yet.
        CHECKED[3].fetch_add(1, Relaxed);
        return;
    }
    let n = CHECKED[1].fetch_add(1, Relaxed);
    MISSED_ALL.fetch_add(1, Relaxed);
    let block = ((handle - a.start) >> 16) as usize;
    let rip = a.writers.get(block).map_or(0, |w| w.load(Relaxed));
    let top = a.callers.get(block).map_or(0, |w| w.load(Relaxed));
    let writer = writer_name(rip, top);
    {
        let mut by = WRITERS.lock().unwrap_or_else(|e| e.into_inner());
        *by.entry(writer.clone()).or_default() += 1;
    }
    if n < 20 || n.is_power_of_two() {
        tracing::warn!(
            slot = index,
            handle = format_args!("{handle:#x}"),
            %writer,
            "renderer port 2: a view record in the title's heap that no store told of (found by the fallback; made now)"
        );
    }
    #[cfg(feature = "diagnostics")]
    {
        // The watched slot found unmarked again: its last write is one the
        // marks miss. Then this slot is watched, if none is.
        trace::confirm(handle as usize);
        trace::ask(handle as usize);
    }
}

/// Who writes the records the marks miss (`VICTORY_PORT_DESCRIPTORS_TRACE=1`,
/// diagnostics builds; off by default).
///
/// The fallback's writer is the last fault on the record's 64 KiB block:
/// a hint, as any write to the block counts (the frame allocator mixes
/// records, constants and vertices in the same blocks). Here a slot the
/// fallback found unmarked gets four hardware watchpoints (DR0-3, writes of
/// its 32 bytes, 8 each) in every thread of the process. Each write to it
/// traps, and the trap notes the instruction after the store, which 8 bytes
/// it wrote, the thread, and the code addresses on the writer's stack (by
/// module and offset). The watch stands until the fallback finds the same
/// slot unmarked again, then its last write is said as CONFIRMED: the one
/// the marks miss. Or it stands 20 s, and the writes are said as candidates.
/// One slot at a time; threads made after the arming are not watched.
#[cfg(feature = "diagnostics")]
mod trace {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

    /// Whether the trace is on.
    pub(super) fn on() -> bool {
        static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *ON.get_or_init(|| std::env::var("VICTORY_PORT_DESCRIPTORS_TRACE").is_ok_and(|v| v.trim() == "1"))
    }

    /// The slot asked for next (0: none), the slot armed (0: none).
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    static ARMED: AtomicUsize = AtomicUsize::new(0);
    static STARTED: AtomicBool = AtomicBool::new(false);

    /// Words of the writer's stack kept.
    const STACK: usize = 48;

    /// A trap: the instruction after the store, the thread, its stack.
    struct Hit {
        rip: usize,
        /// Which 8 bytes of the 32-byte record were written (the watch that fired).
        part: u64,
        thread: u32,
        stack: [usize; STACK],
    }

    /// Traps not said yet (the handler only pushes, when the lock is free).
    static HITS: Mutex<Vec<Hit>> = Mutex::new(Vec::new());

    /// The watched slot the fallback just found unmarked.
    static FOUND: AtomicUsize = AtomicUsize::new(0);

    /// The fallback found the record at `handle` unmarked: if it is the
    /// watched slot, the watch reports the writes it caught.
    pub(super) fn confirm(handle: usize) {
        if on() && ARMED.load(Relaxed) == handle {
            FOUND.store(handle, Relaxed);
        }
    }

    /// Asks for the slot at `handle` to be watched, if none is.
    pub(super) fn ask(handle: usize) {
        if !on() || handle & 7 != 0 {
            return;
        }
        let _ = ASKED.compare_exchange(0, handle, Relaxed, Relaxed);
        if !STARTED.swap(true, Relaxed) {
            // SAFETY: our handler, registered once, first in line.
            unsafe { windows_sys::Win32::System::Diagnostics::Debug::AddVectoredExceptionHandler(1, Some(on_trap)) };
            let _ = std::thread::Builder::new().name("victory-port2-trace".into()).spawn(run);
        }
    }

    unsafe extern "system" fn on_trap(info: *mut windows_sys::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS) -> i32 {
        use windows_sys::Win32::Foundation::{EXCEPTION_SINGLE_STEP, NTSTATUS};
        use windows_sys::Win32::System::Diagnostics::Debug::{EXCEPTION_CONTINUE_EXECUTION, EXCEPTION_CONTINUE_SEARCH};
        // SAFETY: the system passes the exception being dispatched.
        let (r, c) = unsafe { (&*(*info).ExceptionRecord, &mut *(*info).ContextRecord) };
        if r.ExceptionCode != EXCEPTION_SINGLE_STEP as NTSTATUS || c.Dr6 & 0xf == 0 || ARMED.load(Relaxed) == 0 {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        let dr6 = c.Dr6;
        c.Dr6 = 0;
        let mut stack = [0usize; STACK];
        // SAFETY: the trapping thread's own stack, above its stack pointer
        // (this handler runs on that thread, below it).
        unsafe { std::ptr::copy_nonoverlapping(c.Rsp as *const usize, stack.as_mut_ptr(), STACK) };
        // SAFETY: plain call.
        let thread = unsafe { windows_sys::Win32::System::Threading::GetCurrentThreadId() };
        if let Ok(mut hits) = HITS.try_lock()
            && hits.len() < 256
        {
            hits.push(Hit { rip: c.Rip as usize, part: (dr6 & 0xf).trailing_zeros() as u64 * 8, thread, stack });
        }
        EXCEPTION_CONTINUE_EXECUTION
    }

    /// Sets DR0-3 to `addresses` (writes of 8 bytes each) in every other
    /// thread of the process, or clears them with none.
    fn arm(addresses: &[usize]) {
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, CONTEXT_DEBUG_REGISTERS_AMD64, GetThreadContext, SetThreadContext};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next};
        use windows_sys::Win32::System::Threading::{
            GetCurrentProcessId, GetCurrentThreadId, OpenThread, ResumeThread, SuspendThread, THREAD_GET_CONTEXT, THREAD_SET_CONTEXT,
            THREAD_SUSPEND_RESUME,
        };
        // SAFETY: plain calls; a thread is suspended only between its
        // SuspendThread and ResumeThread, with nothing allocated between.
        unsafe {
            let (me, process) = (GetCurrentThreadId(), GetCurrentProcessId());
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
            if snapshot == INVALID_HANDLE_VALUE {
                return;
            }
            let mut threads = Vec::new();
            let mut entry = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..std::mem::zeroed() };
            let mut more = Thread32First(snapshot, &mut entry) != 0;
            while more {
                if entry.th32OwnerProcessID == process && entry.th32ThreadID != me {
                    threads.push(entry.th32ThreadID);
                }
                more = Thread32Next(snapshot, &mut entry) != 0;
            }
            CloseHandle(snapshot);
            let mut context: CONTEXT = std::mem::zeroed();
            for id in threads {
                let thread = OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_SET_CONTEXT, 0, id);
                if thread.is_null() {
                    continue;
                }
                if SuspendThread(thread) != u32::MAX {
                    context.ContextFlags = CONTEXT_DEBUG_REGISTERS_AMD64;
                    if GetThreadContext(thread, &mut context) != 0 {
                        // Ln, RWn = 01 (writes), LENn = 11 (8 bytes), for up to
                        // four addresses.
                        context.Dr7 &= !0xffff_00ff;
                        for (n, &address) in addresses.iter().take(4).enumerate() {
                            match n {
                                0 => context.Dr0 = address as u64,
                                1 => context.Dr1 = address as u64,
                                2 => context.Dr2 = address as u64,
                                _ => context.Dr3 = address as u64,
                            }
                            context.Dr7 |= 1 << (2 * n) | 0b01 << (16 + 4 * n) | 0b11 << (18 + 4 * n);
                        }
                        context.Dr6 = 0;
                        SetThreadContext(thread, &context);
                    }
                    ResumeThread(thread);
                }
                CloseHandle(thread);
            }
        }
    }

    /// Where `at` is: in the title, in a loaded module, or neither.
    fn place(at: usize) -> Option<String> {
        use windows_sys::Win32::System::LibraryLoader::{
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW, GetModuleHandleExW,
        };
        let (base, size) = (super::IMAGE[0].load(Relaxed), super::IMAGE[1].load(Relaxed));
        if at >= base && at < base + size {
            return Some(format!("title+{:#x}", at - base));
        }
        let mut module = std::ptr::null_mut();
        // SAFETY: asks which module holds an address; no reference taken.
        let found = unsafe {
            GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, at as *const u16, &mut module)
        } != 0;
        if !found {
            return None;
        }
        let mut name = [0u16; 260];
        // SAFETY: the module just found, and a buffer of its length.
        let n = unsafe { GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) } as usize;
        let path = String::from_utf16_lossy(&name[..n]);
        let file = path.rsplit('\\').next().unwrap_or(&path).to_owned();
        Some(format!("{file}+{:#x}", at - module as usize))
    }

    fn run() {
        loop {
            std::thread::sleep(std::time::Duration::from_millis(250));
            let slot = ASKED.swap(0, Relaxed);
            if slot == 0 {
                continue;
            }
            FOUND.store(0, Relaxed);
            ARMED.store(slot, Relaxed);
            // The whole 32-byte record, 8 bytes a watch: which part of it a
            // write changed is said too.
            arm(&[slot, slot + 8, slot + 16, slot + 24]);
            // Armed until the fallback finds this slot unmarked (every write
            // before that is caught, the last one is the one it missed), or
            // 20 s.
            for _ in 0..200 {
                std::thread::sleep(std::time::Duration::from_millis(100));
                if FOUND.load(Relaxed) == slot {
                    break;
                }
            }
            let found = FOUND.swap(0, Relaxed) == slot;
            arm(&[]);
            ARMED.store(0, Relaxed);
            let hits = std::mem::take(&mut *HITS.lock().unwrap_or_else(|e| e.into_inner()));
            if hits.is_empty() {
                tracing::info!(slot = format_args!("{slot:#x}"), "renderer port 2 trace: no write to the slot in 20 s");
            }
            let n = hits.len();
            for (i, hit) in hits.iter().enumerate().skip(n.saturating_sub(16)) {
                let at = place(hit.rip).unwrap_or_else(|| format!("{:#x}", hit.rip));
                let callers: Vec<String> = hit.stack.iter().filter_map(|&w| place(w)).take(8).collect();
                let line = format!("write {}/{n} bytes +{} thread {} after {at} callers {}", i + 1, hit.part, hit.thread, callers.join(" < "));
                if found && i + 1 == n {
                    tracing::warn!(slot = format_args!("{slot:#x}"), %line, "renderer port 2 trace: CONFIRMED the last write before the fallback found the slot unmarked (the store is the instruction before `after`)");
                } else {
                    tracing::info!(slot = format_args!("{slot:#x}"), found, %line, "renderer port 2 trace: a write to the watched slot");
                }
            }
            // Let the slot's next miss be another one.
            std::thread::sleep(std::time::Duration::from_secs(1));
            let _ = ASKED.swap(0, Relaxed);
        }
    }
}

/// Where `address` is: in the title's image, or a module and the place in it
/// (none: code of no module, such as our stubs near the title).
fn place(address: usize) -> String {
    let (base, size) = (IMAGE[0].load(Relaxed), IMAGE[1].load(Relaxed));
    if address >= base && address < base + size {
        return format!("title+{:#x}", address - base);
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::LibraryLoader::{GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW, GetModuleHandleExW};
        let mut module = std::ptr::null_mut();
        let mut path = [0u16; 260];
        // SAFETY: an address, no name; plain queries.
        unsafe {
            let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
            if GetModuleHandleExW(flags, address as *const u16, &mut module) != 0 {
                let len = GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32) as usize;
                let path = String::from_utf16_lossy(&path[..len]);
                let file = path.rsplit('\\').next().unwrap_or("?").to_string();
                return format!("{file}+{:#x}", address - module as usize);
            }
        }
    }
    format!("{address:#x} (no module)")
}

/// A name for the last writer of a block: its instruction at `rip`, and for
/// one outside the title the title's code that called it, if the word on top
/// of its stack (`top`) is in the title.
fn writer_name(rip: usize, top: usize) -> String {
    static NAMES: std::sync::Mutex<Option<std::collections::HashMap<(usize, usize), String>>> = std::sync::Mutex::new(None);
    if rip == 0 {
        return "not known (no fault on its block)".into();
    }
    let (base, size) = (IMAGE[0].load(Relaxed), IMAGE[1].load(Relaxed));
    let inside = |a: usize| a >= base && a < base + size;
    let top = if inside(rip) || !inside(top) { 0 } else { top };
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    names
        .get_or_insert_with(Default::default)
        .entry((rip, top))
        .or_insert_with(|| if top == 0 { place(rip) } else { format!("{} called from {}", place(rip), place(top)) })
        .clone()
}

/// The runtime's own `memcpy` and `memmove` ([`import`]).
static REAL: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];

/// Since the last line: the title's copies into the marked heap, records they
/// marked; of the copies, those that begin half into a slot, and the view
/// records they put half into one (issue #301: the ready tables of
/// +0x4d9f200 are 16-byte aligned, and a record not on a slot's start is
/// none of the slot model's).
static COPIES: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// What the title's import of `name` (bound to `address`) is bound to: with
/// the switch, its `memcpy` and `memmove` mark the view records they copy
/// into the heap (the fallback of run port2-2 found ~250 view records a
/// frame on 16 pages that the six stores had not told of, the last writers
/// of their blocks the runtime's `memcpy` among them).
pub fn import(name: &str, address: usize) -> usize {
    let (which, ours) = match name {
        "memcpy" => (0, copy as *const () as usize),
        "memmove" => (1, shift as *const () as usize),
        _ => return address,
    };
    if !on() {
        return address;
    }
    REAL[which].store(address, Relaxed);
    ours
}

type Copy = unsafe extern "system-unwind" fn(*mut u8, *const u8, usize) -> *mut u8;

unsafe extern "system-unwind" fn copy(to: *mut u8, from: *const u8, n: usize) -> *mut u8 {
    // SAFETY: the title's copy, by the function it asked for.
    unsafe { copied(to, from, n, REAL[0].load(Relaxed)) }
}

unsafe extern "system-unwind" fn shift(to: *mut u8, from: *const u8, n: usize) -> *mut u8 {
    // SAFETY: as above.
    unsafe { copied(to, from, n, REAL[1].load(Relaxed)) }
}

/// The slots of a heap `len` bytes long that a copy over its bytes
/// `[lo, hi)` writes into, whose first word (a view record's tag) lies in the
/// heap: the slot the copy begins in too, since a copy may rewrite a record's
/// later words (its address, its size) and leave the tag as it was. Counting
/// only the slots whose first word the copy wrote missed 95 view records a
/// frame of 101 the fallback found (a retail game, its boat scene).
fn slots_touched(len: u64, lo: u64, hi: u64) -> std::ops::Range<u64> {
    lo / 32..hi.div_ceil(32).min(len.saturating_sub(4) / 32 + 1).max(lo / 32)
}

/// # Safety
/// `real` copies as `memcpy` does; the rest are the title's.
#[inline]
unsafe fn copied(to: *mut u8, from: *const u8, n: usize, real: usize) -> *mut u8 {
    // SAFETY: the host's function, noted by `import` before the title ran.
    let real: Copy = unsafe { std::mem::transmute(real) };
    // SAFETY: by the caller.
    let out = unsafe { real(to, from, n) };
    let len = MARKS.len.load(Acquire);
    if len != 0 && n != 0 {
        let start = MARKS.start.load(Relaxed);
        let (lo, hi) = ((to as u64).max(start), (to as u64 + n as u64).min(start + len));
        if lo < hi {
            COPIES[0].fetch_add(1, Relaxed);
            let half = !(to as u64).wrapping_sub(start).is_multiple_of(32);
            COPIES[2].fetch_add(u64::from(half), Relaxed);
            let mut marked = 0;
            for slot in slots_touched(len, lo - start, hi - start) {
                let at = start + slot * 32;
                // SAFETY: inside the heap (`slots_touched`); the copy wrote
                // at least one of the slot's bytes.
                if unsafe { (at as *const u32).read_unaligned() } == crate::descriptor::VIEW_TAG {
                    mark_slot(slot as usize);
                    marked += 1;
                }
            }
            COPIES[1].fetch_add(marked, Relaxed);
            if half {
                // View records half into a slot: counted, not marked.
                let mut at = start + (lo - start).div_ceil(16) * 16;
                let mut halves = 0;
                while at + 4 <= hi {
                    // SAFETY: as above.
                    if (at - start) % 32 == 16 && unsafe { (at as *const u32).read_unaligned() } == crate::descriptor::VIEW_TAG {
                        halves += 1;
                    }
                    at += 16;
                }
                COPIES[3].fetch_add(halves, Relaxed);
            }
        }
    }
    out
}

/// Marks slot `slot` of the marked heap (in it: checked by the caller).
#[inline]
fn mark_slot(slot: usize) {
    // SAFETY: the maps are leaked, as long as the length says.
    unsafe {
        (*MARKS.slots.load(Relaxed).add(slot)).store(1, Release);
        (*MARKS.chunks.load(Relaxed).add(slot / CHUNK)).store(1, Release);
    }
}

/// Our own calls' marks since the last line.
static MARKED_BY_US: AtomicU64 = AtomicU64::new(0);
/// Since the last line: slots taken, takings, nanoseconds taking.
static TAKEN: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
/// Since the last line, of the fallback: pages looked at whole, view records
/// no mark told of, other records changed (not views), view records told and
/// not taken yet; nanoseconds.
/// and of the view records no mark told of, those of draws' tables.
pub(crate) static CHECKED: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
/// Since the start: view records the fallback found that no mark told of.
static MISSED_ALL: AtomicU64 = AtomicU64::new(0);
/// Since the start: the missed records by the place that last faulted on their block.
static WRITERS: std::sync::Mutex<std::collections::BTreeMap<String, u64>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
/// Since the start: slots taken, of them marked by our calls; pages checked.
static ALL: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

/// With the frame line: what port #2 did per frame over `frames`.
pub(crate) fn line(frames: f64) {
    if !on() {
        return;
    }
    let [taken, takings, ns] = [0, 1, 2].map(|i| TAKEN[i].swap(0, Relaxed));
    let ours = MARKED_BY_US.swap(0, Relaxed);
    let [pages, missed, other, pending, check_ns, tabled] = [0, 1, 2, 3, 4, 5].map(|i| CHECKED[i].swap(0, Relaxed));
    let copies = [0, 1, 2, 3].map(|i| COPIES[i].swap(0, Relaxed));
    ALL[0].fetch_add(taken, Relaxed);
    ALL[1].fetch_add(ours, Relaxed);
    ALL[2].fetch_add(pages, Relaxed);
    if !working() {
        tracing::info!("renderer port 2 (VICTORY_PORT_DESCRIPTORS=1): not working, no store of the title's was patched");
        return;
    }
    let writers = {
        let by = WRITERS.lock().unwrap_or_else(|e| e.into_inner());
        let mut v: Vec<(&String, &u64)> = by.iter().collect();
        v.sort_by(|a, b| b.1.cmp(a.1));
        v.iter().take(6).map(|(w, n)| format!("{w} {n}")).collect::<Vec<_>>().join(", ")
    };
    tracing::info!(
        "renderer port 2 (VICTORY_PORT_DESCRIPTORS=1) per frame: {:.0} slots told (of them {:.0} marked by our calls, the rest by the title's {} patched stores) in {:.1} takings, {:.3} ms taking; \
         of the title's memcpy/memmove calls into the heap {:.0}, {:.0} records they marked, {:.1} of the calls half into a slot with {:.1} view records half into one; fallback: {:.1} pages looked at whole, {:.2} view records no store told of ({:.2} of them of draws' tables), {:.0} other records changed, {:.1} told and not taken yet, {:.2} ms; \
         since the start: {} slots told ({} by our calls), {} pages looked at, {} view records missed; their writers: {}",
        taken as f64 / frames,
        ours as f64 / frames,
        IMAGE[2].load(Relaxed),
        takings as f64 / frames,
        ns as f64 / 1e6 / frames,
        copies[0] as f64 / frames,
        copies[1] as f64 / frames,
        copies[2] as f64 / frames,
        copies[3] as f64 / frames,
        pages as f64 / frames,
        missed as f64 / frames,
        tabled as f64 / frames,
        other as f64 / frames,
        pending as f64 / frames,
        check_ns as f64 / 1e6 / frames,
        ALL[0].load(Relaxed),
        ALL[1].load(Relaxed),
        ALL[2].load(Relaxed),
        MISSED_ALL.load(Relaxed),
        if writers.is_empty() { "none".into() } else { writers }
    );
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_copy_into_a_record_marks_the_slot_it_begins_in() {
        // Whole records.
        assert_eq!(super::slots_touched(1024, 64, 128), 2..4);
        // Into a record's later words only (its tag left as it was).
        assert_eq!(super::slots_touched(1024, 72, 96), 2..3);
        // Over the end of one record and the start of the next.
        assert_eq!(super::slots_touched(1024, 48, 72), 1..3);
        // One byte.
        assert_eq!(super::slots_touched(1024, 1023, 1024), 31..32);
        // A heap whose last slot holds no whole tag.
        assert_eq!(super::slots_touched(1026, 1024, 1026), 32..32);
    }

    use super::*;

    #[test]
    fn marks_layout_is_what_the_stores_read() {
        assert_eq!(size_of::<Marks>(), victory_loader_marks_len());
        assert_eq!(std::mem::offset_of!(Marks, start), 0);
        assert_eq!(std::mem::offset_of!(Marks, len), 8);
        assert_eq!(std::mem::offset_of!(Marks, slots), 16);
        assert_eq!(std::mem::offset_of!(Marks, chunks), 24);
    }

    /// `victory_loader::descriptor_sites::MARKS_LEN` (no dependency on the loader).
    fn victory_loader_marks_len() -> usize {
        32
    }

    /// The marked heap is one for the process: its tests take turns, each
    /// with none adopted (a failed one may have left its own).
    fn one_heap() -> std::sync::MutexGuard<'static, ()> {
        static ONE_HEAP: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let one = ONE_HEAP.lock().unwrap_or_else(|e| e.into_inner());
        MARKS.len.store(0, Release);
        *ADOPTED.write().unwrap_or_else(|e| e.into_inner()) = None;
        one
    }

    /// Slots marked as the stores mark them, and by our calls, come out once
    /// each, as runs; outside the heap nothing is marked.
    #[test]
    fn marked_slots_are_taken_once_as_runs() {
        let _one = one_heap();
        let start = 0x1000_0000u64;
        assert!(adopt_now(start, 1000));
        assert!(adopted(start) && !adopted(start + 32));
        let store = |slot: usize| {
            let a = ADOPTED.read().unwrap();
            let a = a.as_ref().unwrap();
            a.slots[slot].store(1, Release);
            a.chunks[slot / CHUNK].store(1, Release);
        };
        store(5);
        mark(start + 6 * 32 + 7);
        mark(start + 300 * 32);
        store(999);
        mark(start - 32);
        mark(start + 1000 * 32);
        assert_eq!(take(start).unwrap(), [(5, 2), (300, 1), (999, 1)]);
        assert_eq!(take(start).unwrap(), []);
        assert!(take(start + 32).is_none());
        let_go(start);
        mark(start + 5 * 32);
        assert!(take(start).is_none());
        assert_eq!(MARKS.len.load(Relaxed), 0);
    }

    /// Pages the watch told of for a heap that went are not looked at in the
    /// next marked heap: outside it they made ranges that end before they
    /// begin (`sync_heaps` underflowed on them).
    #[test]
    fn a_heap_that_goes_leaves_no_pages_to_check() {
        let _one = one_heap();
        let page = crate::watch::PAGE;
        let (old, new) = (0x2000_0000usize, 0x3000_0000usize);
        assert!(adopt_now(old as u64, 4096));
        asked(&[(old, old + 2 * page)]);
        let_go(old as u64);
        assert!(adopt_now(new as u64, 4096));
        assert_eq!(to_check(0x7e57_0001), []);
        asked(&[(new + 100, new + 200)]);
        assert_eq!(to_check(0x7e57_0002), [new]);
        let_go(new as u64);
    }
}
