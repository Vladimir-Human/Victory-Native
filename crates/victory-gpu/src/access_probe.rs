//! Diagnostics for first CPU accesses after an eager GPU copy-back.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, OnceLock, RwLock, RwLockReadGuard};
use std::time::{Duration, Instant};
use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_IMAGE, MEM_PRIVATE, MEMORY_BASIC_INFORMATION, PAGE_NOACCESS, PAGE_READWRITE,
    VirtualProtect, VirtualQuery,
};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

const PAGE: usize = 4096;
const FULL_BYTES: usize = 2 << 20;

fn full_mode() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| crate::switch::on("VICTORY_CPU_ACCESS_PROBE_FULL_2MB"))
}
const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);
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
                    "CPU access probe: up to two full pages per region per second; eager copy-back stays enabled"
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
    armed: BTreeMap<usize, usize>,
    full: BTreeMap<usize, usize>,
    restored_full: BTreeMap<usize, usize>,
    restored: BTreeSet<usize>,
    sampling: BTreeMap<usize, (Instant, usize)>,
    counts: BTreeMap<usize, Counts>,
}

#[derive(Default)]
struct Counts {
    covered: u64,
    skipped: u64,
    expired: u64,
    opened: u64,
    failed: u64,
    full_armed: u64,
    full_clean: u64,
    full_censored: u64,
    full_touched: u64,
    full_skipped: u64,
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
    protect_range(page, PAGE, flags)
}

fn protect_range(page: usize, len: usize, flags: u32) -> bool {
    let mut old = 0;
    // SAFETY: the OS validates the address and writes the previous protection to old.
    unsafe { VirtualProtect(page as *const _, len, flags, &mut old) != 0 }
}

fn private_writable(page: usize) -> bool {
    private_writable_range(page, PAGE)
}

fn private_writable_range(page: usize, len: usize) -> bool {
    let mut info = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: VirtualQuery fills a live output structure.
    (unsafe { VirtualQuery(page as *const _, &mut info, size_of_val(&info)) } != 0)
        && info.State == MEM_COMMIT
        && info.Type == MEM_PRIVATE
        && info.Protect == PAGE_READWRITE
        && (info.BaseAddress as usize).saturating_add(info.RegionSize) >= page.saturating_add(len)
}

pub(crate) fn landed(completed: &[Range], pending: &[Range]) {
    if !completed.iter().any(|&(a, b)| overlaps(a, b)) {
        return;
    }
    let now = Instant::now();
    let mut state = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    let probe = state.get_or_insert_with(Default::default);
    for &(start, end) in ranges() {
        if !completed.iter().any(|&(a, b)| a < end && start < b) {
            continue;
        }
        if end - start == FULL_BYTES && full_mode() {
            probe.arm_full(start, end, completed, pending);
            continue;
        }
        let sample = probe.sampling.entry(start).or_insert((now, 0));
        if now < sample.0 {
            continue;
        }
        sample.0 = now + SAMPLE_INTERVAL;
        let count = (end - start) / PAGE;
        let first = sample.1;
        sample.1 = (first + 1) % count;
        let candidates = [first, (first + count / 2) % count];
        let mapping = crate::watch::title_memory_reading_now();
        let io = COPY_IO.try_write();
        let can_arm = mapping.is_some() && io.is_ok();
        let counts = probe.counts.entry(start).or_default();
        let mut active = probe.armed.range(start..end).count();
        for index in candidates.into_iter().take(count.min(2)) {
            let page = start + index * PAGE;
            if !can_arm
                || active >= 2
                || probe.armed.contains_key(&page)
                || !completed
                    .iter()
                    .any(|&(a, b)| a <= page && page + PAGE <= b)
                || pending.iter().any(|&(a, b)| a < page + PAGE && page < b)
            {
                counts.skipped += 1;
                continue;
            }
            crate::watch::install();
            if private_writable(page) && protect(page, PAGE_NOACCESS) {
                probe.armed.insert(page, start);
                probe.restored.remove(&page);
                active += 1;
                counts.covered += 1;
            } else {
                counts.skipped += 1;
            }
        }
    }
}

impl Probe {
    fn arm_full(&mut self, start: usize, end: usize, completed: &[Range], pending: &[Range]) {
        let counts = self.counts.entry(start).or_default();
        if self.full.contains_key(&start)
            || !completed.iter().any(|&(a, b)| a <= start && end <= b)
            || pending.iter().any(|&(a, b)| a < end && start < b)
        {
            counts.full_skipped += 1;
            return;
        }
        let _mapping = crate::watch::title_memory_reading_now();
        let _io = COPY_IO.try_write();
        if _mapping.is_none() || _io.is_err() || !private_writable_range(start, end - start) {
            counts.full_skipped += 1;
            return;
        }
        crate::watch::install();
        if protect_range(start, end - start, PAGE_NOACCESS) {
            self.full.insert(start, end);
            self.restored_full.remove(&start);
            counts.full_armed += 1;
        } else {
            counts.failed += 1;
        }
    }

