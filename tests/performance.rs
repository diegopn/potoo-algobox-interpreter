use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use potoo_algobox_interpreter::parse;

struct CountingAllocator;

static ALLOCATED_BYTES: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATED_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCATED_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCATED_BYTES.fetch_add(size, Ordering::Relaxed);
        unsafe { System.realloc(pointer, layout, size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn parsing_large_text_does_not_duplicate_source_lines() {
    let content = "a".repeat(5 * 1024 * 1024);
    let source = format!("VARIABLES\nDEBUT_ALGORITHME\nAFFICHER \"{content}\"\nFIN_ALGORITHME\n");
    drop(content);

    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
    let program = parse(&source).expect("large text should parse");
    let allocated = ALLOCATED_BYTES.load(Ordering::Relaxed);
    std::hint::black_box(program);

    assert!(
        allocated < source.len() * 3,
        "parsing allocated {allocated} bytes for a {} byte source; expected fewer than 3x input size",
        source.len()
    );
}
