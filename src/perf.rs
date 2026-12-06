//! JEI's own time per frame, for `/jei perf`: its frame hook and its screen draw hooks, summed.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
static NANOS: AtomicU64 = AtomicU64::new(0);
static FRAMES: AtomicU64 = AtomicU64::new(0);
static WORST: AtomicU64 = AtomicU64::new(0);
/// Adds the time from its start to its drop; `frame` counts a frame (the per-frame hook).
pub(crate) struct Timer(std::time::Instant, bool);
impl Timer {
    pub(crate) fn start(frame: bool) -> Self {
        Timer(std::time::Instant::now(), frame)
    }
}
impl Drop for Timer {
    fn drop(&mut self) {
        let n = self.0.elapsed().as_nanos() as u64;
        NANOS.fetch_add(n, Relaxed);
        WORST.fetch_max(n, Relaxed);
        if self.1 {
            FRAMES.fetch_add(1, Relaxed);
        }
    }
}
/// Parts of the above, for `/jei perf`: the list's item draws, the screen's extra-area query.
pub(crate) static ITEMS: AtomicU64 = AtomicU64::new(0);
pub(crate) static AREAS: AtomicU64 = AtomicU64::new(0);
pub(crate) fn add(part: &AtomicU64, since: std::time::Instant) {
    part.fetch_add(since.elapsed().as_nanos() as u64, Relaxed);
}
/// (frames, total ns, worst single hook ns, items ns, areas ns) since the last call, then reset.
pub(crate) fn take() -> (u64, u64, u64, u64, u64) {
    (
        FRAMES.swap(0, Relaxed),
        NANOS.swap(0, Relaxed),
        WORST.swap(0, Relaxed),
        ITEMS.swap(0, Relaxed),
        AREAS.swap(0, Relaxed),
    )
}
