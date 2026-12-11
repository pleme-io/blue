//! blue's surface syntax.
//!
//! Blue is a general-purpose language whose surface is Ruby/Elixir-shaped
//! and whose **program is a tatara-lisp value**. This crate is the join:
//! it lexes blue source and parses it directly into `tatara_lisp::Sexp`.
//!
//! There is deliberately no private blue AST in between. blue's first
//! tenet is that blue source parses *to tatara-lisp*, and an
//! intermediate tree would make homoiconicity a conversion step rather
//! than an identity — the difference between blue's macro story working
//! and merely being asserted.
//!
//! ```
//! use blue_lang_syntax::parse_expr;
//! let form = parse_expr("greet(user, 1)").unwrap();
//! assert_eq!(form.to_string(), "(greet user 1)");
//! let field = parse_expr("(user.greet)(1)").unwrap();
//! assert_eq!(field.to_string(), "((blue-field user :greet) 1)");
//! assert_eq!(parse_expr("user.greet(1)").unwrap_err().code, Some("B0028"));
//! ```

pub mod doc;
pub mod forms;
pub mod guard;
pub mod kigou;
pub mod lex;
pub mod parse;
pub mod pattern;
pub mod prose;
pub mod record;
pub mod render;
pub mod scope;
pub mod shebang;
pub mod spelling;
pub mod test_form;
pub mod test_stack;
pub mod try_op;
pub mod union;
pub mod words;
pub mod yakugo;

pub use forms::{Form, FORMS};
pub use lex::{lex, lex_lossless, LexError, Span, Token, TokenKind};
// Re-exported so a consumer walking blue trees does not have to depend on
// tatara-lisp directly just to name the node types blue emits.
pub use parse::{
    comments, comments_in, constant_text, documented_copies, is_callable_name, is_index_key,
    is_nested, is_one_segment, is_reserved_word, keyword_doc, lower_documented, parse_expr,
    parse_program, parse_program_checked, parse_program_documented,
    parse_program_documented_with_depth, parse_program_in, parse_program_spanned,
    parse_program_spanned_with_depth, parse_program_surface, parse_program_tree,
    parse_program_tree_in, parse_program_tree_shared, parse_program_tree_with_depth,
    parse_program_with_depth, parse_program_written, parses_on_this_thread, qualified, qualify,
    root_of, same_form, spell_level, spelling_notes, tree_lowerings, Comment, Infix, ParseError,
    BLOCK_KEYWORDS, BUILTIN_QUALIFIER, INFIX, LOWERED_ASSERT, LOWERED_ASSERT_PANICS,
    LOWERED_ATTEMPTED, LOWERED_CAUGHT, LOWERED_CONCAT, LOWERED_ENSURE, LOWERED_ERROR_MATCH,
    LOWERED_FAILED, LOWERED_FIELD, LOWERED_HEADS, LOWERED_KWARGS, LOWERED_MAP, LOWERED_MERGE,
    LOWERED_OPTIONAL_ARG, LOWERED_OPTIONAL_ARITY, LOWERED_RERAISE, LOWERED_SPLICE,
    LOWERED_TEST_META, MASTER_VERBS, MAX_EXPR_DEPTH, NIL_TEST, OPERATOR_KEYWORDS, OPTIONAL_MARKER,
    QUALIFIER, RESCUED, SURFACE_KEYWORDS, SYMBOL_SPELLINGS,
};
pub use spelling::{Note, Spelling};
pub use test_form::{
    is_meta, kind_of, meta_map, target_key, test_meta, test_parts, TestMeta, TestParts, TEST_KEYS,
    TEST_KINDS,
};
// `Spanned`/`SpannedForm` alongside `Sexp` for the same reason `Sexp` is here:
// the parser's real output is the spanned tree, and a consumer that wants a
// position should not have to add a tatara-lisp dependency to name the node it
// got a span from.
pub use tatara_lisp::{Atom, Sexp, Spanned, SpannedForm};
