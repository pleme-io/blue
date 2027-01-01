//! The coroutine words under the names blue writes. The evaluator registers
//! them with dashes, which a blue name cannot hold.

use tatara_lisp_eval::Interpreter;

const NAMES: [(&str, &str); 3] = [
    ("coroutine_resume", "coroutine-resume"),
    ("coroutine_yield", "coroutine-yield"),
    ("coroutine_done?", "coroutine-done?"),
];

pub fn install<H: 'static>(interp: &mut Interpreter<H>) {
    for (ours, theirs) in NAMES {
        if let Some(word) = interp.lookup_global(theirs) {
            interp.define_global(ours, word);
        }
    }
}
