//! Memory for scripts on the audio thread. The Rhai interpreter takes memory as it runs
//! and cannot be told where from, so the program's allocator serves it from a pool that
//! was reserved for the script, for as long as the script runs. Everything else gets the
//! system's memory as before.
//!
//! What a script leaves in its pool, such as its state, may be given back by any thread
//! that owns the script then: a block knows its pool by its address.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ptr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// Room for a block full of events to be read, changed and passed on.
pub(crate) const POOL_BYTES: usize = 1 << 20;
/// How many scripts can be ready at once, over all patches.
pub(crate) const POOLS: usize = 64;
const REGION: Layout = match Layout::from_size_align(POOL_BYTES * POOLS, 4096) {
    Ok(layout) => layout,
    Err(_) => panic!("the region has a layout"),
};
const SMALLEST: usize = 16;
/// Blocks are powers of two, from the smallest to half a pool.
const SIZES: usize = (POOL_BYTES / SMALLEST).trailing_zeros() as usize;
/// How much from before the script ran it may give back at most, as when a table that
/// was made with it grows. The audio thread does not give it to the system.
const MOST_KEPT: usize = 64;

/// All pools in one piece, taken when the first script is made and kept from then on.
static POOL_REGION: OnceLock<Region> = OnceLock::new();
static TAKEN: [AtomicBool; POOLS] = [const { AtomicBool::new(false) }; POOLS];

struct Region(*mut u8);
// SAFETY: each pool in it is used by one owner at a time.
unsafe impl Send for Region {}
unsafe impl Sync for Region {}

thread_local! {
    /// The pool of the script that this thread runs, or null.
    static CURRENT: Cell<*mut Pool> = const { Cell::new(ptr::null_mut()) };
}

/// The start of a pool's memory. The blocks follow.
struct Pool {
    /// For each size the first free block, which holds the address of the next one.
    free: [*mut u8; SIZES],
    /// Where the part begins that no block was made of yet, from the pool's start.
    unused: usize,
    blocks: usize,
    /// Whether the script wanted more than there is.
    is_exceeded: bool,
    kept: [Option<(*mut u8, Layout)>; MOST_KEPT],
}

/// A pool that is one script's own.
pub(crate) struct ScriptMemory {
    index: usize,
}

impl ScriptMemory {
    /// Nothing if as many scripts are ready as there can be.
    pub fn reserve() -> Option<Self> {
        let index = TAKEN
            .iter()
            .position(|is_taken| !is_taken.swap(true, Ordering::Acquire))?;
        let memory = Self { index };
        let pool = memory.pool();
        unsafe {
            // Writing it also makes the system provide it now and not on the audio thread.
            ptr::write_bytes(pool.cast::<u8>(), 0, POOL_BYTES);
            pool.write(Pool {
                free: [ptr::null_mut(); SIZES],
                unused: size_of::<Pool>().next_multiple_of(SMALLEST),
                blocks: 0,
                is_exceeded: false,
                kept: [None; MOST_KEPT],
            });
        }
        Some(memory)
    }

    fn pool(&self) -> *mut Pool {
        // SAFETY: the index is below the number of pools.
        unsafe { region().add(self.index * POOL_BYTES) }.cast()
    }

    /// Does the work with memory from the pool. What it returns must not hold any: it is
    /// for the script's owner alone to give back.
    pub fn run<Answer>(&mut self, work: impl FnOnce() -> Answer) -> Answer {
        struct Return(*mut Pool);
        impl Drop for Return {
            fn drop(&mut self) {
                CURRENT.set(self.0);
            }
        }
        let _return = Return(CURRENT.replace(self.pool()));
        work()
    }

    /// Whether the work has ever wanted more than the pool has. It was given the
    /// system's memory then, which is no way to go on.
    pub fn is_exceeded(&self) -> bool {
        unsafe { (*self.pool()).is_exceeded }
    }
}