    fn restore_full(&mut self, start: usize, end: usize) -> bool {
        if !protect_range(start, end - start, PAGE_READWRITE) {
            self.counts.entry(start).or_default().failed += 1;
            return false;
        }
        self.full.remove(&start);
        self.restored_full.insert(start, end);
        true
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
    let full: Vec<_> = probe
        .full
        .range(..end)
        .filter_map(|(&a, &b)| (start < b).then_some((a, b)))
        .collect();
    for (a, b) in full {
        if probe.restore_full(a, b) {
            let counts = probe.counts.entry(a).or_default();
            if expired && start <= a && b <= end {
                counts.full_clean += 1;
            } else {
                counts.full_censored += 1;
            }
        }
    }
    let first = start / PAGE * PAGE;
    let pages: Vec<_> = probe
        .armed
        .range(first..end)
        .map(|(&page, &region)| (page, region))
        .collect();
    for (page, region) in pages {
        let counts = probe.counts.entry(region).or_default();
        if !protect(page, PAGE_READWRITE) {
            counts.failed += 1;
            continue;
        }
        probe.armed.remove(&page);
        probe.restored.insert(page);
        if expired {
            counts.expired += 1;
        } else {
            counts.opened += 1;
        }
    }
    if forget {
        probe.restored_full.retain(|&a, b| a >= end || start >= *b);
        probe.restored.retain(|&page| page < first || page >= end);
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
    let mut state = PROBE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(probe) = state.as_mut() else {
        return false;
    };
    if let Some(&end) = probe.full.get(&region) {
        if !probe.restore_full(region, end) {
            return false;
        }
        probe.counts.entry(region).or_default().full_touched += 1;
    } else if let Some(&armed_region) = probe.armed.get(&page) {
        if !protect(page, PAGE_READWRITE) {
            probe.counts.entry(armed_region).or_default().failed += 1;
            return false;
        }
        probe.armed.remove(&page);
        probe.restored.insert(page);
    } else {
        // A competing fault or runtime open may already have restored it.
        let was_full = probe
            .restored_full
            .get(&region)
            .is_some_and(|&end| address < end);
        return (was_full || probe.restored.contains(&page)) && private_writable(page);
    }
    drop(state);
    let (module, offset) = instruction_site(rip);
    // SAFETY: the OS returns the calling thread's ID.
    let thread = unsafe { GetCurrentThreadId() };
    tracing::info!(
        region = format_args!("{region:#x}"),
        address = format_args!("{address:#x}"),
        rip = format_args!("{rip:#x}"),
        module,
        offset = format_args!("{offset:#x}"),
        thread,
        access = if kind == 0 { "read" } else { "write" },
        page_bytes = PAGE,
        "CPU access probe first touch"
    );
    true
}

fn instruction_site(rip: usize) -> (String, usize) {
    let (base, size) = crate::port_descriptors::title_image();
    if let Some(offset) = rip.checked_sub(base).filter(|&offset| offset < size) {
        return ("title".into(), offset);
    }
    let mut info = MEMORY_BASIC_INFORMATION::default();
    // SAFETY: the OS validates the address and fills the output.
    let found = unsafe { VirtualQuery(rip as *const _, &mut info, size_of_val(&info)) };
    if found == 0 || info.Type != MEM_IMAGE {
        return ("unknown".into(), rip);
    }
    let mut name = [0u16; 512];
    // SAFETY: VirtualQuery found the base of the image containing the RIP.
    let len =
        unsafe { GetModuleFileNameW(info.AllocationBase, name.as_mut_ptr(), name.len() as u32) };
    let path = String::from_utf16_lossy(&name[..len as usize]);
    let module = path
        .rsplit(['\\', '/'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("image");
    (module.into(), rip - info.AllocationBase as usize)
}

pub(crate) fn report() {
    let counts = {
        let mut probe = PROBE.lock().unwrap_or_else(|e| e.into_inner());
        probe
            .as_mut()
            .map(|p| std::mem::take(&mut p.counts))
            .unwrap_or_default()
    };
    for (
        region,
        Counts {
            covered,
            skipped,
            expired,
            opened,
            failed,
            full_armed,
            full_clean,
            full_censored,
            full_touched,
            full_skipped,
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
            full_armed,
            full_clean,
            full_censored,
            full_touched,
            full_skipped,
            "CPU access probe pages"
        );
    }
}
