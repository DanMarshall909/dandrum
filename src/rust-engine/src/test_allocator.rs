use std::alloc::{GlobalAlloc, Layout};
use std::cell::Cell;

use crate::script_memory::{ScriptAllocator, is_from_pool};

/// The program's own allocator, counting what it asks of the system.
pub struct CountingAllocator;

thread_local! {
    static IS_TRACKING: Cell<bool> = const { Cell::new(false) };
    static ALLOCATION_COUNT: Cell<usize> = const { Cell::new(0) };
}

#[global_allocator]
static GLOBAL_ALLOCATOR: CountingAllocator = CountingAllocator;

fn count(block: *mut u8) -> *mut u8 {
    if IS_TRACKING.get() && !is_from_pool(block) {
        ALLOCATION_COUNT.set(ALLOCATION_COUNT.get() + 1);
    }
    block
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(unsafe { ScriptAllocator.alloc(layout) })
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count(unsafe { ScriptAllocator.alloc_zeroed(layout) })
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { ScriptAllocator.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count(unsafe { ScriptAllocator.realloc(ptr, layout, new_size) })
    }
}

pub fn count_current_thread_allocations(work: impl FnOnce()) -> usize {
    ALLOCATION_COUNT.set(0);
    IS_TRACKING.set(true);
    work();
    IS_TRACKING.set(false);
    ALLOCATION_COUNT.with(Cell::get)
}
