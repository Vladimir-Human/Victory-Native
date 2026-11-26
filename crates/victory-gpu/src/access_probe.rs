//! Diagnostics for first CPU accesses after an eager GPU copy-back.
use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock, RwLock, RwLockReadGuard};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_PRIVATE, MEMORY_BASIC_INFORMATION, PAGE_NOACCESS, PAGE_READWRITE,
    VirtualProtect, VirtualQuery,
};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

const PAGE: usize = 4096;
type Range = (usize, usize);

static RANGES: OnceLock<Vec<Range>> = OnceLock::new();

fn ranges() -> &'static [Range] {
    RANGES.get_or_init(|| {
        let Some(value) = std::env::var_os("VICTORY_CPU_ACCESS_PROBE") else {
            return Vec::new();
        };
        let parsed: Option<Vec<_>> = value.to_str().and_then(|value| {
            value
                .split(',')
                .map(|range| {
                    let (at, len) = range.split_once('+')?;
                    let hex = |s: &str| usize::from_str_radix(s.trim_start_matches("0x"), 16).ok();
                    let (at, len) = (hex(at)?, hex(len)?);
                    let end = at.checked_add(len)?;
                    let first = at.checked_add(PAGE - 1)? / PAGE * PAGE;
                    let end = end / PAGE * PAGE;
                    (first < end && end - first <= 64 << 20).then_some((first, end))
                })
                .collect()
        });
        match parsed {
            Some(parsed) => {
                tracing::info!(
                    ?parsed,
                    "CPU access probe: full pages only; eager copy-back stays enabled"
                );
                parsed
            }
            None => {
                tracing::warn!(
                    "CPU access probe expects comma-separated hexadecimal address+length ranges"
                );
                Vec::new()
            }
        }
    })
}

fn overlaps(start: usize, end: usize) -> bool {
    ranges().iter().any(|&(a, b)| a < end && start < b)
}

#[derive(Default)]
struct Probe {
    armed: BTreeMap<usize, bool>,
    sites: BTreeMap<(usize, usize, u32, usize), u64>,
    counts: BTreeMap<usize, Counts>,
}

#[derive(Default)]
struct Counts {
    covered: u64,
    skipped: u64,
    expired: u64,
    opened: u64,
    failed: u64,
}
static PROBE: Mutex<Option<Probe>> = Mutex::new(None);
static COPY_IO: RwLock<()> = RwLock::new(());

/// Keeps pages open until the runtime's copy or kernel read returns.
pub(crate) fn copy_io(src: usize, dst: usize, len: usize) -> Option<RwLockReadGuard<'static, ()>> {
    if len == 0
        || !(overlaps(src, src.saturating_add(len)) || overlaps(dst, dst.saturating_add(len)))
    {
        return None;
    }
    // The armer only tries for its write lock. It never queues behind
    // a reader, so copy_mapped can call read while holding this lock.
    let io = COPY_IO.read().unwrap_or_else(|e| e.into_inner());
    open(src, len, false, false);
    open(dst, len, false, false);
    Some(io)
}

fn protect(page: usize, flags: u32) -> bool {
    let mut old = 0;
    // SAFETY: the OS validates the address and writes the previous protection to old.
    unsafe { VirtualProtect(page as *const _, PAGE, flags, &mut old) != 0 }
}

fn private_writable(page: usize) -> bool {
    let mut info = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: VirtualQuery fills a live output structure.
    (unsafe { VirtualQuery(page as *const _, &mut info, size_of_val(&info)) } != 0)
        && info.State == MEM_COMMIT
        && info.Type == MEM_PRIVATE
        && info.Protect == PAGE_READWRITE
}