impl Drop for ScriptMemory {
    fn drop(&mut self) {
        let pool = self.pool();
        unsafe {
            for (block, layout) in (*pool).kept.iter_mut().filter_map(Option::take) {
                System.dealloc(block, layout);
            }
            // The interpreter may keep something for the whole program that it first made
            // in here. Then the pool is not given to another script.
            if (*pool).blocks == 0 {
                TAKEN[self.index].store(false, Ordering::Release);
            }
        }
    }
}

fn region() -> *mut u8 {
    let made = POOL_REGION.get_or_init(|| Region(unsafe { System.alloc(REGION) }));
    assert!(!made.0.is_null(), "there is no memory for scripts");
    made.0
}

/// The pool that a block is from, or null.
fn pool_of(block: *mut u8) -> *mut Pool {
    let region = POOL_REGION.get().map_or(ptr::null_mut(), |region| region.0);
    let distance = block.addr().wrapping_sub(region.addr());
    if region.is_null() || distance >= REGION.size() {
        return ptr::null_mut();
    }
    unsafe { region.add(distance / POOL_BYTES * POOL_BYTES) }.cast()
}

fn size_index(size: usize) -> usize {
    (size.max(SMALLEST).next_power_of_two() / SMALLEST).trailing_zeros() as usize
}

impl Pool {
    /// Null if there is no room.
    unsafe fn take(pool: *mut Self, layout: Layout) -> *mut u8 {
        let index = size_index(layout.size());
        if layout.align() > SMALLEST || index >= SIZES {
            return ptr::null_mut();
        }
        unsafe {
            let free = (*pool).free[index];
            if !free.is_null() {
                (*pool).free[index] = free.cast::<*mut u8>().read();
                (*pool).blocks += 1;
                return free;
            }
            let start = (*pool).unused;
            let end = start + (SMALLEST << index);
            if end > POOL_BYTES {
                return ptr::null_mut();
            }
            (*pool).unused = end;
            (*pool).blocks += 1;
            pool.cast::<u8>().add(start)
        }
    }

    unsafe fn give_back(pool: *mut Self, block: *mut u8, layout: Layout) {
        let index = size_index(layout.size());
        unsafe {
            block.cast::<*mut u8>().write((*pool).free[index]);
            (*pool).free[index] = block;
            (*pool).blocks -= 1;
        }
    }

    /// Keeps a block of the system's until the script is dropped. False if it cannot.
    unsafe fn keep(pool: *mut Self, block: *mut u8, layout: Layout) -> bool {
        let kept = unsafe { &mut (*pool).kept };
        match kept.iter_mut().find(|place| place.is_none()) {
            Some(place) => {
                *place = Some((block, layout));
                true
            }
            None => false,
        }
    }
}

/// Whether the script that this thread runs has wanted more than its pool has.
pub(crate) fn is_current_exceeded() -> bool {
    let pool = CURRENT.get();
    !pool.is_null() && unsafe { (*pool).is_exceeded }
}

/// Whether a block is from a pool, and was not asked of the system.
#[cfg(test)]
pub(crate) fn is_from_pool(block: *mut u8) -> bool {
    !pool_of(block).is_null()
}

/// The program's allocator.
pub(crate) struct ScriptAllocator;

#[cfg(not(test))]
#[global_allocator]
static ALLOCATOR: ScriptAllocator = ScriptAllocator;

