//! blue's canonical formatter.
//!
//! **There is no configuration type in this crate, and that is the
//! feature.** blue makes FORM an axis with exactly one way to write a
//! thing; a single option would forfeit both that and the text↔tree
//! bijection a definition's content-addressed identity rests on. So
//! `format_source` takes source and returns source, and there is nowhere
//! to put a knob. The width is a constant, not a parameter.
//!
//! Two laws hold, and they are property-tested rather than asserted:
//!
//! 1. **Idempotence** — `fmt(fmt(s)) == fmt(s)`.
//! 2. **Round-trip** — `parse(fmt(s)) == parse(s)`. Formatting never
//!    changes what a program means.
//!
//! The second is the one that matters. An idempotence test alone is
//! satisfied by a formatter that deletes the whole file, which is exactly
//! how `caixa-fmt` shipped comment loss its proptest structurally could
//! not see — it compared trees that had already dropped trivia.
//!
//! `tests/corpus.rs` holds both, plus comment preservation and the width, over
//! every `.b` file in the repository — the corpus a formatter is actually used
//! on. It exists because the snippet corpus in `tests/laws.rs` stayed green on
//! 2026-09-27 while this formatter refused 31 of blue's 52 files and changed
//! the tree of two more.
//!
//! `tests/every_form.rs` holds the round-trip law over GENERATED programs
//! whose call names are drawn from what the parser lowers to — `define`,
//! `lambda`, `not`, `concat` — and whose forms appear in every position. Both
//! corpora above spell only what someone thought to write, and the printer
//! dispatches on a tree's head; that is how `q = define(zz, 5)` printed
//! `q = zz = 5` with every law green.
//!
//! **The rendering law** (§V.13): *spelling is not semantics*. Where two
//! spellings parse to the same tree, the minimal one is rendered. Where
//! they parse to different trees they are different programs and both
//! survive. So `{a: 1}` is always emitted for a symbol key, `=>` appears only
//! where it is the sole spelling of that tree, and an `else` whose whole body
//! is an `if` is written `elsif`.
//!
//! # The one layout
//!
//! Every rule below is the only behaviour; none is a default.
//!
//! - **Width 80, hard.** A line is longer only when one token cannot be
//!   broken: a string literal (never split), a comment (never rewrapped), or a
//!   trailing comment on code that itself fits. `tests/corpus.rs`'s
//!   `lawful_overflow` states the exception exactly.
//! - **Groups nest and decide independently.** A call, list, map, lambda or
//!   operator chain that fits on the rest of its line stays flat, even inside
//!   a parent that broke.
//! - **A broken call, list or map** puts one element per line, indented one
//!   level (two spaces), and its closer on its own line aligned with the line
//!   that opened it.
//! - **A lambda always breaks**: `fn(x)` ends its line, the body is indented
//!   one level from the line `fn` starts on, and `end` is aligned with that
//!   line. `fn(x) body end` on one line is never rendered, and since blue
//!   compiles only canonical source it never compiles.
//! - **`def`, `if`, `case`, `test`, `defmacro` and `quote` always break**: a
//!   block collapsed onto one line would be a second rendering of one tree.
//! - **A long operator chain** (`&&`, `||`, `+`, `==`, …, one precedence level
//!   at a time) breaks AFTER each operator, the continuation indented one
//!   level. After, not before, because blue ends a statement at a newline: a
//!   line that starts with `&& b` does not parse, and one that starts with
//!   `- b` parses as a new statement, so break-before could not be applied
//!   uniformly and break-after can.
//! - **Vertical rhythm.** Two top-level forms are separated by exactly one
//!   blank line when either spans more than one line; between two one-line
//!   forms (a run of `use(...)`, a run of bindings) the author's blank line is
//!   kept and none is added. Inside a body, a blank line the author left
//!   between statements is kept as exactly one, and never directly after a
//!   block opens or before it closes. A comment block directly above a form
//!   stays attached to it.
//! - **Comments** are placed where a sequence is laid out — top-level forms,
//!   block bodies, call arguments, list and map entries, operator chains: an
//!   own-line comment before the element it preceded, at that element's
//!   indentation; a trailing comment after the element (and its comma); a
//!   comment after the last element on its own line before the closer, at the
//!   inner indentation. One with no such line is refused, naming its line,
//!   rather than dropped.
//!
//! Blank lines and comments are trivia: they are not in the tree, so they
//! cannot change what a program means, and a given source still has exactly
//! one formatting.

pub mod doc;

use std::cell::{Cell, RefCell};

use blue_lang_syntax::render::render_float;
use blue_lang_syntax::{Comment, ParseError, Span, Spanned, SpannedForm, Token, TokenKind};
use doc::{pretty, Doc};
use tatara_lisp::{Atom, Sexp};

/// The one line width. Not configurable — see the module docs.
///
/// 80, the operator's number (2026-09-27). It was 90, and at 90 the corpus
/// carried 44 formatted lines past 80, widest 211.
pub const WIDTH: usize = 80;

/// Format blue source into its canonical form, from the TREE alone.
///
/// No comments and no blank lines — this is the rendering of the program's
/// meaning, which is what the round-trip laws compare. A file a person reads
/// is formatted with [`format_source_lossless`].
pub fn format_source(src: &str) -> Result<String, ParseError> {
    let forms = blue_lang_syntax::parse_program(src)?;
    Ok(format_forms(&forms))
}

/// Why a lossless format could not be produced.
#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    #[error("{0}")]
    Parse(#[from] ParseError),
    /// A comment sits where the one layout has no line to put it.
    ///
    /// Comments are not in the tree — they carry no meaning, and putting them
    /// there would break canonicality, since two programs differing only in a
    /// comment would stop formatting identically. They are placed by POSITION
    /// wherever a sequence is laid out (see the module docs). A comment
    /// anywhere else — between a binding's `=` and its value, inside a `when`
    /// pattern — has no line of its own once the code is re-laid out.
    ///
    /// Refusing is the honest answer for that case. `blue fmt --write` used to
    /// delete every comment silently, and a comment is the one part of a
    /// program a machine cannot reconstruct.
    #[error(
        "refusing to format: {count} comment(s) at line(s) {lines} sit where blue's one \
layout has no line to put them (comments go between the statements of a body, the \
arguments of a call, the entries of a list or map, or after an operator). Move each \
onto its own line above the nearest statement — dropping it silently would lose the \
only part of a program a machine cannot reconstruct."
    )]
    UnplaceableComments { count: usize, lines: String },
    /// The rendering does not carry every `@doc` and `@moduledoc` text the
    /// source does. A tree that lost its documentation must not overwrite the
    /// file that has it.
    #[error("refusing to format: the rendering would lose a `@doc` or `@moduledoc` text")]
    LostDocumentation,
    #[error(
        "refusing to format: the rendering changes what {forms} means, so nothing is written; \
a rendering must lower to the tree it prints"
    )]
    ChangedMeaning { forms: String },
}

fn doc_texts(src: &str) -> Vec<String> {
    lexed(src)
        .map(|toks| doc_texts_in(&toks))
        .unwrap_or_default()
}