pub(crate) fn landed(completed: &[Range], pending: &[Range]) {
    if !completed.iter().any(|&(a, b)| overlaps(a, b)) {
        return;
    }
    let mapping = crate::watch::title_memory_reading_now();
    let io = COPY_IO.try_write();
    let can_arm = mapping.is_some() && io.is_ok();
    crate::watch::install();
    let mut probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    let probe = probe.get_or_insert_with(Default::default);
    for &(from, to) in completed {
        for &(start, end) in ranges() {
            let from = from.max(start).div_ceil(PAGE) * PAGE;
            let to = to.min(end) / PAGE * PAGE;
            let counts = probe.counts.entry(start).or_default();
            for page in (from..to).step_by(PAGE) {
                if !can_arm || pending.iter().any(|&(a, b)| a < page + PAGE && page < b) {
                    counts.skipped += 1;
                    continue;
                }
                if probe.armed.get(&page) == Some(&true) {
                    continue;
                }
                if private_writable(page) && protect(page, PAGE_NOACCESS) {
                    probe.armed.insert(page, true);
                    counts.covered += 1;
                } else {
                    counts.skipped += 1;
                }
            }
        }
    }
}

/// Ends the observation for pages reused or opened by a runtime memory operation.
pub(crate) fn open(start: usize, len: usize, expired: bool, forget: bool) {
    let end = start.saturating_add(len);
    if !overlaps(start, end) {
        return;
    }
    let mut probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(probe) = probe.as_mut() else { return };
    let first = start / PAGE * PAGE;
    let pages: Vec<_> = probe
        .armed
        .range(first..end)
        .map(|(&p, &armed)| (p, armed))
        .collect();
    for (page, armed) in pages {
        if armed {
            let region = ranges()
                .iter()
                .find(|&&(a, b)| a <= page && page < b)
                .unwrap()
                .0;
            let counts = probe.counts.entry(region).or_default();
            if !protect(page, PAGE_READWRITE) {
                counts.failed += 1;
                continue;
            }
            if expired {
                counts.expired += 1;
            } else {
                counts.opened += 1;
            }
        }
        if forget {
            probe.armed.remove(&page);
        } else {
            probe.armed.insert(page, false);
        }
    }
}

pub(crate) fn fault(address: usize, rip: usize, kind: usize) -> bool {
    if kind > 1 {
        return false;
    }
    let Some(&(region, _)) = RANGES
        .get()
        .into_iter()
        .flatten()
        .find(|&&(a, b)| a <= address && address < b)
    else {
        return false;
    };
    let page = address / PAGE * PAGE;
    let mut probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(probe) = probe.as_mut() else {
        return false;
    };
    match probe.armed.get(&page).copied() {
        Some(true) => {
            if !protect(page, PAGE_READWRITE) {
                probe.counts.entry(region).or_default().failed += 1;
                return false;
            }
            probe.armed.insert(page, false);
            // SAFETY: the OS returns the calling thread's ID.
            let thread = unsafe { GetCurrentThreadId() };
            *probe.sites.entry((region, rip, thread, kind)).or_default() += 1;
            true
        }
        // A competing fault or runtime open may already have restored it.
        Some(false) => private_writable(page),
        None => false,
    }
}

pub(crate) fn report() {
    let Some((counts, sites)) = ({
        let mut probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
        probe
            .as_mut()
            .map(|p| (std::mem::take(&mut p.counts), std::mem::take(&mut p.sites)))
    }) else {
        return;
    };
    for (
        region,
        Counts {
            covered,
            skipped,
            expired,
            opened,
            failed,
        },
    ) in counts
    {
        tracing::info!(
            region = format_args!("{region:#x}"),
            covered,
            skipped,
            expired,
            opened,
            failed,
            "CPU access probe pages"
        );
    }
    for ((region, rip, thread, kind), pages) in sites {
        let (base, size) = crate::port_descriptors::title_image();
        let title_rva = rip.checked_sub(base).filter(|&offset| offset < size);
        tracing::info!(
            region = format_args!("{region:#x}"),
            rip = format_args!("{rip:#x}"),
            ?title_rva,
            thread,
            kind,
            pages,
            page_bytes = pages * PAGE as u64,
            "CPU access probe first touch"
        );
    }
}
