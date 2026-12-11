use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

thread_local! {
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn program(defs: usize, shift: usize) -> String {
    let mut text: String = (0..defs)
        .map(|i| {
            format!(
                "{}def f{i}(x)\n  [x + {i}, \"s\", :k, f{i}(x - 1)]\nend\n\n",
                " ".repeat(shift)
            )
        })
        .collect();
    text.push_str("def main()\n  f0(1)\nend\n");
    text
}

#[test]
fn same_form_agrees_with_comparing_sexps_and_builds_nothing() {
    let a = blue_lang_syntax::parse_program_tree(&program(300, 0)).expect("parses");
    let b = blue_lang_syntax::parse_program_tree(&program(300, 2)).expect("parses");
    let other = blue_lang_syntax::parse_program_tree("def g(y)\n  [y, :q]\nend\n").expect("parses");
    assert_ne!(a[0].span, b[0].span);
    let before = ALLOCS.with(Cell::get);
    let all_same = a
        .iter()
        .zip(&b)
        .all(|(x, y)| blue_lang_syntax::same_form(x, y));
    let differs = blue_lang_syntax::same_form(&a[0], &other[0]);
    assert_eq!(ALLOCS.with(Cell::get), before);
    assert!(all_same);
    assert!(!differs);
    for (x, y) in a
        .iter()
        .zip(&b)
        .chain(a.iter().zip(&other))
        .chain(a.iter().zip(a.iter().skip(1)))
    {
        assert_eq!(
            blue_lang_syntax::same_form(x, y),
            x.to_sexp() == y.to_sexp()
        );
    }
}
