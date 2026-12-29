//! Memory in browsers. Rust's allocator asks for as little as it needs, often a
//! single page of 64 KB, and Chrome takes longer for each step the more a game
//! already has: some milliseconds with a few hundred megabytes. Hundreds of such
//! steps made games stop for seconds, so this takes larger ones.

use std::alloc::{GlobalAlloc, Layout, System};
use std::arch::wasm32::memory_size;

/// How much of what a game has already comes on top with each step.
const SHARE: usize = 16;
const PAGE: usize = 64 * 1024;
const LEAST: usize = 2 * 1024 * 1024;
/// Phones give a page only so much, so a step does not waste a lot of it.
const MOST: usize = 32 * 1024 * 1024;

struct LargeSteps;

#[global_allocator]
static MEMORY: LargeSteps = LargeSteps;

/// Does something that may need more memory. If it did, more than that comes in
/// one go: the allocator keeps what is given back to it, as no page can be
/// returned to the browser.
unsafe fn with_room(run: impl FnOnce() -> *mut u8) -> *mut u8 {
    let before = memory_size(0);
    let made = run();
    let pages = memory_size(0);
    if pages != before && !made.is_null() {
        let step = (pages * PAGE / SHARE).clamp(LEAST, MOST);
        if let Ok(layout) = Layout::from_size_align(step, 8) {
            let room = System.alloc(layout);
            if !room.is_null() {
                System.dealloc(room, layout);
            }
        }
    }
    made
}

unsafe impl GlobalAlloc for LargeSteps {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        with_room(|| System.alloc(layout))
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        with_room(|| System.alloc_zeroed(layout))
    }

    unsafe fn realloc(&self, old: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        with_room(|| System.realloc(old, layout, size))
    }

    unsafe fn dealloc(&self, old: *mut u8, layout: Layout) {
        System.dealloc(old, layout);
    }
}
