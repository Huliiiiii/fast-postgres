use std::alloc::{GlobalAlloc, Layout};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use mimalloc::MiMalloc;

static REQUESTS: AtomicU64 = AtomicU64::new(0);
static REQUESTED_BYTES: AtomicU64 = AtomicU64::new(0);

fn record(ptr: *mut u8, size: usize) -> *mut u8 {
    if !ptr.is_null() {
        REQUESTS.fetch_add(1, Relaxed);
        REQUESTED_BYTES.fetch_add(size as u64, Relaxed);
    }
    ptr
}

struct CountingAllocator;

// SAFETY: All operations use the same allocator. Recording a request only
// updates atomics, so it cannot allocate recursively or unwind.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: Forward the caller's valid layout unchanged.
        record(unsafe { MiMalloc.alloc(layout) }, layout.size())
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: Forward the caller's valid layout unchanged.
        record(unsafe { MiMalloc.alloc_zeroed(layout) }, layout.size())
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: MiMalloc owns the block and receives the original arguments.
        record(unsafe { MiMalloc.realloc(ptr, layout, new_size) }, new_size)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: MiMalloc allocated this block with the supplied layout.
        unsafe { MiMalloc.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL_ALLOCATOR: CountingAllocator = CountingAllocator;

pub(super) struct Allocations {
    pub(super) requests: u64,
    pub(super) requested_bytes: u64,
}

impl Allocations {
    pub(super) fn snapshot() -> Self {
        Self {
            requests: REQUESTS.load(Relaxed),
            requested_bytes: REQUESTED_BYTES.load(Relaxed),
        }
    }

    pub(super) fn since_start(self) -> Self {
        let end = Self::snapshot();
        Self {
            requests: end.requests - self.requests,
            requested_bytes: end.requested_bytes - self.requested_bytes,
        }
    }
}
