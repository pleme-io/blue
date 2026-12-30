//! blue's language server.
//!
//! Two layers, deliberately separate:
//!
//! - [`analysis`] — **transport-free**. Source text in, diagnostics /
//!   formatting / hover out, as plain Rust types. Every behaviour is tested by
//!   direct function call.
//! - [`server`] — the JSON-RPC-over-stdio shim. Thin by construction: it
//!   decodes a request, calls into `analysis`, and encodes the reply.
//!
//! An analysis core reachable only through a protocol can be tested only by
//! speaking that protocol, so its tests become slow, awkward and few — and the
//! editor experience is exactly what nobody wants under-tested.
//!
//! ## What this supports
//!
//! Every answer comes from the query engine, [`blue_lang_mondou`]: one
//! parse and one check per document revision, each bidama loaded once per
//! session. `textDocument/didOpen`, `didChange`, `didClose`, push
//! diagnostics, `formatting` (`blue fmt`), `hover`, `completion` (ranked by
//! the resolution tiers, names one `use` away last with the edit that adds
//! it), `definition` (into bidamas), `references`, `rename` with
//! `prepareRename` (refused when the new name would change what any
//! reference means), `documentSymbol`, `workspace/symbol`, `signatureHelp`,
//! `codeAction` (the fixes `blue check` prints, at the finding and on each
//! line they edit; `source.fixAll`, which is
//! `blue check --fix`, and `blueshift: lock invariants`, which types a loose
//! `def` from what its calls showed, [`lock`]), `semanticTokens/full`,
//! `inlayHint` (each top-level
//! expression's value, from live evaluation, [`live`]) — plus **`blue/shift`**, a
//! custom request answering "how far is this shifted, and what is shifting
//! it" ([`shift`]). Blueshift is blue's central model; a model that governs
//! the language and is invisible while you use it is one the author has to
//! hold in their head.
//!
//! **Semantic tokens are how a blue buffer gets colour** ([`tokens`]), and
//! they are the *only* way it does: `docs/NATURALIZE-TREESITTER.md` §2 refuses
//! a hand-authored tree-sitter grammar as a second definition of blue's
//! syntax, so the editor reads the same lexer the compiler does. An editor
//! needs no per-language configuration to consume them.
//!
//! **Diagnostics, quick fixes and names come from the pipeline's check
//! stage** — the same rules, codes, waivers and name table as `blue check`,
//! which the engine calls with a loader answering from its memo. A
//! completion list assembled from a token scan would be worse than none — it
//! suggests names that do not exist — which is why this one reads the
//! checker's table, and locals from the binder grammar's own walker.
//! Semantic tokens classify only what the token stream states outright, and
//! [`tokens`] lists what it therefore declines to guess.

pub mod analysis;
pub mod frame;
pub mod live;
pub mod lock;
pub mod page;
pub mod server;
pub mod shift;
pub mod tokens;

pub use analysis::{
    analyse, analyse_with, complete, diagnostics, hover, hover_of, Analysis, Completion,
    CompletionKind, Declaration, Diagnostic, Hover, LineIndex, Position, QuickFix, Range, Severity,
    TextEdit,
};
pub use blue_lang_mondou::docview;
pub use server::{handle, Response, Server};

/// Where a distribution writes which commit it was built from, and when.
pub const BUILD: &str = "BLUE_BUILD";

/// This blue's version, with the commit and date of its distribution when
/// that says them: two builds of one version differ only there.
#[must_use]
pub fn version() -> String {
    versioned(std::env::var(BUILD).ok().as_deref())
}

fn versioned(build: Option<&str>) -> String {
    let own = build.and_then(|b| b.rsplit(':').next()).map(str::trim);
    match own.filter(|b| !b.is_empty()) {
        Some(b) => format!("{} ({b})", env!("CARGO_PKG_VERSION")),
        None => env!("CARGO_PKG_VERSION").to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::versioned;

    #[test]
    fn a_version_says_the_last_build_named_and_nothing_when_none_is() {
        let v = env!("CARGO_PKG_VERSION");
        assert_eq!(versioned(None), v);
        assert_eq!(versioned(Some("")), v);
        assert_eq!(
            versioned(Some("0ld 2026-01-01:167b61e7 2026-12-29")),
            format!("{v} (167b61e7 2026-12-29)")
        );
    }
}
pub use shift::{shift_of, shift_of_tree, Factor, FactorKind, Rung, Shift};
pub use tokens::{
    encode, legend_modifiers, legend_types, semantic_tokens, SemanticToken, SemanticTokenModifier,
    SemanticTokenType,
};