// SAFETY: a block is from the system or from a pool, and goes back to where it is from.
unsafe impl GlobalAlloc for ScriptAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pool = CURRENT.get();
        if pool.is_null() {
            return unsafe { System.alloc(layout) };
        }
        let block = unsafe { Pool::take(pool, layout) };
        if !block.is_null() {
            return block;
        }
        // To refuse would end the program. The interpreter asks `is_current_exceeded`
        // before its next operation and ends the script.
        unsafe {
            (*pool).is_exceeded = true;
            System.alloc(layout)
        }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if CURRENT.get().is_null() {
            return unsafe { System.alloc_zeroed(layout) };
        }
        let block = unsafe { self.alloc(layout) };
        if !block.is_null() {
            unsafe { ptr::write_bytes(block, 0, layout.size()) };
        }
        block
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        let (from, current) = (pool_of(block), CURRENT.get());
        unsafe {
            if !from.is_null() {
                Pool::give_back(from, block, layout);
            } else if current.is_null() || !Pool::keep(current, block, layout) {
                System.dealloc(block, layout);
            }
        }
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let from = pool_of(block);
        if from.is_null() && CURRENT.get().is_null() {
            return unsafe { System.realloc(block, layout, new_size) };
        }
        if !from.is_null() && size_index(layout.size()) == size_index(new_size) {
            return block;
        }
        unsafe {
            let new = self.alloc(Layout::from_size_align_unchecked(new_size, layout.align()));
            if !new.is_null() {
                ptr::copy_nonoverlapping(block, new, layout.size().min(new_size));
                self.dealloc(block, layout);
            }
            new
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_allocator::count_current_thread_allocations;

    fn vector(length: usize) -> Vec<u8> {
        vec![7; length]
    }

    #[test]
    fn work_gets_its_memory_from_the_pool_and_reuses_it() {
        let mut memory = ScriptMemory::reserve().unwrap();
        let mut kept = Vec::new();
        let allocations = count_current_thread_allocations(|| {
            for round in 0..1_000 {
                memory.run(|| {
                    let mut grown: Vec<u64> = (0..5_000).collect();
                    grown.shrink_to(5_000);
                    grown.reserve_exact(1);
                    assert!(grown.iter().copied().eq(0..5_000), "round {round}");
                    assert!(
                        vec![0_u8; 300].iter().all(|byte| *byte == 0),
                        "used memory is cleared"
                    );
                    kept = vector(100);
                });
            }
        });
        assert_eq!(allocations, 0);
        assert!(!memory.is_exceeded());
        assert!(is_from_pool(kept.as_mut_ptr()) && !is_from_pool(vector(1).as_mut_ptr()));
        // What is left is given back here, while no work is done.
        drop(kept);
    }

    #[test]
    fn memory_from_before_is_kept_until_the_pool_goes() {
        let mut memory = ScriptMemory::reserve().unwrap();
        let mut before: Vec<Vec<u8>> = (0..MOST_KEPT + 2).map(|_| vector(50)).collect();
        memory.run(|| {
            before[0].reserve(1_000);
            before.truncate(1);
            assert!(
                is_from_pool(before[0].as_mut_ptr()),
                "it grew into the pool"
            );
        });
        assert_eq!(before[0], vector(50));
        let kept = unsafe { &(*memory.pool()).kept };
        assert!(
            kept.iter().all(Option::is_some),
            "and the rest went to the system"
        );
    }

    #[test]
    fn too_much_is_marked_and_work_goes_on() {
        for too_much in [
            || drop(vector(POOL_BYTES)),
            || drop((0..40).map(|_| vector(POOL_BYTES / 32)).collect::<Vec<_>>()),
            || unsafe {
                let wide = Layout::from_size_align(64, 64).unwrap();
                System.dealloc(ScriptAllocator.alloc_zeroed(wide), wide);
            },
        ] {
            let mut memory = ScriptMemory::reserve().unwrap();
            memory.run(|| {
                assert!(!is_current_exceeded());
                too_much();
                assert!(is_current_exceeded());
            });
            assert!(memory.is_exceeded() && !is_current_exceeded());
        }
    }

    #[test]
    fn a_pool_is_used_again_once_nothing_is_left_in_it() {
        // More than there are, one after another.
        for _ in 0..POOLS * 3 {
            let mut memory = ScriptMemory::reserve().unwrap();
            drop(memory.run(|| vector(10)));
        }
        let mut memory = ScriptMemory::reserve().unwrap();
        let index = memory.index;
        let left = memory.run(|| vector(10));
        drop(memory);
        assert!(
            TAKEN[index].load(Ordering::Acquire),
            "something is left in it"
        );
        assert_eq!(left, vector(10));
        drop(left);
        TAKEN[index].store(false, Ordering::Release);
    }
}