fn doc_texts_in(toks: &[blue_lang_syntax::Token]) -> Vec<String> {
    toks.iter()
        .filter_map(|t| match &t.kind {
            TokenKind::Doc { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn lexed(src: &str) -> Result<Vec<blue_lang_syntax::Token>, blue_lang_syntax::LexError> {
    LEXES.with(|n| n.set(n.get() + 1));
    blue_lang_syntax::lex(src)
}

/// How many times this thread's formatter lexed a text.
pub fn lexes() -> usize {
    LEXES.with(Cell::get)
}

/// Format, preserving comments and the author's blank lines.
///
/// **This is what every caller that shows a user their own file uses** —
/// `blue fmt --write` and the LSP's `textDocument/formatting` reply alike.
/// [`format_source`] remains the plain tree rendering, and its only honest
/// callers are the ones comparing trees: the round-trip laws.
///
/// The distinction is not stylistic. The LSP used to reply with
/// [`format_forms`], so formatting `spec/bindings.b` in an editor returned 707
/// bytes for 1010 and deleted all six comments. Two doors to the formatter,
/// one of them fixed. If you are adding a third, it comes through here.
///
/// It renders from the SPANNED tree, which carries a span on every node, and
/// places each comment by where it sat between two nodes. It used to render
/// the comment-free tree and re-interleave comments only between top-level
/// forms, so every comment inside a `def` was refused: 31 of the repository's
/// 52 files on 2026-09-27.
pub fn format_source_lossless(src: &str) -> Result<String, FormatError> {
    if let Some(out) = LAST.with(|l| {
        l.borrow()
            .as_ref()
            .filter(|(text, _)| text == src)
            .map(|(_, out)| out.clone())
    }) {
        return Ok(out);
    }
    let tree = blue_lang_syntax::parse_program_checked(src)?;
    let out = format_tree_lossless(src, &tree)?;
    LAST.with(|l| *l.borrow_mut() = Some((src.to_string(), out.clone())));
    Ok(out)
}

thread_local! {
    static LAST: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
    static RENDERS: Cell<usize> = const { Cell::new(0) };
    static LEXES: Cell<usize> = const { Cell::new(0) };
}

/// How many trees this thread has rendered: what a memo saves is counted here.
pub fn renders() -> usize {
    RENDERS.with(Cell::get)
}

/// [`format_source_lossless`] for a caller that already holds `src`'s tree,
/// so a text parsed once is formatted without parsing it again. `tree` must
/// be the parse of `src`: comments are placed by its spans. A tree without
/// its documentation (every `parse_program*` door but the documented one) has
/// it put back from `src` ([`blue_lang_syntax::doc::redocument`]), and an
/// output that does not carry every doc text of `src` is refused, as a lost
/// comment is.
pub fn format_tree_lossless(src: &str, tree: &[Spanned]) -> Result<String, FormatError> {
    RENDERS.with(|n| n.set(n.get() + 1));
    let written = blue_lang_syntax::try_op::narrow(src, tree.to_vec());
    let tree = blue_lang_syntax::guard::raise(
        src,
        blue_lang_syntax::doc::redocument(
            src,
            blue_lang_syntax::union::raise(blue_lang_syntax::try_op::raise(
                blue_lang_syntax::pattern::raise(written.clone()),
            )),
        ),
    );
    let toks = lexed(src).map_err(ParseError::from)?;
    let r = Renderer::lossless_in(src, &toks);
    let out = r.program(&tree);
    if out != src {
        let moved = blue_lang_syntax::doc::moved(src, &written);
        let kept: Vec<String> = doc_texts_in(&toks)
            .iter()
            .map(|text| blue_lang_syntax::doc::respell(text, &moved))
            .collect();
        if kept != doc_texts(&out) {
            return Err(FormatError::LostDocumentation);
        }
    }
    let mut at: std::collections::BTreeSet<usize> =
        r.unplaced().iter().map(|c| c.span.start).collect();
    at.extend(r.dropped(&out).iter().map(|c| c.span.start));
    let mut lost: Vec<usize> = at.iter().map(|a| line_of(src, *a)).collect();
    lost.extend(
        hidden_comments_in(&toks)
            .into_iter()
            .map(|a| line_of(src, a)),
    );
    if lost.is_empty() {
        if out != src {
            keeps_meaning(src, &written, &out)?;
        }
        return Ok(blue_lang_syntax::shebang::canonical(&out).unwrap_or(out));
    }
    lost.sort_unstable();
    Err(FormatError::UnplaceableComments {
        count: lost.len(),
        lines: lost
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(", "),
    })
}

pub fn keeps_meaning(src: &str, tree: &[Spanned], out: &str) -> Result<(), FormatError> {
    let printed = blue_lang_syntax::parse_program_documented(out);
    let changed = match (
        blue_lang_syntax::lower_documented(tree.to_vec()),
        printed.clone().and_then(blue_lang_syntax::lower_documented),
    ) {
        (Ok(meant), Ok(written)) => changed_forms(src, &meant, &written),
        (Err(_), Err(_)) => match printed {
            Ok(printed) => changed_forms(
                src,
                &blue_lang_syntax::doc::strip(tree.to_vec()),
                &blue_lang_syntax::doc::strip(printed),
            ),
            Err(_) => vec!["the program".to_string()],
        },
        _ => vec!["the program".to_string()],
    };
    if changed.is_empty() {
        return Ok(());
    }
    Err(FormatError::ChangedMeaning {
        forms: changed.join(", "),
    })
}

fn changed_forms(src: &str, meant: &[Spanned], written: &[Spanned]) -> Vec<String> {
    if meant.len() != written.len() {
        return vec!["the program".to_string()];
    }
    meant
        .iter()
        .zip(written)
        .filter(|(m, w)| m.to_sexp() != w.to_sexp())
        .map(|(m, _)| {
            m.as_list()
                .and_then(blue_lang_syntax::scope::defined_name_node)
                .and_then(Spanned::as_symbol)
                .map_or_else(
                    || format!("the form at line {}", line_of(src, m.span.start)),
                    |name| format!("`{name}`"),
                )
        })
        .collect()
}

/// 1-based line number of a byte offset, for error messages.
fn line_of(src: &str, offset: usize) -> usize {
    src.as_bytes()[..offset.min(src.len())]
        .iter()
        .filter(|b| **b == b'\n')
        .count()
        + 1
}

/// How many comments the source carries.
///
/// Counted from the LEXER, not by scanning for `#`: a `#` inside a string
/// literal is not a comment, and a scanner that thought so would refuse to
/// format a perfectly good file.
pub fn comment_count(src: &str) -> usize {
    blue_lang_syntax::comments(src).len() + hidden_comments(src).len()
}

fn hidden_comments(src: &str) -> Vec<usize> {
    lexed(src)
        .map(|toks| hidden_comments_in(&toks))
        .unwrap_or_default()
}

fn hidden_comments_in(toks: &[blue_lang_syntax::Token]) -> Vec<usize> {
    fn walk(toks: &[blue_lang_syntax::Token], at: Option<usize>, out: &mut Vec<usize>) {
        for t in toks {
            match &t.kind {
                TokenKind::Comment(_) => out.extend(at),
                TokenKind::InterpolatedStr { exprs, .. } => {
                    for e in exprs {
                        if let Ok(inner) = lexed(e) {
                            walk(&inner, Some(at.unwrap_or(t.span.start)), out);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(toks, None, &mut out);
    out
}

fn heredoc(word: &str, text: &str) -> Doc {
    let mut d = Doc::text(format!("{word} \"\"\""));
    for line in text.lines() {
        d = d
            .concat(Doc::hardline())
            .concat(Doc::text(line.to_string()));
    }
    d.concat(Doc::hardline()).concat(Doc::text("\"\"\""))
}

/// Render already-parsed forms. Exposed so a caller holding a tree does
/// not have to round-trip through text to print it.
pub fn format_forms(forms: &[Sexp]) -> String {
    let tree: Vec<Spanned> = forms.iter().map(Spanned::from_sexp_synthetic).collect();
    Renderer::tree_only().program(&tree)
}

// ---------------------------------------------------------------------------
// The renderer
// ---------------------------------------------------------------------------

/// Things in source order, found by search. Every element read is counted, and
/// there is no way to one that is not, so a lookup that scans the file shows in
/// [`reads`] whatever it is written with.
mod ordered {
    use std::cell::Cell;

    thread_local! {
        static READS: Cell<usize> = const { Cell::new(0) };
    }

    fn read<T>(x: &T) -> &T {
        READS.with(|n| n.set(n.get() + 1));
        x
    }

    #[cfg(test)]
    pub fn reads() -> usize {
        READS.with(Cell::get)
    }

    pub struct Ordered<T>(Vec<T>);

    impl<T> Ordered<T> {
        pub fn new(items: Vec<T>) -> Self {
            Self(items)
        }

        /// How many elements come before the first one `earlier` refuses.
        pub fn seek(&self, earlier: impl Fn(&T) -> bool) -> usize {
            self.0.partition_point(|x| earlier(read(x)))
        }

        /// The elements before index `at`, the nearest first.
        pub fn before(&self, at: usize) -> impl Iterator<Item = &T> {
            self.0[..at].iter().rev().map(read)
        }

        /// The elements from index `at` on, the nearest first.
        pub fn from(&self, at: usize) -> impl Iterator<Item = &T> {
            self.0[at..].iter().map(read)
        }

        pub fn iter(&self) -> impl DoubleEndedIterator<Item = &T> {
            self.0.iter().map(read)
        }
    }

    impl<T> std::ops::Index<usize> for Ordered<T> {
        type Output = T;
        fn index(&self, i: usize) -> &T {
            read(&self.0[i])
        }
    }
}

use ordered::Ordered;

/// The source's trivia, and which of it has been placed.
///
/// A tree-only renderer has none: empty source, no comments, no tokens, and
/// every position question answers "nothing here".
struct Renderer<'s> {
    src: &'s str,
    comments: Ordered<Comment>,
    /// One flag per comment. Each placement marks its comment; anything left
    /// unmarked after rendering had no line and is refused. Placement is
    /// counted, not assumed — that is what makes "no comment is lost" a fact
    /// the formatter checks rather than a property it hopes for.
    used: RefCell<Vec<bool>>,
    /// Every non-trivia token, in order: what "the keyword after this body"
    /// and "the token before this statement" are measured against.
    toks: Ordered<Token>,
    /// Inside a quote, where `"\n"` stays a string, so a probe reads there.
    quoted: Cell<bool>,
}

/// One line-shaped thing in a laid-out sequence: an own-line comment, or an
/// element with the trailing comment on its last line.
struct Unit {
    kind: UnitKind,
    start: usize,
    end: usize,
    trailing: Option<usize>,
}

enum UnitKind {
    Comment(usize),
    Item(usize),
}

/// A sequence's comments distributed onto its elements.
struct Units {
    /// A trailing comment on the line that OPENS the sequence — `def f(x) # …`,
    /// `[ # …`, `else # …`.
    head_trailing: Option<usize>,
    units: Vec<Unit>,
}

impl<'s> Renderer<'s> {
    fn tree_only() -> Renderer<'static> {
        Renderer {
            src: "",
            comments: Ordered::new(Vec::new()),
            used: RefCell::new(Vec::new()),
            toks: Ordered::new(Vec::new()),
            quoted: Cell::new(false),
        }
    }

    fn lossless_in(src: &'s str, lexed: &[blue_lang_syntax::Token]) -> Self {
        let toks = lexed
            .iter()
            .filter(|t| !t.is_trivia() && t.kind != TokenKind::Eof)
            .cloned()
            .collect();
        let comments = blue_lang_syntax::comments_in(src, lexed);
        Renderer {
            src,
            used: RefCell::new(vec![false; comments.len()]),
            comments: Ordered::new(comments),
            toks: Ordered::new(toks),
            quoted: Cell::new(false),
        }
    }

    fn dropped(&self, out: &str) -> Vec<&Comment> {
        let mut have: Vec<String> = blue_lang_syntax::comments(out)
            .into_iter()
            .map(|c| c.text.trim_end().to_string())
            .collect();
        let want: Vec<&Comment> = self.comments.iter().collect();
        if want
            .iter()
            .map(|c| c.text.trim_end())
            .eq(have.iter().map(String::as_str))
        {
            return Vec::new();
        }
        let missing: Vec<&Comment> = want
            .iter()
            .copied()
            .filter(|c| match have.iter().position(|h| h == c.text.trim_end()) {
                Some(i) => {
                    have.swap_remove(i);
                    false
                }
                None => true,
            })
            .collect();
        if missing.is_empty() {
            want
        } else {
            missing
        }
    }

    fn unplaced(&self) -> Vec<&Comment> {
        let used = self.used.borrow();
        self.comments
            .iter()
            .zip(used.iter())
            .filter(|(_, u)| !**u)
            .map(|(c, _)| c)
            .collect()
    }

    /// Does this span point into the source being formatted?
    fn real(&self, sp: Span) -> bool {
        !self.src.is_empty() && !sp.is_synthetic() && sp.end <= self.src.len()
    }

    /// Claim every unplaced comment starting in `[lo, hi)`, in order.
    fn take(&self, lo: usize, hi: usize) -> Vec<usize> {
        if lo >= hi {
            return Vec::new();
        }
        let mut used = self.used.borrow_mut();
        let mut out = Vec::new();
        for i in self.comments_from(lo, hi) {
            if !used[i] {
                used[i] = true;
                out.push(i);
            }
        }
        out
    }

    /// The comments starting in `[lo, hi)`, by index.
    fn comments_from(&self, lo: usize, hi: usize) -> std::ops::Range<usize> {
        self.comments.seek(|c| c.span.start < lo)..self.comments.seek(|c| c.span.start < hi)
    }

    fn probe<T>(&self, build: impl FnOnce() -> T) -> T {
        let saved = self.used.borrow().clone();
        let out = build();
        *self.used.borrow_mut() = saved;
        out
    }

    fn has_comments(&self, lo: usize, hi: usize) -> bool {
        let used = self.used.borrow();
        self.comments_from(lo, hi).any(|i| !used[i])
    }

    /// End of the last token that ends at or before `pos`, an opening `(`
    /// skipped — the header a body follows. A statement written `(a + b)` has
    /// the span of `a + b`; its `(` is not the header.
    fn prev_end(&self, pos: usize) -> usize {
        self.toks
            .before(self.toks.seek(|t| t.span.end <= pos))
            .find(|t| t.kind != TokenKind::LParen)
            .map_or(0, |t| t.span.end)
    }

    /// Start of the first token at or after `pos`, a closing `)` skipped — the
    /// keyword (`end`, `else`, `when`) a body runs up to.
    fn next_start(&self, pos: usize) -> usize {
        self.toks
            .from(self.toks.seek(|t| t.span.start < pos))
            .find(|t| t.kind != TokenKind::RParen)
            .map_or(self.src.len(), |t| t.span.start)
    }

    /// Did the author leave a blank line between `a` and `b`?
    fn blank_between(&self, a: usize, b: usize) -> bool {
        a < b
            && self
                .src
                .get(a..b)
                .is_some_and(|s| s.bytes().filter(|c| *c == b'\n').count() > 1)
    }

    fn byte_at(&self, i: usize) -> Option<u8> {
        self.src.as_bytes().get(i).copied()
    }

    /// Where the `end` closing `s` starts, when `s`'s source ends with one.
    fn closer(&self, s: &Spanned) -> Option<usize> {
        if !self.real(s.span) || s.span.end < 3 {
            return None;
        }
        let at = s.span.end - 3;
        (self.src.get(at..s.span.end) == Some("end")).then_some(at)
    }

    /// The inside of a bracketed node: after its opener, before its closer.
    fn inside(&self, s: &Spanned, open: u8, close: u8) -> (usize, usize) {
        if !self.real(s.span) || s.span.end == 0 {
            return (0, 0);
        }
        let lo = if self.byte_at(s.span.start) == Some(open) {
            s.span.start + 1
        } else {
            s.span.start
        };
        let hi = if self.byte_at(s.span.end - 1) == Some(close) {
            s.span.end - 1
        } else {
            s.span.end
        };
        (lo, hi)
    }

    fn comment_text(&self, i: usize) -> String {
        self.comments[i].text.trim_end().to_string()
    }

    /// An own-line comment. The group around it cannot be flat.
    fn own_line(&self, i: usize) -> Doc {
        Doc::comment(self.comment_text(i)).concat(Doc::break_parent())
    }

    /// A trailing comment. Whatever follows it must start a new line, or the
    /// comment would swallow it.
    fn trailing(&self, i: usize) -> Doc {
        let mut t = String::from(" ");
        t.push_str(&self.comment_text(i));
        Doc::comment(t).concat(Doc::break_parent())
    }

    /// Distribute the comments of `[lo, hi)` onto the elements at `spans`.
    ///
    /// Each gap between two elements is claimed here; the inside of an element
    /// is left to the element's own rendering. A comment with code before it on
    /// its line trails the element before it (or the line that opened the
    /// sequence); one alone on its line becomes its own unit.
    fn units(&self, lo: usize, hi: usize, spans: &[Span]) -> Units {
        let mut out = Units {
            head_trailing: None,
            units: Vec::with_capacity(spans.len()),
        };
        let mut prev = lo;
        for (k, sp) in spans.iter().enumerate() {
            if self.real(*sp) {
                let gap = self.take(prev, sp.start);
                self.place(gap, &mut out);
                out.units.push(Unit {
                    kind: UnitKind::Item(k),
                    start: sp.start,
                    end: sp.end,
                    trailing: None,
                });
                prev = prev.max(sp.end);
            } else {
                out.units.push(Unit {
                    kind: UnitKind::Item(k),
                    start: prev,
                    end: prev,
                    trailing: None,
                });
            }
        }
        let gap = self.take(prev, hi);
        self.place(gap, &mut out);
        out
    }

    fn place(&self, gap: Vec<usize>, out: &mut Units) {
        for ci in gap {
            let c = &self.comments[ci];
            if !c.own_line {
                match out.units.last_mut() {
                    Some(u) if u.trailing.is_none() && matches!(u.kind, UnitKind::Item(_)) => {
                        u.trailing = Some(ci);
                        u.end = c.span.end;
                        continue;
                    }
                    None if out.head_trailing.is_none() => {
                        out.head_trailing = Some(ci);
                        continue;
                    }
                    // A second trailing comment for one line has nowhere to
                    // trail; it becomes its own line, which is stable.
                    _ => {}
                }
            }
            out.units.push(Unit {
                kind: UnitKind::Comment(ci),
                start: c.span.start,
                end: c.span.end,
                trailing: None,
            });
        }
    }

    // ---- top level ------------------------------------------------------

    fn program(&self, forms: &[Spanned]) -> String {
        let raised = blue_lang_syntax::union::raise(blue_lang_syntax::try_op::raise(
            blue_lang_syntax::pattern::raise(forms.to_vec()),
        ));
        let forms = raised.as_slice();
        let spans: Vec<Span> = forms.iter().map(|f| f.span).collect();
        let mut u = self.units(0, self.src.len(), &spans);
        // Nothing precedes the first form, so a "head" comment is just a line.
        if let Some(c) = u.head_trailing.take() {
            u.units.insert(
                0,
                Unit {
                    kind: UnitKind::Comment(c),
                    start: self.comments[c].span.start,
                    end: self.comments[c].span.end,
                    trailing: None,
                },
            );
        }

        // Each unit rendered alone, at column 0, so that "spans more than one
        // line" is a fact about the output rather than a guess.
        let rendered: Vec<(String, bool)> = u
            .units
            .iter()
            .map(|unit| match unit.kind {
                UnitKind::Comment(c) => (self.comment_text(c), false),
                UnitKind::Item(k) => {
                    let body = pretty(&self.stmt(&forms[k]), WIDTH);
                    let multi = body.contains('\n');
                    let text = match unit.trailing {
                        Some(c) => {
                            let mut t = body;
                            t.push(' ');
                            t.push_str(&self.comment_text(c));
                            t
                        }
                        None => body,
                    };
                    (text, multi)
                }
            })
            .collect();

        let mut out = String::new();
        for (i, unit) in u.units.iter().enumerate() {
            if i > 0 {
                let prev = &u.units[i - 1];
                let author = self.blank_between(prev.end, unit.start);
                let blank = match prev.kind {
                    UnitKind::Comment(_) => author,
                    UnitKind::Item(_) => {
                        // The form this unit leads: itself, or the form below
                        // the comment block it opens.
                        let next_multi = u.units[i..]
                            .iter()
                            .zip(&rendered[i..])
                            .find(|(x, _)| matches!(x.kind, UnitKind::Item(_)))
                            .is_some_and(|(_, (_, m))| *m);
                        author || rendered[i - 1].1 || next_multi
                    }
                };
                out.push('\n');
                if blank {
                    out.push('\n');
                }
            }
            out.push_str(&rendered[i].0);
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out
    }

    // ---- block bodies ---------------------------------------------------

    /// The statements of a body. `(begin a b …)` is how the parser spells two
    /// or more; a one-element `begin` did not come from a body (the parser
    /// never makes one), so it stays a single statement.
    fn statements<'t>(&self, b: &'t Spanned) -> Vec<&'t Spanned> {
        match &b.form {
            SpannedForm::List(items)
                if items.len() >= 3 && items[0].as_symbol() == Some("begin") =>
            {
                items[1..].iter().collect()
            }
            _ => vec![b],
        }
    }

    /// A block body: the header's trailing comment, then `lead` and the
    /// statements, nested one level. `lead` is a hard line for a block, and a
    /// soft `line` for a lambda, which may stay on one line.
    fn body(&self, b: &Spanned, hi: Option<usize>, lead: Doc) -> Doc {
        let stmts = self.statements(b);
        let (lo, hi) = if self.real(b.span) {
            let lo = self.prev_end(b.span.start);
            let last = stmts.last().map_or(b.span.start, |s| s.span.end);
            (lo, hi.unwrap_or_else(|| self.next_start(last)))
        } else {
            (0, 0)
        };
        // An empty body is `nil`, placed after any comments the body holds —
        // the parser gave it a zero-width span where the body began.
        let spans: Vec<Span> = if matches!(b.form, SpannedForm::Nil) && b.span.start == b.span.end {
            vec![if self.real(b.span) {
                Span::new(hi, hi)
            } else {
                b.span
            }]
        } else {
            stmts.iter().map(|s| s.span).collect()
        };
        let u = self.units(lo, hi, &spans);
        let docs: Vec<Doc> = stmts.iter().map(|s| self.stmt(s)).collect();
        let mut head = Doc::nil();
        if let Some(c) = u.head_trailing {
            head = self.trailing(c);
        }
        head.concat(lead.concat(self.lines(&u, &docs)).nest(2))
    }

    /// Statements one per line, the author's blank lines kept as one.
    fn lines(&self, u: &Units, docs: &[Doc]) -> Doc {
        let mut out = Doc::nil();
        for (i, unit) in u.units.iter().enumerate() {
            if i > 0 {
                out = out.concat(Doc::hardline());
                if self.blank_between(u.units[i - 1].end, unit.start) {
                    out = out.concat(Doc::hardline());
                }
            }
            out = out.concat(match unit.kind {
                UnitKind::Comment(c) => self.own_line(c),
                UnitKind::Item(k) => {
                    let d = docs[k].clone();
                    match unit.trailing {
                        Some(c) => d.concat(self.trailing(c)),
                        None => d,
                    }
                }
            });
        }
        out
    }

    // ---- bracketed sequences --------------------------------------------

    /// `open a, b, c close`: flat if it fits, else one element per line with
    /// the closer on its own line.
    fn seq(&self, open: &str, close: &str, u: &Units, docs: Vec<Doc>) -> Doc {
        if u.units.is_empty() && u.head_trailing.is_none() {
            let mut t = String::from(open);
            t.push_str(close);
            return Doc::text(t);
        }
        let total = docs.len();
        let mut inner = Doc::nil();
        let mut seen = 0;
        let mut sep: Option<Doc> = None;
        for unit in &u.units {
            if let Some(s) = sep.take() {
                inner = inner.concat(s);
            }
            match unit.kind {
                UnitKind::Comment(c) => {
                    inner = inner.concat(self.own_line(c));
                    sep = Some(Doc::hardline());
                }
                UnitKind::Item(k) => {
                    seen += 1;
                    inner = inner.concat(docs[k].clone());
                    if seen < total {
                        inner = inner.concat(Doc::text(","));
                    }
                    sep = Some(match unit.trailing {
                        Some(c) => {
                            inner = inner.concat(self.trailing(c));
                            Doc::hardline()
                        }
                        None => Doc::line(),
                    });
                }
            }
        }
        let mut d = Doc::text(open.to_string());
        if let Some(c) = u.head_trailing {
            d = d.concat(self.trailing(c));
        }
        d.concat(Doc::softline().concat(inner).nest(2))
            .concat(Doc::softline())
            .concat(Doc::text(close.to_string()))
            .group()
    }

    fn word_list(&self, s: &Spanned, items: &[Spanned]) -> Option<Doc> {
        use blue_lang_syntax::words::{writable, Flavor};
        let flavor = match items.first().map(|i| &i.form) {
            Some(SpannedForm::Atom(Atom::Str(_))) => Flavor::Strings,
            Some(SpannedForm::Atom(Atom::Keyword(_))) => Flavor::Keywords,
            _ => return None,
        };
        let texts: Vec<&str> = items
            .iter()
            .map(|i| match (&i.form, flavor) {
                (SpannedForm::Atom(Atom::Str(t)), Flavor::Strings)
                | (SpannedForm::Atom(Atom::Keyword(t)), Flavor::Keywords) => Some(t.as_str()),
                _ => None,
            })
            .collect::<Option<_>>()?;
        let words = writable(flavor, &texts)?;
        if self.real(s.span) && self.has_comments(s.span.start, s.span.end) {
            return None;
        }
        let mut inner = Doc::nil();
        for (k, w) in words.iter().enumerate() {
            if k > 0 {
                inner = inner.concat(Doc::line());
            }
            inner = inner.concat(Doc::text((*w).to_string()));
        }
        let mut open = String::from(flavor.sigil());
        open.push('[');
        Some(
            Doc::text(open)
                .concat(Doc::softline().concat(inner).nest(2))
                .concat(Doc::softline())
                .concat(Doc::text("]"))
                .group(),
        )
    }

    fn seq_of(&self, open: &str, close: &str, items: &[Spanned], lo: usize, hi: usize) -> Doc {
        if let [only] = items {
            if matches!(only.form, SpannedForm::Atom(_) | SpannedForm::Nil)
                && !self.has_comments(lo, hi)
            {
                return Doc::text(open.to_string())
                    .concat(self.expr(only, 0))
                    .concat(Doc::text(close.to_string()));
            }
        }
        let mut spans: Vec<Span> = Vec::new();
        let mut docs = Vec::new();
        for item in items {
            let kwargs = item.as_list().filter(|l| {
                l.first().and_then(Spanned::as_symbol) == Some(blue_lang_syntax::LOWERED_KWARGS)
            });
            match kwargs.and_then(|l| self.spread_entries(&l[1..])) {
                Some((s, d)) => {
                    spans.extend(s);
                    docs.extend(d);
                }
                None => {
                    spans.push(item.span);
                    docs.push(self.expr(item, 0));
                }
            }
        }
        let u = self.units(lo, hi, &spans);
        self.seq(open, close, &u, docs)
    }

    // ---- statements -----------------------------------------------------

    /// An attribute's line, the comments between it and its form, then the form.
    fn attribute(&self, head: Doc, attribute: Span, form: &Spanned) -> Doc {
        let mut doc = head;
        if self.real(attribute) && self.real(form.span) {
            for c in self.take(attribute.end, form.span.start) {
                doc = doc.concat(Doc::hardline()).concat(self.own_line(c));
            }
        }
        doc.concat(Doc::hardline()).concat(self.stmt(form))
    }

    /// Render `s` where the parser reads a STATEMENT: a program's top level
    /// and a block body. The one form that exists only here is the binding.
    ///
    /// `(define x 5)` renders `x = 5` at statement position. Without that arm
    /// it printed `define(x, 5)` — which re-parses to the same tree, so every
    /// round-trip law passed while `fmt --write` rewrote every binding in the
    /// spec files. Anywhere else it must stay the call, because `x = 5` is not
    /// an expression: the two positions are two renderers, not one with a
    /// guess.
    fn stmt(&self, s: &Spanned) -> Doc {
        if let Some(w) = blue_lang_syntax::doc::waive(s) {
            let mut head = Doc::text("@waive ")
                .concat(self.expr(w.code, 0))
                .concat(Doc::text(", "))
                .concat(atom(&tatara_lisp::Atom::Str(w.why.to_string())));
            if let Some(until) = w.until {
                head = head
                    .concat(Doc::text(", "))
                    .concat(atom(&tatara_lisp::Atom::Str(until.to_string())));
            }
            return self.attribute(head, w.attribute, w.form);
        }
        if let Some(p) = blue_lang_syntax::doc::proof(s) {
            let mut doc = Doc::text(format!("@proof :{}", p.mode));
            if let Some(why) = p.why {
                doc = doc
                    .concat(Doc::text(", "))
                    .concat(atom(&tatara_lisp::Atom::Str(why.to_string())));
            }
            return self.attribute(doc, p.attribute, p.form);
        }
        if let Some((text, def)) = blue_lang_syntax::doc::documented(s) {
            return heredoc("@doc", text)
                .concat(Doc::hardline())
                .concat(self.stmt(def));
        }
        if let Some(text) = blue_lang_syntax::doc::moduledoc_text(s) {
            return heredoc("@moduledoc", text);
        }
        if let SpannedForm::List(items) = &s.form {
            if items.len() == 3
                && items[0].as_symbol() == Some("define")
                && items[1].as_symbol().is_some_and(|n| {
                    n != LINE_BREAK
                        && !blue_lang_syntax::is_reserved_word(n)
                        && blue_lang_syntax::qualified(n).is_none()
                })
            {
                return Doc::text(items[1].as_symbol().unwrap_or("_").to_string())
                    .concat(Doc::text(" = "))
                    .concat(self.expr(&items[2], 0));
            }
            if items.len() == 3
                && items[0].as_symbol() == Some(blue_lang_syntax::pattern::LOWERED_BIND)
            {
                return self
                    .expr(&items[1], 0)
                    .concat(Doc::text(" = "))
                    .concat(self.expr(&items[2], 0));
            }
        }
        self.expr(s, 0)
    }

    // ---- expressions ----------------------------------------------------

    /// Render `s`, parenthesizing if its precedence is below `min_prec`.
    fn expr(&self, s: &Spanned, min_prec: u8) -> Doc {
        match &s.form {
            SpannedForm::Nil => Doc::text("nil"),
            SpannedForm::Atom(a) => atom(a),
            SpannedForm::List(items) if items.is_empty() => Doc::text("()"),

            // The quasiquote family. These are STRUCTURAL variants, not
            // lists, and the formatter used to have no arm for them at all —
            // they fell through the catch-all and rendered as nothing.
            SpannedForm::Quasiquote(inner) => Doc::text("quote")
                .concat(self.within(true, || self.body(inner, self.closer(s), Doc::hardline())))
                .concat(Doc::hardline())
                .concat(Doc::text("end")),
            SpannedForm::Unquote(x) | SpannedForm::UnquoteSplice(x) => {
                Doc::text(if matches!(s.form, SpannedForm::Unquote(_)) {
                    "unquote("
                } else {
                    "unquote_splice("
                })
                .concat(self.within(false, || self.expr(x, 0)))
                .concat(Doc::text(")"))
            }
            // `'x` has no blue surface syntax yet; render the tatara form so it
            // is visible rather than silently dropped.
            SpannedForm::Quote(inner) => Doc::text("'").concat(self.expr(inner, 0)),

            SpannedForm::List(items) => self.list(s, items, min_prec),
        }
    }

    fn list(&self, s: &Spanned, items: &[Spanned], min_prec: u8) -> Doc {
        let head = items[0].as_symbol();
        if items.len() == 2 && matches!(items[0].form, SpannedForm::Quasiquote(_)) {
            let d = parenthesize_below(
                self.expr(&items[1], 0)
                    .concat(Doc::text(" |> ("))
                    .concat(self.expr(&items[0], 0))
                    .concat(Doc::text(")")),
                min_prec,
                0,
            );
            if self.probe(|| self.spells_back(s, &d)) {
                return d;
            }
        }
        if head.is_some_and(|h| pipe_built(h, items.len()))
            && self.probe(|| self.spells_back(s, &self.piped(items, min_prec)))
        {
            return self.piped(items, min_prec);
        }
        match head {
            // (if c t [e])
            Some("if") if items.len() == 3 || items.len() == 4 => {
                return self
                    .if_parts(s, "if")
                    .concat(Doc::hardline())
                    .concat(Doc::text("end"))
            }
            Some(blue_lang_syntax::guard::RETURN) if items.len() <= 2 => {
                let d = match items.get(1) {
                    Some(v) if !matches!(v.form, SpannedForm::Nil) => {
                        Doc::text("return ").concat(self.expr(v, 0))
                    }
                    _ => Doc::text("return"),
                };
                return parenthesize_below(d, min_prec, 0);
            }
            Some("try" | "blue-ensure") => {
                if let Some(d) = self.rescue_form(s, min_prec) {
                    return d;
                }
            }
            Some(n) if n == blue_lang_syntax::LOWERED_FIELD && items.len() == 3 => {
                if let Some(field) = items[2].as_keyword().filter(|k| plain_field(k)) {
                    let d = self
                        .expr(&items[1], 12)
                        .concat(Doc::text(format!(".{field}")));
                    return d;
                }
            }
            Some("get") if items.len() == 3 && blue_lang_syntax::is_index_key(&items[2]) => {
                return self.index_or_call(s, items, &items[1], &items[2], true);
            }
            Some("nth") if items.len() == 3 && !blue_lang_syntax::is_index_key(&items[1]) => {
                return self.index_or_call(s, items, &items[2], &items[1], false);
            }
            Some("apply") if items.len() >= 3 => {
                let head_ok = is_call_head(&items[1]);
                let spellable = head_ok
                    && !items[2..].iter().any(|a| {
                        a.as_symbol()
                            .is_some_and(blue_lang_syntax::is_reserved_word)
                    });
                if spellable {
                    return self.splat_call(s, items);
                }
                if items.len() >= 4
                    && self.probe(|| self.spells_back(s, &self.piped(items, min_prec)))
                {
                    return self.piped(items, min_prec);
                }
                if head_ok {
                    return self.splat_call(s, items);
                }
            }
            Some("begin" | "and" | "or" | "not")
                if items.len() >= 2
                    && !(matches!(head, Some("and" | "or")) && items.len() == 3)
                    && !(head == Some("not") && items.len() == 2) =>
            {
                return Doc::text(head.unwrap_or("begin").to_string()).concat(self.args(s, items));
            }
            // (define (name params...) body)
            Some("define") if items.len() == 3 && is_signature(&items[1]) => {
                return self.def_form(s)
            }
            // (define name value) is a BINDING only at statement position,
            // and rendered `name = value` there by `stmt`. Here — inside an
            // expression — it falls through to the call form, `define(x, 5)`,
            // because the parser reads `x = …` only as a statement: rendered
            // as a binding, `q = define(zz, 5)` printed `q = zz = 5`, which
            // does not parse (2026-09-29).
            // (deftest "name" body)
            Some("deftest") if blue_lang_syntax::test_parts(s).is_some() => {
                if let Some(parts) = blue_lang_syntax::test_parts(s) {
                    let mut head = Doc::text(format!("test {}", render_string(parts.name)));
                    if let Some(map) = parts.meta.and_then(blue_lang_syntax::meta_map) {
                        head = head.concat(Doc::text(", ")).concat(self.expr(map, 0));
                    }
                    return self.block(s, head, parts.body);
                }
            }
            // (blue-assert 'expr expr) — print the expression ONCE.
            //
            // The lowering carries it twice (as data and as value) so a
            // failure can name itself. Printing both would be a second
            // rendering of one thing, and would not re-parse.
            //
            // `assert` takes a whole expression, so as an operand it is
            // parenthesized: `(assert a) + b`, not `assert a + b`, which is
            // `assert (a + b)` — a different tree (2026-09-29).
            Some(n) if n == blue_lang_syntax::LOWERED_ASSERT && items.len() == 3 => {
                let d = Doc::text("assert ").concat(self.expr(&items[2], 0));
                return parenthesize_below(d, min_prec, 0);
            }
            Some(n) if n == blue_lang_syntax::LOWERED_ASSERT_PANICS && items.len() == 3 => {
                if let Some([_, _, body]) = items[2].as_list() {
                    let d = Doc::text("assert_panics ").concat(self.expr(body, 0));
                    return parenthesize_below(d, min_prec, 0);
                }
            }
            // (let ((case-subject S)) (cond …)) — a lowered `case`.
            Some("let") if is_case(&s.to_sexp()) => return self.case_form(s),
            // A `concat` chain from string interpolation, rendered back as
            // `"a#{x}b"`.
            //
            // Without this it printed `concat(concat("value: ", x), "")` —
            // correct, re-parses to the same tree, and nothing a person
            // would write. Same trap as the binding: the round-trip laws
            // cannot see it, so the arm has to exist before `fmt --write`
            // touches a file with interpolation in it.
            Some(n) if n == blue_lang_syntax::LOWERED_CONCAT && items.len() == 3 => {
                if let Some(rendered) = interpolation(&s.to_sexp()) {
                    return Doc::text(rendered);
                }
                // A hand-written `concat(a, b)` is not interpolation and
                // stays a call.
            }
            // (lambda (params) body)
            Some("lambda") if items.len() == 3 && is_params(&items[1]) => {
                return self.lambda_form(s, items, min_prec)
            }
            Some(blue_lang_syntax::record::LOWERED_RECORD) => {
                if let Some(record) = blue_lang_syntax::record::record_parts(s) {
                    return self.record_form(s, &record);
                }
            }
            Some(blue_lang_syntax::union::LOWERED_UNION) => {
                if let Some(union) = blue_lang_syntax::union::union_parts(s) {
                    return self.union_form(s, &union);
                }
            }
            // (defmacro name (params) body)
            //
            // Note the shape differs from `define`: the name is a bare
            // symbol at index 1 and the params are a list at index 2,
            // because that is tatara-lisp's own `defmacro` shape and blue
            // registers into the SAME expander rather than a parallel one.
            Some("defmacro") if items.len() == 4 && is_name(&items[1]) && is_params(&items[2]) => {
                let mut head = String::from("defmacro ");
                head.push_str(items[1].as_symbol().unwrap_or("_"));
                let params = items[2].as_list().unwrap_or(&[]);
                let header = Doc::text(head).concat(self.params(params, None));
                return self.block(s, header, &items[3]);
            }
            // (define-typed (name (p T)...) R body) — the annotated def.
            // Rendered back to `def name(p: T) -> R`, because a tree the
            // formatter cannot print is a tree the round-trip law cannot
            // hold for: an annotated def previously printed as a method
            // send and did not re-parse at all.
            Some("define-typed")
                if items.len() == 4 && is_typed_signature(&items[1], &items[2]) =>
            {
                return self.typed_def_form(s, items)
            }
            Some(n)
                if n == blue_lang_syntax::LOWERED_SPLICE
                    && items.len() == 2
                    && items[1].as_symbol().is_some() =>
            {
                return Doc::text(format!("*{}", items[1].as_symbol().unwrap_or("_")));
            }
            Some(n) if n == blue_lang_syntax::try_op::LOWERED_TRY && items.len() == 2 => {
                let inner = match (&items[1].form, items[1].as_list()) {
                    (_, Some([callee])) if is_call_head(callee) => {
                        self.expr(callee, 12).concat(Doc::text("()"))
                    }
                    (SpannedForm::Atom(_) | SpannedForm::Nil, _) => Doc::text("(")
                        .concat(self.expr(&items[1], 0))
                        .concat(Doc::text(")")),
                    _ => self.expr(&items[1], 12),
                };
                return inner.concat(Doc::text("?"));
            }
            Some("list") => {
                if let Some(d) = self.word_list(s, &items[1..]) {
                    return d;
                }
                let (lo, hi) = self.inside(s, b'[', b']');
                return self.seq_of("[", "]", &items[1..], lo, hi);
            }
            Some(n) if n == blue_lang_syntax::LOWERED_MAP && items.len() % 2 == 1 => {
                return self.map_form(s, &items[1..])
            }
            Some(n) if n == blue_lang_syntax::LOWERED_MERGE && items.len() >= 2 => {
                if let Some(d) = self.spread_map(s, &items[1..]) {
                    return d;
                }
            }
            Some("not") if items.len() == 2 => return self.unary("not ", &items[1], min_prec),
            // (- 0 x) is unary minus — the shape the parser emits.
            Some("-") if items.len() == 3 && is_zero(&items[1]) => {
                return self.unary("-", &items[2], min_prec)
            }
            _ => {}
        }

        // Infix operators.
        if let Some((_, prec)) = head.and_then(infix_render) {
            if items.len() == 3 {
                if prec >= min_prec {
                    return self.chain(s, prec, false);
                }
                let (opening, closing) = self.paren_comments(s);
                let (trail, lead) = self.comments_at(opening);
                let open = Doc::text("(").concat(trail);
                let mut inner = lead.concat(self.chain(s, prec, true));
                for c in closing {
                    if !self.comments[c].own_line {
                        inner = inner.concat(self.trailing(c));
                    } else {
                        inner = inner.concat(Doc::hardline()).concat(self.own_line(c));
                    }
                }
                return open
                    .concat(Doc::softline().concat(inner).nest(2))
                    .concat(Doc::softline())
                    .concat(Doc::text(")"))
                    .group();
            }
        }

        // A head no call can spell — `not=`, `hash-map`, `if` — on a list no
        // arm above claims. The parser builds such a list in exactly one way:
        // a pipeline, which inserts its left side as the FIRST argument of
        // whatever is on its right, including an operator or a block:
        // `a |> (b != c)` is `(not= a b c)`. So that is how it prints. The
        // call form printed `not=(a, b, c)`, which does not parse
        // (2026-09-29, the tree generator in `tests/every_form.rs`).
        if let Some(h) = head {
            if items.len() >= 2 && !blue_lang_syntax::is_callable_name(h) {
                return self.piped(items, min_prec);
            }
        }
        // The same, for the two blocks whose lowering holds a piece no call
        // argument can spell: a `case` (its `case-subject` and `else`) and a
        // `fn()` (its empty parameter list, `()`). Piped into, each keeps a
        // callable head — `let`, `lambda` — so the rule above does not see it,
        // and the call form printed `let(a, …case-subject…)`.
        if items.len() >= 3 && is_unspellable_as_call(items) {
            return self.piped(items, min_prec);
        }

        // Call form: (f a b) renders `f(a, b)`.
        //
        // ## Why not the send form, given uniform access
        //
        // §V.13's uniform access means `f(x)` and `x.f` are the SAME
        // program: both lower to `(f x)`. Canonicality (law 3 — equal
        // trees format to equal text) therefore forces one rendering for
        // both spellings, and the choice is a pure readability question
        // with no semantic content.
        //
        // It used to choose the send form, and the result was systematic:
        // `fact(n - 1)` rendered `(n - 1).fact`, `sum(10, 0)` rendered
        // `10.sum(0)`, and a recursive call read backwards. It satisfied
        // all three laws while making every ordinary call worse — longer,
        // parenthesised, and inverted. A round-trip law cannot catch that;
        // only reading the output can.
        //
        // The call form is chosen because it is never actively confusing.
        // The cost is narrow and named: attribute-style access
        // (`person.age`) also renders `age(person)`. Recovering that needs
        // the AST metadata slot §V.6.3 already flags as owed — a way for
        // the tree to remember which surface was written — not a second
        // rendering rule here.
        //
        // `x.f` still PARSES. It formats to `f(x)`, which is "one way to
        // format" doing exactly what it says.
        //
        // A hand-written `begin(a, b)` lands here too, and must: rendering it
        // as two statements outside a body would re-parse as two forms.
        self.call_form(s, items)
    }

    /// `x[k]` when it fits on the line (B0066), else the call it is the tree
    /// of, `get(x, k)` or `nth(k, x)`, which can break where the index cannot.
    fn index_or_call(
        &self,
        s: &Spanned,
        items: &[Spanned],
        object: &Spanned,
        key: &Spanned,
        object_first: bool,
    ) -> Doc {
        let written_as_index = self.real(s.span) && self.src.as_bytes()[s.span.end - 1] == b']';
        let commented = self.real(s.span) && self.has_comments(s.span.start, s.span.end);
        if commented && !written_as_index {
            return self.call_form(s, items);
        }
        let object_doc = self.expr(object, 12);
        let key_doc = self.expr(key, 0);
        let index = object_doc
            .clone()
            .concat(Doc::text("["))
            .concat(key_doc.clone())
            .concat(Doc::text("]"));
        if commented {
            return index;
        }
        let (spans, docs) = if object_first {
            (vec![object.span, key.span], vec![object_doc, key_doc])
        } else {
            (vec![key.span, object.span], vec![key_doc, object_doc])
        };
        let units = self.units(s.span.end, s.span.end, &spans);
        let call = self
            .expr(&items[0], 12)
            .concat(self.seq("(", ")", &units, docs));
        Doc::choice(index, call)
    }

    fn call_form(&self, s: &Spanned, items: &[Spanned]) -> Doc {
        let callee = self.expr(&items[0], 12);
        let callee = if is_field_read(&items[0]) {
            Doc::text("(").concat(callee).concat(Doc::text(")"))
        } else {
            callee
        };
        callee.concat(self.args(s, items))
    }

    /// `(a, b)`, the arguments of a call, with the comments between them.
    fn args(&self, s: &Spanned, items: &[Spanned]) -> Doc {
        let (lo, hi) = if self.real(s.span) && self.real(items[0].span) {
            (items[0].span.end, self.inside(s, b'(', b')').1)
        } else {
            (0, 0)
        };
        self.seq_of("(", ")", &items[1..], lo, hi)
    }

    fn spells_back(&self, s: &Spanned, d: &Doc) -> bool {
        let (q, t) = (self.quoted.get(), flat_text(d));
        let want = s.to_sexp();
        blue_lang_syntax::parse_program(&if q { format!("quote\n{t}\nend") } else { t }).is_ok_and(
            |f| match &f[..] {
                [Sexp::Quasiquote(x)] if q => **x == want,
                [x] => !q && *x == want,
                _ => false,
            },
        )
    }

    /// The comments of a gap: the first on the line trails it, and each other
    /// takes its own line before what follows.
    fn comments_at(&self, gap: Vec<usize>) -> (Doc, Doc) {
        let (mut trail, mut lead) = (Doc::nil(), Doc::nil());
        for c in gap {
            if self.comments[c].own_line || !matches!(trail, Doc::Nil) {
                lead = lead.concat(self.own_line(c)).concat(Doc::hardline());
            } else {
                trail = self.trailing(c);
            }
        }
        (trail, lead)
    }

    fn within<T>(&self, quoted: bool, build: impl FnOnce() -> T) -> T {
        let outer = self.quoted.replace(quoted);
        let out = build();
        self.quoted.set(outer);
        out
    }

    fn paren_comments(&self, s: &Spanned) -> (Vec<usize>, Vec<usize>) {
        if !self.real(s.span) {
            return (Vec::new(), Vec::new());
        }
        let before = self
            .toks
            .before(self.toks.seek(|t| t.span.end <= s.span.start))
            .next();
        let after = self
            .toks
            .from(self.toks.seek(|t| t.span.start < s.span.end))
            .next();
        match (before, after) {
            (Some(l), Some(r)) if l.kind == TokenKind::LParen && r.kind == TokenKind::RParen => (
                self.take(l.span.end, s.span.start),
                self.take(s.span.end, r.span.start),
            ),
            _ => (Vec::new(), Vec::new()),
        }
    }

    /// `first |> (rest)` for a list the pipeline built: `items[1]` is what was
    /// piped in, and the list without it is what it was piped into.
    fn piped(&self, items: &[Spanned], min_prec: u8) -> Doc {
        let mut rest = vec![items[0].clone()];
        rest.extend(items[2..].iter().cloned());
        let into = Spanned::new(Span::synthetic(), SpannedForm::List(rest));
        let lhs_prec = u8::from(swallows_tail(&items[1]));
        let d = self
            .expr(&items[1], lhs_prec)
            .concat(Doc::text(" |> ("))
            .concat(self.expr(&into, 0))
            .concat(Doc::text(")"));
        parenthesize_below(d, min_prec, 0)
    }

    /// `!x` / `-x`. The parser reads the operand at binding power 11, so the
    /// operand is rendered at 11, and the whole is parenthesized where 11 is
    /// not tight enough — as a callee, `(!f)(x)`, since `!f(x)` is `!(f(x))`.
    ///
    /// **An operand that itself begins with an operator is parenthesized**:
    /// the lexer reads a run of operator characters as ONE token, so `!!a`
    /// and `--a` are the unknown operators `!!` and `--`, not two unaries.
    fn unary(&self, op: &str, operand: &Spanned, min_prec: u8) -> Doc {
        let inner = if is_unary(operand) {
            Doc::text("(")
                .concat(self.expr(operand, 0))
                .concat(Doc::text(")"))
        } else {
            self.expr(operand, 11)
        };
        parenthesize_below(Doc::text(op.to_string()).concat(inner), min_prec, 11)
    }

    /// A left-leaning chain of one precedence level, `a + b - c`, broken after
    /// each operator when it does not fit, continuations indented one level.
    fn chain(&self, s: &Spanned, prec: u8, enclosed: bool) -> Doc {
        // Walk down the left spine while it stays at this precedence.
        let mut links: Vec<(&str, &Spanned)> = Vec::new();
        let mut node = s;
        let first = loop {
            let Some(items) = node.as_list() else {
                break node;
            };
            let op = items[0]
                .as_symbol()
                .and_then(infix_render)
                .map_or("?", |(op, _)| op);
            links.push((op, &items[2]));
            let left = &items[1];
            if is_link(left, prec) {
                node = left;
            } else {
                break left;
            }
        };
        links.reverse();

        let indent = if enclosed { 0 } else { 2 };
        let first_doc = self.operand(first, prec);
        let mut tail = Doc::nil();
        let mut hug = Doc::nil();
        let mut commented = false;
        let mut first_op = String::new();
        let mut prev_end = first.span.end;
        for (op, rhs) in links {
            let mut t = String::from(" ");
            t.push_str(op);
            if first_op.is_empty() {
                first_op.clone_from(&t);
            }
            tail = tail.concat(Doc::text(t.clone()));
            hug = hug.concat(Doc::text(t));
            let gap = if self.real(first.span) && self.real(rhs.span) {
                self.take(prev_end, rhs.span.start)
            } else {
                Vec::new()
            };
            commented |= !gap.is_empty();
            let (trail, leading) = self.comments_at(gap);
            tail = tail.concat(trail);
            let operand = self.operand(rhs, prec + 1);
            tail = tail
                .concat(Doc::line())
                .concat(leading)
                .concat(operand.clone());
            hug = hug.concat(Doc::line().concat(operand).group().nest(indent));
            if self.real(rhs.span) {
                prev_end = rhs.span.end;
            }
        }
        let first = first_doc;
        let all = first.clone().concat(tail.nest(indent)).group();
        if commented {
            return all;
        }
        let head = first.clone().concat(Doc::text(first_op));
        Doc::choice(all.clone(), Doc::pick(head, all, first.concat(hug)))
    }

    fn operand(&self, s: &Spanned, prec: u8) -> Doc {
        let negation = s
            .as_list()
            .is_some_and(|i| i.len() == 2 && i[0].as_symbol() == Some("not"));
        if negation && prec >= 5 {
            return Doc::text("(")
                .concat(self.expr(s, 0))
                .concat(Doc::text(")"));
        }
        self.expr(s, prec)
    }

    fn splat_call(&self, s: &Spanned, items: &[Spanned]) -> Doc {
        let callee = self.expr(&items[1], 12);
        let (lo, hi) = if self.real(s.span) && self.real(items[1].span) {
            let (_, hi) = self.inside(s, b'(', b')');
            (items[1].span.end, hi)
        } else {
            (0, 0)
        };
        let args = &items[2..];
        let spans: Vec<Span> = args.iter().map(|i| i.span).collect();
        let u = self.units(lo, hi, &spans);
        let last = args.len() - 1;
        let docs = args
            .iter()
            .enumerate()
            .map(|(k, a)| {
                let d = self.expr(a, 0);
                if k == last {
                    if flat_text(&d).starts_with('-') {
                        Doc::text("*(").concat(d).concat(Doc::text(")"))
                    } else {
                        Doc::text("*").concat(d)
                    }
                } else {
                    d
                }
            })
            .collect();
        callee.concat(self.seq("(", ")", &u, docs))
    }

    fn rescue_form(&self, s: &Spanned, min_prec: u8) -> Option<Doc> {
        if let Some((body, fallback)) = inline_rescue(s) {
            let saved = self.used.borrow().clone();
            let lhs = self.expr(body, u8::from(swallows_tail(body)));
            let rhs = self.expr(fallback, 1);
            if !flat_text(&lhs).contains('\n') && !flat_text(&rhs).contains('\n') {
                let gap = if self.real(body.span) && self.real(fallback.span) {
                    self.take(body.span.end, fallback.span.start)
                } else {
                    Vec::new()
                };
                let (trail, leading) = self.comments_at(gap);
                let d = lhs
                    .concat(Doc::text(" rescue").concat(trail))
                    .concat(Doc::line().concat(leading).concat(rhs).nest(2))
                    .group();
                return Some(parenthesize_below(d, min_prec, 0));
            }
            *self.used.borrow_mut() = saved;
        }
        let parts = self.rescue_parts(s)?;
        Some(
            Doc::text("begin")
                .concat(parts)
                .concat(Doc::hardline())
                .concat(Doc::text("end")),
        )
    }

    fn rescue_parts(&self, s: &Spanned) -> Option<Doc> {
        let items = s.as_list()?;
        let head = items.first()?.as_symbol()?;
        if head == blue_lang_syntax::LOWERED_ENSURE {
            let (protected, cleanup) = match items {
                [_, p, c] => (attempted_body(p)?, thunk_body(c)?),
                _ => return None,
            };
            let first = if is_try(protected) {
                self.rescue_parts(protected)?
            } else {
                self.body(protected, None, Doc::hardline())
            };
            return Some(
                first
                    .concat(Doc::hardline())
                    .concat(Doc::text("ensure"))
                    .concat(self.body(cleanup, self.closer(s), Doc::hardline())),
            );
        }
        if head != "try" || items.len() != 3 {
            return None;
        }
        let body = &items[1];
        let clause = items[2].as_list()?;
        let [catch, binding, handler] = clause else {
            return None;
        };
        if catch.as_symbol() != Some("catch") {
            return None;
        }
        let binder = binding.as_list().and_then(|b| match b {
            [one] => one.as_symbol(),
            _ => None,
        })?;
        let mut d = self.body(body, None, Doc::hardline());
        if binder != blue_lang_syntax::RESCUED {
            let header = format!("rescue {binder}");
            return Some(
                d.concat(Doc::hardline())
                    .concat(Doc::text(header))
                    .concat(self.body(handler, None, Doc::hardline())),
            );
        }
        let cond = handler.as_list()?;
        if cond.first()?.as_symbol() != Some("cond") {
            return None;
        }
        for clause in &cond[1..] {
            let [test, then] = clause.as_list()? else {
                return None;
            };
            if test.as_symbol() == Some("else") {
                if is_reraise(then) {
                    continue;
                }
                let (bound, inner) = let_bound(then)?;
                d = d
                    .concat(Doc::hardline())
                    .concat(Doc::text(format!("rescue {bound}")))
                    .concat(self.body(inner, None, Doc::hardline()));
                continue;
            }
            let t = test.as_list()?;
            if t.len() < 3 || t[0].as_symbol() != Some(blue_lang_syntax::LOWERED_ERROR_MATCH) {
                return None;
            }
            let kinds: Vec<String> = t[2..]
                .iter()
                .map(|k| k.as_keyword().map(|k| format!(":{k}")))
                .collect::<Option<_>>()?;
            let mut header = format!("rescue {}", kinds.join(", "));
            let inner = match let_bound(then) {
                Some((bound, inner)) => {
                    header.push_str(" as ");
                    header.push_str(bound);
                    inner
                }
                None => then,
            };
            d = d
                .concat(Doc::hardline())
                .concat(Doc::text(header))
                .concat(self.body(inner, None, Doc::hardline()));
        }
        Some(d)
    }

    /// `{a: 1, "k" => v}` — **the minimal-spelling law in one function.**
    ///
    /// A keyword key has a shorthand, so the shorthand is always emitted. Any
    /// other key has no shorthand, so the rocket appears — because it is the
    /// only spelling of that tree, never as a style choice.
    fn map_form(&self, s: &Spanned, kvs: &[Spanned]) -> Doc {
        let (spans, docs) = self.map_pairs(kvs);
        let (lo, hi) = self.inside(s, b'{', b'}');
        let u = self.units(lo, hi, &spans);
        self.seq("{", "}", &u, docs)
    }

    fn spread_entries(&self, segments: &[Spanned]) -> Option<(Vec<Span>, Vec<Doc>)> {
        let mut spans = Vec::new();
        let mut docs = Vec::new();
        for seg in segments {
            let items = seg.as_list()?;
            match items.first().and_then(Spanned::as_symbol) {
                Some(h) if h == blue_lang_syntax::LOWERED_MAP && items.len() % 2 == 1 => {
                    let (s, d) = self.map_pairs(&items[1..]);
                    spans.extend(s);
                    docs.extend(d);
                }
                Some(h) if h == blue_lang_syntax::LOWERED_SPLICE && items.len() == 2 => {
                    spans.push(seg.span);
                    docs.push(Doc::text("**").concat(self.expr(&items[1], 0)));
                }
                _ => return None,
            }
        }
        Some((spans, docs))
    }

    fn spread_map(&self, s: &Spanned, segments: &[Spanned]) -> Option<Doc> {
        let (spans, docs) = self.spread_entries(segments)?;
        let (lo, hi) = self.inside(s, b'{', b'}');
        let u = self.units(lo, hi, &spans);
        Some(self.seq("{", "}", &u, docs))
    }

    fn map_pairs(&self, kvs: &[Spanned]) -> (Vec<Span>, Vec<Doc>) {
        let mut spans = Vec::new();
        let mut docs = Vec::new();
        for pair in kvs.chunks(2) {
            let (sp, d) = match pair {
                [k, v] => {
                    let d = match k.as_keyword() {
                        Some(name)
                            if matches!(&v.form, SpannedForm::Atom(Atom::Symbol(s)) if s == name)
                                && blue_lang_syntax::parse::label_name(name) =>
                        {
                            let mut t = String::from(name);
                            t.push(':');
                            Doc::text(t)
                        }
                        Some(name) => {
                            let mut t = String::from(name);
                            t.push_str(": ");
                            Doc::text(t).concat(self.expr(v, 0))
                        }
                        None => self
                            .expr(k, 0)
                            .concat(Doc::text(" => "))
                            .concat(self.expr(v, 0)),
                    };
                    let sp = if k.span.is_synthetic() {
                        v.span
                    } else {
                        k.span.merge(v.span)
                    };
                    (sp, d)
                }
                // Odd trailing key — render it rather than silently dropping.
                [k] => (k.span, self.expr(k, 0)),
                _ => continue,
            };
            spans.push(sp);
            docs.push(d);
        }
        (spans, docs)
    }

    /// `header`, the body, `end` — the shape of every block but `if`/`case`.
    fn block(&self, s: &Spanned, header: Doc, body: &Spanned) -> Doc {
        header
            .concat(self.body(body, self.closer(s), Doc::hardline()))
            .concat(Doc::hardline())
            .concat(Doc::text("end"))
    }

    /// A parameter list `(a, b)`, broken one per line when it is too long.
    /// `region` is the inside of the parentheses when the source has them.
    fn params(&self, params: &[Spanned], region: Option<(usize, usize)>) -> Doc {
        let marker = |p: &Spanned| {
            matches!(
                p.as_symbol(),
                Some("&rest") | Some(blue_lang_syntax::OPTIONAL_MARKER)
            )
        };
        let rest_name = params
            .iter()
            .position(|p| p.as_symbol() == Some("&rest"))
            .map(|i| i + 1);
        let optional_from = params
            .iter()
            .position(|p| p.as_symbol() == Some(blue_lang_syntax::OPTIONAL_MARKER));
        let kept: Vec<(usize, &Spanned)> = params
            .iter()
            .enumerate()
            .filter(|(_, p)| !marker(p))
            .collect();
        let spans: Vec<Span> = kept.iter().map(|(_, p)| p.span).collect();
        let (lo, hi) = region.unwrap_or_else(|| match (spans.first(), spans.last()) {
            (Some(a), Some(b)) if self.real(*a) && self.real(*b) => (a.start, b.end),
            _ => (0, 0),
        });
        let u = self.units(lo, hi, &spans);
        let docs = kept
            .iter()
            .map(|(i, p)| {
                if Some(*i) == rest_name {
                    Doc::text(format!("*{}", p.as_symbol().unwrap_or("_")))
                } else {
                    self.param(p, optional_from.is_some_and(|o| *i > o))
                }
            })
            .collect();
        self.seq("(", ")", &u, docs)
    }

    /// One parameter: `p`, or `p: T` for an annotated one (`(p T)`).
    ///
    /// A `dyn` annotation is *omitted* rather than printed. `dyn` is what the
    /// parser fills in for an unannotated parameter, so printing it would turn
    /// every plain `def` into an annotated one on the first format — the scale
    /// would slide by itself, in the direction nobody asked for.
    fn param(&self, p: &Spanned, optional: bool) -> Doc {
        let mark = if optional { "?" } else { "" };
        match p.as_list() {
            Some([name, ty]) => {
                let mut t = String::from(name.as_symbol().unwrap_or("_"));
                t.push_str(mark);
                if let Some(ty) = render_ty(&ty.to_sexp()) {
                    t.push_str(": ");
                    t.push_str(&ty);
                }
                Doc::text(t)
            }
            _ => Doc::text(format!("{}{mark}", p.as_symbol().unwrap_or("_"))),
        }
    }

    fn def_form(&self, s: &Spanned) -> Doc {
        let Some(items) = s.as_list() else {
            return Doc::text(s.to_sexp().to_string());
        };
        let Some(sig) = items[1].as_list() else {
            return Doc::text(items[1].to_sexp().to_string());
        };
        let header = self.signature(&items[1], sig);
        self.def_block(s, header, &items[2])
    }

    fn def_block(&self, s: &Spanned, header: Doc, body: &Spanned) -> Doc {
        let inline = inline_rescue(body).is_some_and(|(x, h)| {
            self.probe(|| {
                !flat_text(&self.expr(x, u8::from(swallows_tail(x)))).contains('\n')
                    && !flat_text(&self.expr(h, 1)).contains('\n')
            })
        });
        if !inline {
            if let Some(parts) = self.rescue_parts(body) {
                return header
                    .concat(parts)
                    .concat(Doc::hardline())
                    .concat(Doc::text("end"));
            }
        }
        self.block(s, header, body)
    }

    fn record_form(&self, s: &Spanned, record: &blue_lang_syntax::record::Record<'_>) -> Doc {
        Doc::text("record ").concat(self.record_call(s, record))
    }

    fn union_form(&self, s: &Spanned, union: &blue_lang_syntax::union::Union<'_>) -> Doc {
        let arms: Vec<&Spanned> = s
            .as_list()
            .map(|i| i[3..].iter().collect())
            .unwrap_or_default();
        let mut body = Doc::nil();
        for (k, (node, arm)) in arms.iter().zip(&union.arms).enumerate() {
            let call = self.record_call(node, arm);
            body = body.concat(Doc::line());
            body = body.concat(if k == 0 {
                call
            } else {
                Doc::text("| ").concat(call)
            });
        }
        let head = format!("union {} =", union.name.as_symbol().unwrap_or("_"));
        Doc::text(head).concat(body.nest(2)).group()
    }

    fn record_call(&self, s: &Spanned, record: &blue_lang_syntax::record::Record<'_>) -> Doc {
        let spans: Vec<Span> = record.fields.iter().map(|f| f.node.span).collect();
        let (lo, hi) = self.inside(s, b'(', b')');
        let u = self.units(record.name.span.end.max(lo), hi, &spans);
        let docs = record
            .fields
            .iter()
            .map(|f| {
                let ty = f.ty.and_then(|t| render_ty(&t.to_sexp()));
                Doc::text(match ty {
                    Some(t) => format!("{}: {t}", f.name),
                    None => f.name.to_string(),
                })
            })
            .collect();
        Doc::text(record.name.as_symbol().unwrap_or("_").to_string())
            .concat(self.seq("(", ")", &u, docs))
    }

    /// `def name(params…)` from a signature node `(name p…)`.
    fn signature(&self, node: &Spanned, sig: &[Spanned]) -> Doc {
        let mut head = String::from("def ");
        head.push_str(sig[0].as_symbol().unwrap_or("_"));
        let region = if self.real(node.span) && self.real(sig[0].span) {
            let (_, hi) = self.inside(node, b'(', b')');
            Some((sig[0].span.end, hi))
        } else {
            None
        };
        Doc::text(head).concat(self.params(&sig[1..], region))
    }

    /// `(define-typed (name (p T) ...) R body)` → `def name(p: T, ...) -> R`.
    fn typed_def_form(&self, s: &Spanned, items: &[Spanned]) -> Doc {
        let Some(sig) = items[1].as_list() else {
            return Doc::text(items[1].to_sexp().to_string());
        };
        let mut header = self.signature(&items[1], sig);
        let annotated = sig[1..].iter().any(|p| {
            p.as_list()
                .and_then(|pair| pair.get(1))
                .is_some_and(|ty| render_ty(&ty.to_sexp()).is_some())
        });
        match render_ty(&items[2].to_sexp()) {
            Some(r) => {
                let mut t = String::from(" -> ");
                t.push_str(&r);
                header = header.concat(Doc::text(t));
            }
            None if !annotated => header = header.concat(Doc::text(" -> dyn")),
            None => {}
        }
        self.def_block(s, header, &items[3])
    }

    /// `(lambda (a b) body)`: `(a, b) -> body` when the body is one expression
    /// and the whole fits the rest of the line, else `fn(a, b)`, the body
    /// indented, `end` aligned. The block spelling always breaks: `fn … end`
    /// on one line is never rendered.
    fn lambda_form(&self, s: &Spanned, items: &[Spanned], min_prec: u8) -> Doc {
        let params = items[1].as_list().unwrap_or(&[]);
        // Where the lambda's own text ends: its `end`, or for the arrow
        // spelling the end of its body. A comment past that belongs to the
        // enclosing sequence, and `body` must not take it as the block doc is
        // built beside the inline one.
        let own_end = self.closer(s).unwrap_or(s.span.end);
        let commented = self.real(s.span) && self.has_comments(s.span.start, own_end);
        let one_expression = self.statements(&items[2]).len() == 1;
        let block = Doc::text("fn")
            .concat(self.params(params, None))
            .concat(self.body(&items[2], Some(own_end), Doc::hardline()))
            .concat(Doc::hardline())
            .concat(Doc::text("end"));
        if !one_expression || commented {
            return block;
        }
        let mut inline = self
            .params(params, None)
            .concat(Doc::text(" -> "))
            .concat(self.expr(&items[2], 0));
        if min_prec > 0 {
            inline = Doc::text("(").concat(inline).concat(Doc::text(")"));
        }
        Doc::choice(inline, block)
    }

    /// `if c … [elsif … | else …]`, without the closing `end`, so an `elsif`
    /// arm can share its parent's.
    fn if_parts(&self, s: &Spanned, kw: &str) -> Doc {
        let items = s.as_list().unwrap_or(&[]);
        let mut head = String::from(kw);
        head.push(' ');
        let cond = self.expr(&items[1], 0);
        let cond = if items[1]
            .as_list()
            .and_then(|c| c.first()?.as_symbol())
            .and_then(infix_render)
            .is_some()
        {
            cond.nest(2)
        } else {
            cond
        };
        let mut d =
            Doc::text(head)
                .concat(cond)
                .concat(self.body(&items[2], None, Doc::hardline()));
        let Some(els) = items.get(3) else { return d };
        // Where the `else` / `elsif` keyword starts.
        let then_end = self
            .statements(&items[2])
            .last()
            .map_or(items[2].span.end, |x| x.span.end);
        let kw_at = if self.real(items[2].span) {
            self.next_start(then_end)
        } else {
            0
        };
        // An `else` whose whole body is one `if` IS an `elsif` — the same
        // tree, so the shorter spelling is the one rendered. Unless a comment
        // sits beside that inner `if`, where `elsif` would leave it no line.
        let elsif = is_if(els)
            && !(self.real(els.span)
                && (self.has_comments(kw_at, els.span.start)
                    || self.has_comments(els.span.end, s.span.end)));
        d = d.concat(Doc::hardline());
        if elsif {
            d.concat(self.if_parts(els, "elsif"))
        } else {
            d.concat(Doc::text("else"))
                .concat(self.body(els, self.closer(s), Doc::hardline()))
        }
    }

    /// `(let ((case-subject S)) (cond ((equal? case-subject P) B) … (else E)))`
    /// → `case S / when P / B / … / else / E / end`.
    fn case_form(&self, s: &Spanned) -> Doc {
        let items = s.as_list().unwrap_or(&[]);
        let subject = items[1]
            .as_list()
            .and_then(|b| b.first())
            .and_then(|pair| pair.as_list())
            .and_then(|pair| pair.get(1));
        let Some(subject) = subject else {
            return Doc::text(s.to_sexp().to_string());
        };
        let Some(cond) = items[2].as_list() else {
            return Doc::text(s.to_sexp().to_string());
        };
        let clauses = &cond[1..];
        let shape_tested = clauses.iter().any(|clause| match clause.as_list() {
            Some([test, _]) => match test.as_list() {
                Some([_, _, p]) => blue_lang_syntax::pattern::tests_a_shape(p),
                _ => false,
            },
            _ => false,
        });

        let mut doc = Doc::text("case ").concat(self.expr(subject, 0));

        // Comments between the subject and the first clause: trailing on the
        // `case` line, or their own lines at the `when`s' indentation.
        if let Some(first) = clauses.first() {
            if self.real(subject.span) && self.real(first.span) {
                let lo = self.prev_end(first.span.start);
                let mut trailed = false;
                for c in self.take(lo, first.span.start) {
                    if !self.comments[c].own_line && !trailed {
                        doc = doc.concat(self.trailing(c));
                        trailed = true;
                    } else {
                        doc = doc.concat(Doc::hardline()).concat(self.own_line(c));
                    }
                }
            }
        }

        for clause in clauses {
            let Some([test, body]) = clause.as_list() else {
                continue;
            };
            if test.as_symbol() == Some("else") {
                // A `case` with no author-written else lowers to `(else nil)`
                // at the `case` keyword's span; printing it back would add an
                // else nobody wrote. An author's `else nil` is the same tree,
                // so it is omitted too, unless it holds a comment or it is the
                // explicit rest of arms that test a shape (B0081).
                let nil = matches!(body.form, SpannedForm::Nil);
                let synthesized = nil && self.real(test.span) && test.span == items[0].span;
                let empty = nil
                    && (!self.real(test.span)
                        || (!shape_tested && !self.has_comments(test.span.end, s.span.end)));
                if synthesized || empty {
                    continue;
                }
                doc = doc
                    .concat(Doc::hardline())
                    .concat(Doc::text("else"))
                    .concat(self.body(body, self.closer(s), Doc::hardline()));
                continue;
            }
            // The test is `(equal? case-subject PATTERN)`; print the pattern.
            let pattern = match test.as_list() {
                Some([_, _, p]) => p,
                _ => test,
            };
            doc = doc
                .concat(Doc::hardline())
                .concat(Doc::text("when "))
                .concat(self.expr(pattern, 0))
                .concat(self.body(body, None, Doc::hardline()));
        }
        doc.concat(Doc::hardline()).concat(Doc::text("end"))
    }
}

fn pipe_built(head: &str, len: usize) -> bool {
    if head == "deftest" && len == 5 {
        return true;
    }
    let arity = match head {
        "lambda" | "define" | "deftest" | "try" => 3,
        "define-typed" | "defmacro" => 4,
        "not" => 2,
        h if h != "and"
            && h != "or"
            && blue_lang_syntax::is_callable_name(h)
            && infix_render(h).is_some() =>
        {
            3
        }
        _ => return false,
    };
    len == arity + 1
}

fn swallows_tail(s: &Spanned) -> bool {
    matches!(
        sym_name_of(s),
        Some(
            "lambda"
                | blue_lang_syntax::LOWERED_ASSERT
                | blue_lang_syntax::LOWERED_ASSERT_PANICS
                | blue_lang_syntax::guard::RETURN
        )
    )
}

fn flat_text(d: &Doc) -> String {
    pretty(d, usize::MAX / 4)
}

fn is_field_read(s: &Spanned) -> bool {
    s.as_list().is_some_and(|i| {
        i.len() == 3
            && i[0].as_symbol() == Some(blue_lang_syntax::LOWERED_FIELD)
            && i[2].as_keyword().is_some_and(plain_field)
    })
}

fn plain_field(k: &str) -> bool {
    blue_lang_syntax::is_callable_name(k) && blue_lang_syntax::qualified(k).is_none()
}

fn is_begin(s: &Spanned) -> bool {
    s.as_list()
        .is_some_and(|i| i.first().and_then(Spanned::as_symbol) == Some("begin"))
}

fn inline_rescue(s: &Spanned) -> Option<(&Spanned, &Spanned)> {
    let items = s.as_list()?;
    let [head, body, clause] = items else {
        return None;
    };
    if head.as_symbol() != Some("try") || is_begin(body) {
        return None;
    }
    let [catch, binding, handler] = clause.as_list()? else {
        return None;
    };
    let bound_underscore = binding
        .as_list()
        .is_some_and(|b| matches!(b, [one] if one.as_symbol() == Some("_")));
    (catch.as_symbol() == Some("catch") && bound_underscore && !is_begin(handler))
        .then_some((body, handler))
}

fn thunk_body(s: &Spanned) -> Option<&Spanned> {
    match s.as_list()? {
        [l, params, body]
            if l.as_symbol() == Some("lambda")
                && params.as_list().is_some_and(<[Spanned]>::is_empty) =>
        {
            Some(body)
        }
        _ => None,
    }
}

fn attempted_body(s: &Spanned) -> Option<&Spanned> {
    let [t, attempted, clause] = s.as_list()? else {
        return None;
    };
    let [a, body] = attempted.as_list()? else {
        return None;
    };
    let [catch, _, failed] = clause.as_list()? else {
        return None;
    };
    let failed_ok = failed
        .as_list()
        .and_then(|f| f.first())
        .and_then(Spanned::as_symbol)
        == Some(blue_lang_syntax::LOWERED_FAILED);
    (t.as_symbol() == Some("try")
        && a.as_symbol() == Some(blue_lang_syntax::LOWERED_ATTEMPTED)
        && catch.as_symbol() == Some("catch")
        && failed_ok)
        .then_some(body)
}

fn is_try(s: &Spanned) -> bool {
    s.as_list()
        .is_some_and(|i| i.len() == 3 && i[0].as_symbol() == Some("try"))
}

fn is_reraise(s: &Spanned) -> bool {
    matches!(s.as_list(), Some([h, e]) if h.as_symbol() == Some(blue_lang_syntax::LOWERED_RERAISE)
        && e.as_symbol() == Some(blue_lang_syntax::RESCUED))
}

fn let_bound(s: &Spanned) -> Option<(&str, &Spanned)> {
    let [l, binds, body] = s.as_list()? else {
        return None;
    };
    if l.as_symbol() != Some("let") {
        return None;
    }
    let [pair] = binds.as_list()? else {
        return None;
    };
    let [name, value] = pair.as_list()? else {
        return None;
    };
    (value.as_symbol() == Some(blue_lang_syntax::RESCUED)).then_some((name.as_symbol()?, body))
}

/// Is `s` a link in a chain at `prec` — an infix node of that precedence that
/// is not the unary-minus shape `(- 0 x)`?
fn is_link(s: &Spanned, prec: u8) -> bool {
    let Some(items) = s.as_list() else {
        return false;
    };
    if items.len() != 3 {
        return false;
    }
    let Some(head) = items[0].as_symbol() else {
        return false;
    };
    if head == "-" && is_zero(&items[1]) {
        return false;
    }
    infix_render(head).is_some_and(|(_, p)| p == prec)
}

/// Is `items` a `case` or a `fn()` with one argument piped in at index 1?
fn is_unspellable_as_call(items: &[Spanned]) -> bool {
    let mut rest: Vec<Sexp> = vec![items[0].to_sexp()];
    rest.extend(items[2..].iter().map(Spanned::to_sexp));
    let rest = Sexp::List(rest);
    match &rest {
        Sexp::List(r) if sym_name(&r[0]) == Some("lambda") => {
            r.len() == 3 && matches!(&r[1], Sexp::List(p) if p.is_empty())
        }
        _ => is_case(&rest),
    }
}

fn is_call_head(s: &Spanned) -> bool {
    is_name(s)
        || s.as_symbol()
            .is_some_and(|n| n == "begin" || blue_lang_syntax::OPERATOR_KEYWORDS.contains(&n))
}

/// What `"\n"` is in the tree: a value, which nothing can be named.
const LINE_BREAK: &str = "line_break";

/// A symbol a surface name can spell.
fn is_name(s: &Spanned) -> bool {
    // A binder is a plain name: `retsu::first` can be called and referenced,
    // never bound, so a parameter list holding one has no surface spelling.
    s.as_symbol().is_some_and(|n| {
        n != LINE_BREAK
            && blue_lang_syntax::is_callable_name(n)
            && blue_lang_syntax::qualified(n).is_none()
    })
}

/// `(a b …)` — a parameter list: only names, as `fn(a, b)` writes them.
fn sym_name_of(s: &Spanned) -> Option<&str> {
    s.as_list()?.first()?.as_symbol()
}

fn without_markers(ps: &[Spanned]) -> Option<Vec<&Spanned>> {
    let rest_at = ps.iter().position(|p| p.as_symbol() == Some("&rest"));
    let optional_at = ps
        .iter()
        .position(|p| p.as_symbol() == Some(blue_lang_syntax::OPTIONAL_MARKER));
    let kept = |skip: &dyn Fn(usize) -> bool| -> Vec<&Spanned> {
        ps.iter()
            .enumerate()
            .filter(|(i, _)| !skip(*i))
            .map(|(_, p)| p)
            .collect()
    };
    let rest_ok = match rest_at {
        Some(i) => {
            i + 2 == ps.len()
                && is_name(&ps[i + 1])
                && !ps[..i].iter().any(|p| p.as_symbol() == Some("&rest"))
        }
        None => true,
    };
    let optional_ok = match optional_at {
        Some(i) => {
            i + 1 < ps.len()
                && rest_at.is_none()
                && !ps[i + 1..]
                    .iter()
                    .any(|p| p.as_symbol() == Some(blue_lang_syntax::OPTIONAL_MARKER))
        }
        None => true,
    };
    if !(rest_ok && optional_ok) {
        return None;
    }
    Some(match (rest_at, optional_at) {
        (Some(i), _) => kept(&|j| j >= i),
        (None, Some(i)) => kept(&|j| j == i),
        (None, None) => kept(&|_| false),
    })
}

fn is_params(s: &Spanned) -> bool {
    s.as_list()
        .and_then(without_markers)
        .is_some_and(|ps| ps.into_iter().all(is_name))
}

/// `(name a b …)` — an untyped `def` signature.
fn is_signature(s: &Spanned) -> bool {
    s.as_list()
        .and_then(without_markers)
        .is_some_and(|sig| !sig.is_empty() && sig.into_iter().all(is_name))
}

/// `(name (a T) …)` and a return type: the shape an annotated `def` lowers to,
/// every parameter a `(name type)` pair.
fn is_typed_signature(sig: &Spanned, ret: &Spanned) -> bool {
    sig.as_list().and_then(without_markers).is_some_and(|sig| {
        sig.first().copied().is_some_and(is_name)
            && sig[1..].iter().all(|p| {
                p.as_list()
                    .is_some_and(|pair| pair.len() == 2 && is_name(&pair[0]) && is_type(&pair[1]))
            })
    }) && is_type(ret)
}

/// A type the surface can write: `T`, `C(T)`, or `Fn(T) -> R`, which the tree
/// holds as `(Fn T -> R)`.
fn is_type(t: &Spanned) -> bool {
    is_name(t)
        || t.as_list().is_some_and(|c| {
            let arrow = c.len() >= 3
                && c[0].as_symbol() == Some("Fn")
                && c[c.len() - 2].as_symbol() == Some("->");
            if arrow {
                c[1..c.len() - 2].iter().all(is_type) && is_type(&c[c.len() - 1])
            } else {
                !c.is_empty() && is_name(&c[0]) && c[1..].iter().all(is_type)
            }
        })
}

/// `doc`, parenthesized when the context demands a tighter binding than the
/// form's own.
fn parenthesize_below(doc: Doc, min_prec: u8, prec: u8) -> Doc {
    if min_prec > prec {
        Doc::text("(").concat(doc).concat(Doc::text(")"))
    } else {
        doc
    }
}

/// Is `s` one of the two unary shapes, `(not x)` or `(- 0 x)`?
fn is_unary(s: &Spanned) -> bool {
    s.as_list()
        .is_some_and(|items| match items.first().and_then(Spanned::as_symbol) {
            Some("not") => items.len() == 2,
            Some("-") => items.len() == 3 && is_zero(&items[1]),
            _ => false,
        })
}

fn is_if(s: &Spanned) -> bool {
    s.as_list().is_some_and(|items| {
        (items.len() == 3 || items.len() == 4) && items[0].as_symbol() == Some("if")
    })
}

fn is_zero(s: &Spanned) -> bool {
    s.as_int() == Some(0)
}

/// Given the tatara-lisp callee of an infix form, the surface spelling to
/// print and the precedence to print it at.
///
/// **This reads the parser's own table — it is not a second copy of it.**
/// The previous version was a duplicate with a comment saying "must agree
/// with the parser's table", and it did not: when the parser began lowering
/// `==` to `=`, this table still knew only `==`, so `(= a b)` fell through
/// the infix branch and printed as `a.=(b)`, which does not re-parse. A
/// comment cannot hold two tables in agreement; sharing one can.
///
/// Formatting is the INVERSE direction, so the lookup is keyed by callee.
/// [`callees_are_unique`] proves that inverse is a function.
fn infix_render(callee: &str) -> Option<(&'static str, u8)> {
    blue_lang_syntax::INFIX
        .iter()
        .find(|i| i.callee == callee)
        .map(|i| (i.op, i.power.0))
}

fn sym_name(s: &Sexp) -> Option<&str> {
    match s {
        Sexp::Atom(Atom::Symbol(n)) => Some(n),
        _ => None,
    }
}

fn atom(a: &Atom) -> Doc {
    match a {
        // `retsu/first` is the tree of `retsu::first`. Printed as the tree
        // spells it, it would re-parse as a division, `(/ retsu first)`.
        Atom::Symbol(s) => match blue_lang_syntax::qualified(s) {
            Some((pkg, name)) => {
                Doc::text(format!("{}::{name}", blue_lang_syntax::spell_level(pkg)))
            }
            None => Doc::text(s.clone()),
        },
        Atom::Keyword(k) => Doc::text(format!(":{k}")),
        Atom::Str(s) => Doc::text(render_string(s)),
        Atom::Int(i) => Doc::text(render_int(*i)),
        Atom::Float(f) => Doc::text(render_float(*f)),
        Atom::Bool(b) => Doc::text(if *b { "true" } else { "false" }),
    }
}

fn render_string(s: &str) -> String {
    blue_lang_syntax::render::render_string(s)
}

pub fn render_int(i: i64) -> String {
    let digits = i.unsigned_abs().to_string();
    if digits.len() < 6 {
        return i.to_string();
    }
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if i < 0 {
        grouped.push('-');
    }
    for (k, c) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k) % 3 == 0 {
            grouped.push('_');
        }
        grouped.push(c);
    }
    grouped
}

pub fn render_literal(a: &Atom) -> String {
    pretty(&atom(a), usize::MAX / 4)
}

/// A type as source text, or `None` for `dyn` — the absence of an annotation.
fn render_ty(t: &Sexp) -> Option<String> {
    match t {
        Sexp::Atom(Atom::Symbol(n)) if &**n == "dyn" => None,
        Sexp::Atom(Atom::Symbol(n)) => Some(match blue_lang_syntax::qualified(n) {
            Some((pkg, name)) => format!("{pkg}::{name}"),
            None => n.to_string(),
        }),
        Sexp::List(items)
            if items.len() >= 3
                && sym_name(&items[0]) == Some("Fn")
                && sym_name(&items[items.len() - 2]) == Some("->") =>
        {
            let ty = |a: &Sexp| render_ty(a).unwrap_or_else(|| "dyn".to_string());
            let params: Vec<String> = items[1..items.len() - 2].iter().map(ty).collect();
            Some(format!(
                "Fn({}) -> {}",
                params.join(", "),
                ty(&items[items.len() - 1])
            ))
        }
        Sexp::List(items) if !items.is_empty() => {
            let head = sym_name(&items[0])?;
            let args: Vec<String> = items[1..]
                .iter()
                .map(|a| render_ty(a).unwrap_or_else(|| "dyn".to_string()))
                .collect();
            Some(format!("{head}({})", args.join(", ")))
        }
        other => Some(other.to_string()),
    }
}

/// Is this the exact shape `case_form` lowers to?
///
/// Narrow on purpose: a hand-written `let` binding something called
/// `case-subject` is vanishingly unlikely, but the check still requires the
/// full shape — one binding, that name, and a `cond` body — so an ordinary
/// `let` can never be printed as a `case`.
fn is_case(s: &Sexp) -> bool {
    let Sexp::List(items) = s else { return false };
    if items.len() != 3 || sym_name(&items[0]) != Some("let") {
        return false;
    }
    let Sexp::List(binds) = &items[1] else {
        return false;
    };
    if binds.len() != 1 {
        return false;
    }
    let Sexp::List(pair) = &binds[0] else {
        return false;
    };
    pair.len() == 2
        && sym_name(&pair[0]) == Some("case-subject")
        && matches!(&items[2], Sexp::List(c) if !c.is_empty() && sym_name(&c[0]) == Some("cond"))
}

/// Render a `concat` chain back as an interpolated string, if it is one.
///
/// `None` when the chain is not interpolation-shaped — a hand-written
/// `concat(a, b)` must stay a call. The shape is EXACTLY what the parser
/// emits for `"a#{x}b"`: a left-leaning spine of `concat` over a string
/// leaf, whose right-hand sides alternate expression, literal, expression,
/// literal — ending on a literal.
///
/// The check used to be looser (any alternation), and a hand-written
/// `concat("a", x)` — one concat, no closing literal — printed as `"a#{x}"`,
/// which parses to a DIFFERENT tree: `(concat (concat "a" x) "")`. Two files
/// in the repository had their meaning changed by `blue fmt` that way; the
/// corpus round-trip law found them on 2026-09-27.
fn interpolation(s: &Sexp) -> Option<String> {
    let mut rights: Vec<&Sexp> = Vec::new();
    let mut node = s;
    let leaf = loop {
        match node {
            Sexp::List(items)
                if items.len() == 3
                    && sym_name(&items[0]) == Some(blue_lang_syntax::LOWERED_CONCAT) =>
            {
                rights.push(&items[2]);
                node = &items[1];
            }
            Sexp::Atom(Atom::Str(lit)) => break lit,
            _ => return None,
        }
    };
    rights.reverse();
    if rights.is_empty() || rights.len() % 2 != 0 {
        return None;
    }
    let tree = Renderer::tree_only();
    let mut out = String::from("\"");
    out.push_str(unquoted(leaf).as_str());
    for pair in rights.chunks(2) {
        let (e, lit) = (pair[0], pair[1]);
        let Sexp::Atom(Atom::Str(lit)) = lit else {
            return None;
        };
        // An interpolated literal would merge into its neighbours and lex back
        // as plain text: not this shape.
        if matches!(e, Sexp::Atom(Atom::Str(_))) {
            return None;
        }
        out.push_str("#{");
        out.push_str(&pretty(
            &tree.expr(&Spanned::from_sexp_synthetic(e), 0),
            1 << 20,
        ));
        out.push('}');
        out.push_str(unquoted(lit).as_str());
    }
    out.push('"');
    Some(out)
}

/// A literal's escaped body, without the quotes `render_string` adds.
fn unquoted(s: &str) -> String {
    let quoted = render_string(s);
    quoted[1..quoted.len() - 1].to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_canonical_source_is_lexed_once_to_format_it() {
        let raw = "# a note\n\n@doc \"\"\"\nAdds one.\n\"\"\"\ndef f(x)\n  x + 1 # after\nend\n\ndef main()\n  f(\"#{1}\")\nend\n";
        let src = super::format_source_lossless(raw).expect("formats");
        let tree = blue_lang_syntax::parse_program_checked(&src).expect("parses");
        let before = super::lexes();
        let out = super::format_tree_lossless(&src, &tree).expect("formats");
        assert_eq!(out, src);
        assert_eq!(super::lexes() - before, 2);
    }

    use super::*;

    fn f(src: &str) -> String {
        format_source(src).unwrap_or_else(|e| panic!("{src:?}: {e}"))
    }

    #[test]
    fn token_bounds_by_search_match_a_full_scan_at_every_offset() {
        for src in [
            "",
            "def f(x)\n  (x + 1)\nend\n",
            "x = \"a #{b(c)} d\"\nputs(%w[a b] , %i[c])\n",
            "if (a)\n  [1, (2)]\nelse\n  {k: (v)}\nend # c\n",
            "s = \"a\n  #{x(\"(\")}\"\nf((g(h)))\n",
        ] {
            let toks = lexed(src).unwrap();
            let r = Renderer::lossless_in(src, &toks);
            for pos in 0..=src.len() + 1 {
                let prev = r
                    .toks
                    .iter()
                    .rev()
                    .find(|t| t.span.end <= pos && t.kind != TokenKind::LParen)
                    .map_or(0, |t| t.span.end);
                let next = r
                    .toks
                    .iter()
                    .find(|t| t.span.start >= pos && t.kind != TokenKind::RParen)
                    .map_or(src.len(), |t| t.span.start);
                assert_eq!(
                    (r.prev_end(pos), r.next_start(pos)),
                    (prev, next),
                    "{src:?} at {pos}"
                );
            }
        }
    }

    #[test]
    fn comment_ranges_by_search_match_a_full_scan() {
        let src = "# a\ndef f(x)\n  # b\n  (x + 1) # c\nend # d\n# e\n";
        let toks = lexed(src).unwrap();
        let r = Renderer::lossless_in(src, &toks);
        for lo in 0..=src.len() + 1 {
            for hi in lo..=src.len() + 1 {
                let scan: Vec<usize> = r
                    .comments
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.span.start >= lo && c.span.start < hi)
                    .map(|(i, _)| i)
                    .collect();
                assert_eq!(
                    r.comments_from(lo, hi).collect::<Vec<_>>(),
                    scan,
                    "{lo}..{hi}"
                );
            }
        }
    }

    #[test]
    fn formatting_reads_in_proportion_to_the_number_of_definitions() {
        let reads = |n: usize| {
            let src: String = (0..n)
                .map(|i| format!("# note {i}\ndef f{i}(x, y)\n  a = (x + {i}) * y # why\n  if a > 10\n    a - 1\n  else\n    a + 1\n  end\nend\n\n"))
                .collect();
            let before = ordered::reads();
            format_source_lossless(&src).unwrap();
            ordered::reads() - before
        };
        let (small, large) = (reads(500), reads(2000));
        assert!(small > 500, "{small} reads: the lookups are not counted");
        assert!(
            large < 5 * small,
            "4x the definitions read {large} tokens and comments, against {small}"
        );
    }

    fn l(src: &str) -> String {
        format_source_lossless(src).unwrap_or_else(|e| panic!("{src:?}: {e}"))
    }

    #[test]
    fn optional_parameters_render_back_with_their_question_marks() {
        for src in [
            "def f(a, b?)\n  [a, b]\nend",
            "def f(a?, b?)\n  [a, b]\nend",
            "def f(a: Int, b?: Str) -> Int\n  [a, b]\nend",
            "def f(a, b?: Str) -> Int\n  [a, b]\nend",
            "def f(a, *r)\n  [a, r]\nend",
            "def f(a: Int, *r) -> Int\n  [a, r]\nend",
        ] {
            assert_eq!(f(src).trim(), src, "{src}");
            assert_eq!(l(src).trim(), src, "{src}");
        }
    }

    #[test]
    fn a_long_optional_parameter_list_breaks_one_per_line() {
        let src = "def configure(repository, revision, destination?, branch_name?, remote_name?, depth?)\n  repository\nend";
        let out = f(src);
        assert!(out.contains("branch_name?,\n"), "{out}");
        assert_eq!(f(out.trim()).trim(), out.trim());
    }

    // ---- the minimal-spelling law (§V.13) ---------------------------

    /// Both spellings parse to one tree, so both format to the SHORTER
    /// one. That is the law: spelling is not semantics.
    #[test]
    fn a_symbol_key_always_renders_as_the_shorthand() {
        assert_eq!(f("{a: 1}").trim(), "{a: 1}");
        assert_eq!(f("{:a => 1}").trim(), "{a: 1}");
    }

    /// And the rocket survives exactly where it is the only spelling of
    /// that tree — never as a style choice.
    #[test]
    fn a_non_symbol_key_keeps_the_rocket_because_it_must() {
        assert_eq!(f(r#"{"k" => 1}"#).trim(), r#"{"k" => 1}"#);
    }

    #[test]
    fn unary_forms_render_back_to_their_surface() {
        assert_eq!(f("-x").trim(), "-x");
        assert_eq!(f("!x").trim(), "not x");
        assert_eq!(f("not x").trim(), "not x");
        assert_eq!(f("not (a < b)").trim(), "not (a < b)");
        assert_eq!(f("!a == b").trim(), "(not a) == b");
        assert_eq!(f("not a and b").trim(), "not a and b");
        assert_eq!(f("!(a == b)").trim(), "a != b");
    }

    /// `else if … end end` and `elsif` are one tree; the shorter is rendered.
    #[test]
    fn an_else_holding_only_an_if_renders_as_elsif() {
        let nested = "if a\n  1\nelse\n  if b\n    2\n  else\n    3\n  end\nend";
        let chained = "if a\n  1\nelsif b\n  2\nelse\n  3\nend";
        assert_eq!(f(nested).trim(), chained);
        assert_eq!(f(chained).trim(), chained);
    }

    #[test]
    fn a_nil_test_is_written_as_the_predicate_from_each_spelling() {
        for src in ["a == nil", "nil == a", "a |> equal?(nil)", "not (a != nil)"] {
            assert_eq!(f(src).trim(), "a.nil?", "{src}");
        }
        assert_eq!(f("a != nil").trim(), "a != nil");
        assert_eq!(f("nil == nil").trim(), "nil == nil");
    }

    #[test]
    fn a_map_spread_keeps_its_place_among_the_entries() {
        assert_eq!(f("{a: 1,**c,b:}").trim(), "{a: 1, **c, b:}");
        assert_eq!(f("{**c}").trim(), "{**c}");
        assert_eq!(f("g(1,**c,b: 2)").trim(), "g(1, **c, b: 2)");
        assert_eq!(f("g(1, {**c})").trim(), "g(1, {**c})");
    }

    #[test]
    fn a_called_field_read_keeps_its_parentheses() {
        assert_eq!(f("(e.kind)()").trim(), "(e.kind)()");
    }

    // ---- structure ---------------------------------------------------

    #[test]
    fn precedence_is_preserved_without_redundant_parens() {
        assert_eq!(f("1 + 2 * 3").trim(), "1 + 2 * 3");
    }

    #[test]
    fn parens_are_emitted_only_where_precedence_requires_them() {
        assert_eq!(f("(1 + 2) * 3").trim(), "(1 + 2) * 3");
    }

    #[test]
    fn left_associativity_survives_the_round_trip() {
        assert_eq!(f("1 - 2 - 3").trim(), "1 - 2 - 3");
    }

    /// **An ordinary call renders as a call.**
    ///
    /// This is the assertion that was missing while the formatter turned
    /// every call into a send. `fact(n - 1)` became `(n - 1).fact` and all
    /// three formatting laws still passed, because a round-trip law cares
    /// about the tree and not about whether the text is readable.
    #[test]
    fn an_ordinary_call_renders_as_a_call() {
        assert_eq!(f("fact(6)").trim(), "fact(6)");
        assert_eq!(f("sum(10, 0)").trim(), "sum(10, 0)");
        assert_eq!(f("fact(n - 1)").trim(), "fact(n - 1)");
        assert_eq!(f("g(f(x))").trim(), "g(f(x))");
    }

    #[test]
    fn a_field_read_keeps_its_dot_and_a_send_is_refused_not_rewritten() {
        assert_eq!(f("user.name").trim(), "user.name");
        assert_eq!(f("a.b.c").trim(), "a.b.c");
        assert_eq!(f("f(x).status").trim(), "f(x).status");
        assert_eq!(f("(a + b).total").trim(), "(a + b).total");
        assert_eq!(f("(user.greet)(1, 2)").trim(), "(user.greet)(1, 2)");
        let e = format_source("user.greet(1, 2)").expect_err("a send has no one rendering");
        assert_eq!(e.code, Some("B0028"), "{e}");
        let e = format_source_lossless("user.greet(1, 2)").expect_err("nor a lossless one");
        assert!(e.to_string().contains("error[B0028]"), "{e}");
    }

    #[test]
    fn both_spellings_of_one_call_format_identically() {
        assert_eq!(f("x |> greet(1, 2)"), f("greet(x, 1, 2)"));
        assert_eq!(f("x |> f"), f("f(x)"));
    }

    #[test]
    fn def_and_if_render_as_blocks() {
        let out = f("def add(a,b)\n a+b\nend");
        assert_eq!(out.trim(), "def add(a, b)\n  a + b\nend");
    }

    #[test]
    fn if_else_renders_as_a_block() {
        let out = f("if a\n1\nelse\n2\nend");
        assert_eq!(out.trim(), "if a\n  1\nelse\n  2\nend");
    }

    #[test]
    fn nested_blocks_indent_cumulatively() {
        let out = f("def f(n)\nif n\n1\nend\nend");
        assert_eq!(out.trim(), "def f(n)\n  if n\n    1\n  end\nend");
    }

    #[test]
    fn floats_render_so_they_lex_back_as_floats() {
        assert_eq!(f("1.0").trim(), "1.0");
    }

    #[test]
    fn a_float_past_what_an_f64_holds_in_digits_keeps_its_exponent() {
        assert_eq!(render_float(1.5e307), "1.5e307");
        assert_eq!(render_float(1e300), "1.0e300");
        assert_eq!(render_float(-1.25e21), "-1.25e21");
        assert_eq!(render_float(5e-324), "5.0e-324");
        assert_eq!(render_float(1e20), "100000000000000000000.0");
        assert_eq!(render_float(1e-7), "0.0000001");
        assert_eq!(render_float(0.0), "0.0");
        assert_eq!(render_float(1000.0), "1000.0");
        for x in [
            1.5e307,
            1e300,
            -1.25e21,
            5e-324,
            1e-8,
            f64::MAX,
            f64::MIN_POSITIVE,
        ] {
            let text = render_float(x);
            assert!(text.len() <= 24, "{text}");
            let back: f64 = text.parse().expect("parses");
            assert_eq!(back.to_bits(), x.to_bits(), "{text}");
            assert_eq!(f(&text).trim(), text, "the formatter keeps {text}");
        }
    }

    #[test]
    fn strings_are_re_escaped() {
        assert_eq!(f(r#""a\tb""#).trim(), r#""a\tb""#);
        assert_eq!(render_literal(&Atom::Str("a\nb".into())), r#""a\nb""#);
    }

    #[test]
    fn a_line_break_in_a_string_is_written_as_its_lines() {
        assert_eq!(f(r#""a\nb""#).trim(), r#"join_lines(%w[a b])"#);
        assert_eq!(f(r#""a\n""#).trim(), r#"unlines(["a"])"#);
        assert_eq!(f(r#""\n""#).trim(), "line_break");
        let once = f(r#""a\nb""#);
        assert_eq!(f(&once), once);
    }

    // ---- the one layout (2026-09-27) --------------------------------

    /// A one-expression lambda that fits is the inline `(x) -> expr`; the
    /// block `fn … end` is only ever rendered broken, `end` aligned with the
    /// line `fn` is on.
    #[test]
    fn a_lambda_is_inline_when_it_fits_and_a_broken_block_otherwise() {
        assert_eq!(
            f("y = map(xs, fn(x) x * 2 end)").trim(),
            "y = map(xs, (x) -> x * 2)"
        );
        let multi = "each(xs, fn(x)\n  a(x)\n  b(x)\nend)";
        assert_eq!(
            f(multi).trim(),
            "each(\n  xs,\n  fn(x)\n    a(x)\n    b(x)\n  end\n)"
        );
        let long = "y = map(xs, fn(x) some_long_function_name(x, another_argument, a_third_argument_here, a_fourth_argument_here) end)";
        assert_eq!(
            f(long).trim(),
            "y = map(\n  xs,\n  fn(x)\n    some_long_function_name(\n      x,\n      another_argument,\n      a_third_argument_here,\n      a_fourth_argument_here\n    )\n  end\n)"
        );
    }

    /// An inline lambda is parenthesised as an operand, and inside an
    /// interpolation it stays on the string's line.
    #[test]
    fn an_inline_lambda_is_wrapped_as_an_operand_and_fits_in_interpolation() {
        assert_eq!(f("y = ((x) -> x) == g").trim(), "y = ((x) -> x) == g");
        assert_eq!(
            f("s = \"n: #{join(map(xs, fn(x) to_s(x) end), \", \")}\"").trim(),
            "s = \"n: #{join(map(xs, (x) -> to_s(x)), \", \")}\""
        );
    }

    /// A comment after an inline lambda that is a map value belongs to the
    /// map entry: building the block spelling beside the inline one must not
    /// take it.
    #[test]
    fn a_comment_after_an_inline_lambda_in_a_map_survives() {
        assert_eq!(
            l("g = {k: (a) -> a # c\n}\n"),
            "g = {\n  k: (a) -> a # c\n}\n"
        );
    }

    /// The hard rule: no formatted output holds `fn(...)` and its `end` on one
    /// line, whatever the source spelled.
    #[test]
    fn no_block_is_ever_rendered_on_one_line() {
        for src in [
            "f = fn(x) x end",
            "z = map(xs, fn(x) fn(y) x + y end end)",
            "each(xs, fn(x) a(x) end)",
            "each(xs, fn(x) a(x)\n b(x) end)",
        ] {
            for line in f(src).lines() {
                assert!(
                    !(line.contains("fn(") && line.trim_end().ends_with("end")),
                    "one-line block in {line:?}"
                );
            }
        }
    }

    /// Defect 3: a blank line between top-level forms that span lines; and
    /// the refinement — a run of one-line forms is not spread apart.
    #[test]
    fn top_level_rhythm() {
        assert_eq!(
            l("def a()\n  1\nend\ndef b()\n  2\nend\n"),
            "def a()\n  1\nend\n\ndef b()\n  2\nend\n"
        );
        assert_eq!(l("use(\"a\")\nuse(\"b\")\n"), "use(\"a\")\nuse(\"b\")\n");
        assert_eq!(l("x = 1\n\n\n\ny = 2\n"), "x = 1\n\ny = 2\n");
    }

    /// Defect 4: the author's blank line inside a body survives, collapsed to
    /// one, and none appears at a block's edges.
    #[test]
    fn a_blank_line_in_a_body_is_kept_as_one() {
        assert_eq!(
            l("def f()\n\n  a = 1\n\n\n  b = 2\n\nend\n"),
            "def f()\n  a = 1\n\n  b = 2\nend\n"
        );
    }

    /// Defect 5: the width is 80 and a map that does not fit breaks.
    #[test]
    fn a_long_map_breaks_one_entry_per_line() {
        let src =
            "{name: \"big\", value: total, alpha: alpha_value, beta: beta_value, doubled: another}";
        assert_eq!(
            f(src).trim(),
            "{\n  name: \"big\",\n  value: total,\n  alpha: alpha_value,\n  beta: beta_value,\n  doubled: another\n}"
        );
    }

    #[test]
    fn a_long_chain_breaks_after_each_operator() {
        let src =
            "ok = aaaaaaaaaaaaaaaa(x) && bbbbbbbbbbbbbbbbbbbbb(y) && cccccccccccccccccccc(z) && d";
        assert_eq!(
            f(src).trim(),
            "ok = aaaaaaaaaaaaaaaa(x) and\n  bbbbbbbbbbbbbbbbbbbbb(y) and\n  cccccccccccccccccccc(z) and\n  d"
        );
    }

    // ---- comments inside forms ---------------------------------------

    #[test]
    fn comments_inside_a_body_are_placed() {
        let src =
            "def f(x) # why f\n  # first\n  a = 1 # the a\n\n  # then\n  a + x\n  # after\nend\n";
        assert_eq!(l(src), src);
    }

    #[test]
    fn comments_inside_a_call_and_a_list_are_placed() {
        let src = "f(\n  # lead\n  a, # trail\n  b\n  # tail\n)\n";
        assert_eq!(l(src), src);
        let list = "[\n  1, # one\n  2\n]\n";
        assert_eq!(l(list), list);
    }

    #[test]
    fn a_comment_after_an_operator_is_placed() {
        let src = "ok = a and # the a\n  b\n";
        assert_eq!(l(src), src);
        assert_eq!(l("ok = a && # the a\n  b\n"), src);
    }

    /// The refusal is narrow and names its line.
    #[test]
    fn a_comment_between_a_binding_and_its_value_is_refused_by_line() {
        let src = "x = # no line for me\n  5\n";
        match format_source_lossless(src) {
            Err(FormatError::UnplaceableComments { count, lines }) => {
                assert_eq!((count, lines.as_str()), (1, "1"));
            }
            other => panic!("expected a refusal, got {other:?}"),
        }
    }
}
