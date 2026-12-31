use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use potoo_algobox_interpreter::{Host, Interpreter, Value, editor_tokens, parse};

struct QuietHost;

impl Host for QuietHost {
    fn input(&mut self) -> Result<String, String> {
        Err("unexpected input".into())
    }
    fn display(&mut self, _: &Value, _: bool) -> Result<(), String> {
        Ok(())
    }
    fn draw(&mut self, _: &str, _: &[Value]) -> Result<(), String> {
        Ok(())
    }
    fn random_integer(&mut self, lower: i64, _: i64) -> Result<i64, String> {
        Ok(lower)
    }
}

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

    let source = format!("AFFICHER \"{}\" // note", "a".repeat(5 * 1024 * 1024));
    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
    let regions = potoo_algobox_interpreter::editor_regions(&source, &|| false)
        .expect("regions should be available");
    let allocated = ALLOCATED_BYTES.load(Ordering::Relaxed);
    assert_eq!(regions.len(), 2);
    assert!(regions[0].closed);
    assert!(
        allocated < 64 * 1024,
        "editor regions allocated {allocated} bytes"
    );

    let source = format!("AFFICHER \"{}\" AFFICHER 1\n", "é🧮".repeat(250_000));
    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
    let tokens = editor_tokens(&source, &|| false).unwrap();
    let allocated = ALLOCATED_BYTES.load(Ordering::Relaxed);
    assert_eq!(tokens.len(), 3);
    assert!(
        allocated < 64 * 1024,
        "Unicode editor allocated {allocated} bytes"
    );
    assert_eq!(
        source
            .chars()
            .skip(tokens[1].range.start)
            .take(tokens[1].range.len())
            .collect::<String>(),
        "AFFICHER"
    );

    let source = "AFFICHER* 1\n".repeat(1_000);
    // Warm the shared catalog before measuring per-request allocations.
    drop(editor_tokens("AFFICHER* 1", &|| false).unwrap());
    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
    let tokens = editor_tokens(&source, &|| false).unwrap();
    let allocated = ALLOCATED_BYTES.load(Ordering::Relaxed);
    assert_eq!(tokens.len(), 2_000);
    assert_eq!(
        tokens[0].kind,
        potoo_algobox_interpreter::EditorTokenKind::Keyword
    );
    eprintln!("editor token allocations: {allocated} bytes");
    assert!(allocated < 150_000, "editor allocated {allocated} bytes");

    let source = "VARIABLES\ni EST_DU_TYPE NOMBRE\ntotal EST_DU_TYPE NOMBRE\nDEBUT_ALGORITHME\ntotal PREND_LA_VALEUR 0\nPOUR i ALLANT_DE 1 A 10000\nDEBUT_POUR\ntotal PREND_LA_VALEUR total + 1\nFIN_POUR\nFIN_ALGORITHME\n";
    let program = parse(source).unwrap();
    let mut interpreter = Interpreter::new(QuietHost);
    ALLOCATED_BYTES.store(0, Ordering::Relaxed);
    let execution = interpreter.run(&program).unwrap();
    let allocated = ALLOCATED_BYTES.load(Ordering::Relaxed);
    assert_eq!(
        execution.variables.get("total"),
        Some(&Value::Number(10_000.0))
    );
    assert!(
        allocated < 16 * 1024,
        "scalar updates allocated {allocated} bytes"
    );
}
