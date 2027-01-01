//! One line for every name a blue program can call without a `use`.
//!
//! The interpreter [`crate::interpreter`] builds binds every name a blue call
//! can spell (`blue_lang_syntax::is_callable_name`); `docs/REFERENCE.md`
//! states the count, rendered from this table.
//! The reserved words among its bindings (`if`, `fn`, `case`, …) are described
//! with the keywords, and the kebab-case rest of tatara-lisp's stdlib is
//! unreachable, because the lexer reads `-` as an operator. Most are installed by tatara-lisp, which records no description,
//! and the rest by this crate's own layers. This table is where blue says what
//! each one does, in blue's calling form: `blue reference` prints it and
//! `docs/REFERENCE.md` is rendered from it.
//!
//! **Its names cannot drift from the runtime.** The tests of
//! `blue-lang-cli/src/reference.rs` compare it with a live interpreter in both
//! directions: a name the runtime binds with no row here, a row naming nothing
//! the runtime binds, and a signature whose parameter count disagrees with the
//! bound function's arity are each a red build. A new primitive therefore
//! arrives with its line or does not arrive.
//!
//! **A result stated in one shape is held to a row.** A call of builtins and
//! literals followed by `is`, `gives`, `answers` or `returns` and a literal
//! (`round(2.5) is 3`), or by `raises`, states a runtime fact, and the
//! markdown-laws check (`gen/markdown-laws.b`) holds it to the spec row whose
//! program is that call, which conformance runs on every evaluator: a fact
//! with no row, or one its row contradicts, is red. A result stated any other
//! way (an arrow, a value that is not a literal) is not read, and can drift.
//! Where a builtin is partial or surprising the line says so, because that is
//! what an author needs from it.
//!
//! # Signatures
//!
//! `name(a, b)` takes exactly two; `name(a[, b])` takes one or two;
//! `name(a, more...)` takes one or more. A name that is not a function (a
//! special form, a macro, a constant) is written the way a blue program uses
//! it, and its arity is not checked.

/// What a name is for, so a reference can group it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Topic {
    /// Evaluation forms: conditionals, bindings, quoting.
    Form,
    /// tatara-lisp forms whose arguments are Lisp shapes; usable from blue
    /// only where the shape is plain values.
    Lisp,
    Number,
    Text,
    List,
    Map,
    /// Functions that take or return functions.
    Function,
    /// Questions about a value's kind or sign.
    Predicate,
    Error,
    Json,
    Seam,
    Nix,
    Xml,
    File,
    Process,
    Environment,
    Terminal,
    Clock,
    /// NATS and HTTP over TCP.
    Network,
    /// The Linux kernel's own interfaces: bpf(2), perf events, their descriptors.
    Kernel,
    /// Sound played and captured, and a canvas drawn and shown.
    Device,
    Crypto,
    /// Delayed values.
    Lazy,
    /// Typed cells: the one place a value changes.
    Cell,
    /// tatara-lisp's channels and fibers.
    Concurrency,
    /// blue's own processes: spawn, mailboxes, links, supervision.
    Actor,
    /// Printing to the terminal.
    Output,
    /// The master verbs, dispatched on the subject's space.
    Dispatch,
}

impl Topic {
    /// Every topic, in the order a reference presents them.
    pub const ALL: &'static [Topic] = &[
        Topic::Form,
        Topic::Number,
        Topic::Text,
        Topic::List,
        Topic::Map,
        Topic::Dispatch,
        Topic::Function,
        Topic::Predicate,
        Topic::Error,
        Topic::Json,
        Topic::Seam,
        Topic::Nix,
        Topic::Xml,
        Topic::File,
        Topic::Process,
        Topic::Environment,
        Topic::Terminal,
        Topic::Clock,
        Topic::Network,
        Topic::Device,
        Topic::Kernel,
        Topic::Crypto,
        Topic::Output,
        Topic::Lazy,
        Topic::Cell,
        Topic::Concurrency,
        Topic::Actor,
        Topic::Lisp,
    ];

    /// The heading a reference gives the topic.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Topic::Form => "Forms",
            Topic::Lisp => "tatara-lisp forms",
            Topic::Number => "Numbers",
            Topic::Text => "Strings",
            Topic::List => "Lists",
            Topic::Map => "Maps",
            Topic::Function => "Functions",
            Topic::Predicate => "Predicates",
            Topic::Error => "Errors",
            Topic::Json => "JSON",
            Topic::Seam => "The seam's flat layout",
            Topic::Nix => "Nix source",
            Topic::Xml => "XML",
            Topic::File => "Files and paths",
            Topic::Process => "Processes",
            Topic::Environment => "Environment and arguments",
            Topic::Terminal => "Terminal input",
            Topic::Clock => "Time",
            Topic::Network => "Network",
            Topic::Device => "Sound and display",
            Topic::Kernel => "The Linux kernel",
            Topic::Crypto => "Hashing and signatures",
            Topic::Lazy => "Delayed values",
            Topic::Cell => "Cells",
            Topic::Concurrency => "Channels and fibers",
            Topic::Actor => "Blue processes and supervision",
            Topic::Output => "Terminal output",
            Topic::Dispatch => "Master verbs",
        }
    }

    /// What calling a name of this topic may do besides compute its answer
    /// from its arguments; `None` when that is all it does. Exhaustive, so a
    /// new topic decides here. The call memo (`blue-lang-mondou`'s `reach`)
    /// answers a call from its cache only when nothing the definition reaches
    /// has an effect.
    #[must_use]
    pub fn effect(self) -> Option<Effect> {
        match self {
            Topic::Form
            | Topic::Lisp
            | Topic::Number
            | Topic::Text
            | Topic::List
            | Topic::Map
            | Topic::Function
            | Topic::Predicate
            | Topic::Error
            | Topic::Json
            | Topic::Seam
            | Topic::Nix
            | Topic::Xml
            | Topic::Crypto
            | Topic::Lazy
            | Topic::Cell => None,
            Topic::File
            | Topic::Process
            | Topic::Environment
            | Topic::Terminal
            | Topic::Clock
            | Topic::Network
            | Topic::Device
            | Topic::Kernel => Some(Effect::Host),
            Topic::Output => Some(Effect::Output),
            Topic::Concurrency => Some(Effect::Concurrency),
            Topic::Actor => Some(Effect::Actor),
            Topic::Dispatch => Some(Effect::Dispatch),
        }
    }
}

/// What a call can do besides answer ([`Topic::effect`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Effect {
    /// Reaches the host: files, processes, the environment, the clock, the
    /// network (`blue_lang_waku::Capability::host_effects`).
    Host,
    /// Writes to the terminal.
    Output,
    /// Talks to a channel or a fiber.
    Concurrency,
    /// Talks to a blue process.
    Actor,
    /// Runs the handler a space registered for a master verb, which the
    /// program can replace between two equal calls.
    Dispatch,
}

impl Effect {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Effect::Host => "host",
            Effect::Output => "output",
            Effect::Concurrency => "concurrency",
            Effect::Actor => "process",
            Effect::Dispatch => "dispatch",
        }
    }
}

/// One bound name, described.
#[derive(Clone, Copy, Debug)]
pub struct NameDoc {
    pub name: &'static str,
    pub topic: Topic,
    /// How a blue program calls it. See the module docs for the grammar.
    pub signature: &'static str,
    /// One line: what it returns, and the trap in it when there is one.
    pub doc: &'static str,
}

/// `names! { topic: "name" "signature" "doc"; … }` — one row per name, so the
/// table reads as a table.
macro_rules! names {
    ($($topic:ident: $name:literal $sig:literal $doc:literal;)*) => {
        &[$(NameDoc { name: $name, topic: Topic::$topic, signature: $sig, doc: $doc },)*]
    };
}

/// Every name the full interpreter binds that a blue identifier can spell.
pub const NAMES: &[NameDoc] = names! {
    // ── forms ─────────────────────────────────────────────────────────────
    Form: "when" "when(c, body...)" "The body's last value when c is truthy, else nil. Written `if c … end`, the tree that runs the same (B0036).";
    Form: "define" "define(name, value)" "Bind a name. Written name = value; the formatter prints that form.";
    Form: "set!" "set!(name, value)" "Rebind an existing name. A name a forked process inherited is sealed and refuses it.";
    Form: "lambda" "(x) -> …" "The function form an anonymous function lowers to. Written `(x) -> x * 2` for one expression, or `fn(x)`, its statements and `end` over several lines; `lambda(…)` in source is a parse error.";
    Form: "quasiquote" "quote … end" "What quote with unquote lowers to inside defmacro.";
    Form: "try" "try(expr, catch(e(), handler))" "The Lisp form begin … rescue lowers to. Written `expr rescue fallback` or a begin … rescue e … end block (B0037).";
    Form: "while" "while(c, body)" "Evaluate body while c is truthy; nil. Needs set! to make progress, so map, filter and reduce are usually the better word.";
    Form: "comment" "comment(anything...)" "Ignores its arguments and is nil. Written as a `#` comment (B0103).";
    Form: "eval" "eval(form)" "Evaluate a quoted form.";
    Form: "macroexpand" "macroexpand(form)" "The expansion of a quoted macro call, for debugging a defmacro.";
    Form: "delay" "delay(expr)" "A promise that evaluates expr once, on the first force.";
    // ── tatara-lisp forms ─────────────────────────────────────────────────
    Lisp: "let" "(let ((x 1)) …)" "Lisp binding form; its binding list has no blue spelling. In blue, write x = 1.";
    Lisp: "letrec" "(letrec ((f …)) …)" "Lisp recursive binding; its binding list has no blue spelling. In blue, use def.";
    Lisp: "cond" "(cond (test expr) …)" "Lisp multi-way conditional; its clauses have no blue spelling. In blue, use if … elsif … end.";
    Lisp: "require" "(require …)" "tatara-lisp's module loader. In blue, use(\"pkg\") imports a bidama.";
    Lisp: "provide" "(provide …)" "tatara-lisp's module export. A bidama exports every def.";
    Lisp: "dolist" "(dolist (x xs) …)" "Lisp loop; its binding list has no blue spelling. In blue, map((x) -> …, xs).";
    Lisp: "doseq" "(doseq (x xs) …)" "Same as dolist. In blue, map((x) -> …, xs).";
    Lisp: "dotimes" "(dotimes (i n) …)" "Lisp counted loop. In blue, map((i) -> …, range(n)).";
    Lisp: "match" "(match v (pattern expr) …)" "Lisp pattern matching; its patterns have no blue spelling. blue's case destructures in its when patterns instead: rect(w, h), [x, *rest] and {name:} bind the names they hold.";
    Lisp: "defflow" "defflow(name, f, g, more...)" "Define name as a function that pipes its argument through f, then g: defflow(slug, trim, downcase).";
    Lisp: "defsm" "defsm(name, :initial, s, :transitions, [[from, event, to], …])" "Define a state machine. name(:send, event) moves it and returns the state; name(:current) reads it.";
    Lisp: "defstrategy" "defstrategy(name, :variant, f, …, :default, g)" "Define name(variant, args...) dispatching to the function under that keyword, or :default.";
    Lisp: "defvisitor" "defvisitor(name, :tag, f, …, :default, g)" "Define name(tagged) dispatching on the first element of a tagged list.";
    Lisp: "defactor" "defactor(name, initial, behaviour)" "Define name as a single-threaded actor with a mailbox, its state starting at initial. behaviour(state, message) gives the next state. name(:tell, m) queues m; name(:step!) handles the oldest message and answers the new state, or the state when the mailbox is empty; name(:state) reads the state.";
    Lisp: "read_forms" "read_forms(text)" "The tatara-lisp forms in text as data: lists, symbols, keywords and literals, what `blue ast --resolved` prints read back. Text that does not read raises :parse_error.";
    Lisp: "defcommand" "defcommand(bus, name, params, body)" "Register a command on a tatara-lisp command bus; params is a Lisp list.";
    Lisp: "defquery" "defquery(bus, name, params, body)" "Register a query on a tatara-lisp command bus; params is a Lisp list.";
    // ── numbers ───────────────────────────────────────────────────────────
    Number: "abs" "abs(x)" "Absolute value, keeping Int or Float.";
    Number: "bit_and" "bit_and(a, b)" "The bits set in both Ints, over all 64 bits in two's complement.";
    Number: "bit_or" "bit_or(a, b)" "The bits set in either Int, over all 64 bits in two's complement.";
    Number: "bit_xor" "bit_xor(a, b)" "The bits set in exactly one Int, over all 64 bits in two's complement.";
    Number: "bit_not" "bit_not(a)" "Every bit of the Int flipped: bit_not(0) is -1.";
    Number: "shift_left" "shift_left(a, n)" "The bits of a moved up n places, 0 to 63. Bits past the top are dropped: this word never raises on overflow.";
    Number: "shift_right" "shift_right(a, n)" "The bits of a moved down n places, 0 to 63, the sign copied in from the top.";
    Number: "shift_right_logical" "shift_right_logical(a, n)" "The bits of a moved down n places, 0 to 63, zeros moved in from the top.";
    Number: "wrapping_add" "wrapping_add(a, b)" "a + b modulo 2^64, where + raises on overflow.";
    Number: "wrapping_sub" "wrapping_sub(a, b)" "a - b modulo 2^64, where - raises on overflow.";
    Number: "wrapping_mul" "wrapping_mul(a, b)" "a * b modulo 2^64, where * raises on overflow.";
    Number: "unsigned_less?" "unsigned_less?(a, b)" "Whether a is below b, each read as an unsigned 64-bit value: unsigned_less?(1, -1) is true.";
    Number: "unsigned_div" "unsigned_div(a, b)" "The whole quotient of a and b, each read as an unsigned 64-bit value. A zero divisor raises :zero_division.";
    Number: "unsigned_mod" "unsigned_mod(a, b)" "The remainder of a and b, each read as an unsigned 64-bit value. A zero divisor raises :zero_division.";
    Number: "float_to_bits" "float_to_bits(x)" "The 64 bits of a Float (IEEE 754 binary64) as an Int: float_to_bits(1.0) is 4607182418800017408. Every Float has its own, NaN with its payload and -0.0 included.";
    Number: "float_from_bits" "float_from_bits(n)" "The Float that 64 bits spell, the inverse of float_to_bits.";
    Number: "min" "min(x, more...)" "The smallest argument. Takes numbers, not a list: min(*xs).";
    Number: "max" "max(x, more...)" "The largest argument. Takes numbers, not a list: max(*xs).";
    Number: "inc" "inc(x)" "x + 1.";
    Number: "dec" "dec(x)" "x - 1.";
    Number: "floor" "floor(x)" "The largest Int not above x. floor(a / b) is integer division.";
    Number: "ceiling" "ceiling(x)" "The smallest Int not below x.";
    Number: "round" "round(x)" "The nearest Int, halves away from zero: round(2.5) is 3, round(-2.5) is -3.";
    Number: "truncate" "truncate(x)" "The Int part of x, toward zero: truncate(-3.7) is -3.";
    Number: "mod" "mod(a, b)" "Euclidean remainder, never negative; what % lowers to.";
    Number: "modulo" "modulo(a, b)" "The same as mod.";
    Number: "rem" "rem(a, b)" "The same as mod here: rem(a, b) is read as a % b and written that way (B0036), so -7 % 3 is 2.";
    Number: "gcd" "gcd(xs...)" "Greatest common divisor of the arguments; 0 for none.";
    Number: "lcm" "lcm(xs...)" "Least common multiple of the arguments.";
    Number: "expt" "expt(base, power)" "base raised to power: expt(2, 10) is 1024.";
    Number: "sqrt" "sqrt(x)" "Square root, always a Float: sqrt(16) is 4.0, and 4.0 == 4.";
    Number: "exp" "exp(x)" "e to the x, a Float.";
    Number: "log" "log(x[, base])" "Natural logarithm, or log to base: log(8, 2) is 3.0.";
    Number: "sin" "sin(x)" "Sine of x radians.";
    Number: "cos" "cos(x)" "Cosine of x radians.";
    Number: "tan" "tan(x)" "Tangent of x radians.";
    Number: "asin" "asin(x)" "Arcsine; refuses x outside [-1, 1] rather than returning NaN.";
    Number: "acos" "acos(x)" "Arccosine; refuses x outside [-1, 1] rather than returning NaN.";
    Number: "atan" "atan(x)" "Arctangent in radians.";
    Number: "atan2" "atan2(y, x)" "The angle of the point (x, y); y comes first.";
    Number: "hypot" "hypot(x, y)" "sqrt(x * x + y * y) without the overflow: hypot(3, 4) is 5.0.";
    Number: "to_int" "to_int(x)" "An Int from a string or a number, truncating a Float; nil for text that is not an integer (\"3.7\" too).";
    Number: "to_int!" "to_int!(x)" "Like to_int, but raises instead of returning nil.";
    Number: "to_float" "to_float(x)" "A Float from a number or a numeric string.";
    Number: "compare" "compare(a, b)" "-1, 0 or 1. Total over two numbers or two strings, which < is not; mixing them raises.";
    // ── strings ───────────────────────────────────────────────────────────
    Text: "concat" "concat(x, more...)" "The text of every argument joined, each rendered with to_s. What interpolation lowers to.";
    Text: "to_s" "to_s(x)" "Text for any value (okite D0005, D0006): nil is \"\", 1.0 is \"1.0\", a list or map its blue literal, a keyword its name.";
    Text: "string" "string(x)" "tatara-lisp's rendering: :a stays \":a\" and a list prints as (1). Use to_s.";
    Text: "upcase" "upcase(s)" "The string in upper case. Raises on nil.";
    Text: "downcase" "downcase(s)" "The string in lower case. Raises on nil.";
    Text: "trim" "trim(s[, opts])" "The string without leading and trailing whitespace. opts: side: :both (default), :start or :end; chars: the characters to cut instead of whitespace. An unknown option raises :bad_option.";
    Text: "split" "split(s, sep)" "The fields between separators, empty ones kept (okite D0012): split(\"a,b,,\", \",\") is [\"a\", \"b\", \"\", \"\"]. An empty sep splits into characters.";
    Text: "join" "join(xs, sep)" "The elements' text with sep between. The LIST comes first here, and the string first in split.";
    Text: "join_lines" "join_lines(xs)" "The elements' text, one per line, with no newline after the last: what a string with a \\n escape is written as (B0065).";
    Text: "unlines" "unlines(xs)" "The elements' text, each followed by a newline: text that ends in a line break (B0065).";
    Text: "line_break" "line_break" "The one-character line-break string, \"\\n\" (B0065). `newline` prints one.";
    Text: "replace" "replace(s, from, to)" "Every occurrence of from replaced by to.";
    Text: "chars" "chars(s)" "The characters as one-character strings.";
    Text: "starts_with?" "starts_with?(s, prefix)" "Whether s begins with prefix.";
    Text: "ends_with?" "ends_with?(s, suffix)" "Whether s ends with suffix.";
    Text: "contains?" "contains?(s, sub)" "Whether the STRING s contains sub. On a list it raises: use member?(x, xs).";
    Text: "text_index" "text_index(s, sub, from)" "The character index of the first sub in s starting at or after from, or -1. One linear pass; moji's char_index wraps it.";
    Text: "text_last_index" "text_last_index(s, sub, from)" "The character index of the last sub in s starting at or before from, or -1. One linear pass.";
    Text: "text_bytes" "text_bytes(s)" "The UTF-8 bytes of a string, as a list of integers 0..255: text_bytes(\"é\") is [195, 169].";
    Text: "bytes_text" "bytes_text(bytes)" "The string whose UTF-8 bytes these are (a byte list or a string); nil when they are not UTF-8. An element outside 0..255 raises.";
    Text: "hex_encode" "hex_encode(bytes)" "The bytes (a byte list or a string's UTF-8) as lowercase hex, two digits each, in one native pass: hex_encode([0, 15, 255]) is \"000fff\". An element outside 0..255 raises. shinsuu's bytes_hex wraps it.";
    Text: "hex_decode" "hex_decode(text)" "The bytes an even run of hex digits (either case) spells, as a byte list, in one native pass; nil for an odd length or any other character. shinsuu's hex_bytes wraps it, after dropping spaces and line breaks.";
    // ── lists ─────────────────────────────────────────────────────────────
    List: "list" "list(xs...)" "A list of the arguments. Written [a, b].";
    List: "length" "length(seq)" "The length of a list or string. Raises on nil: retsu's size(xs) is total.";
    List: "count" "count(x)" "The number of elements; 0 for nil.";
    List: "nth" "nth(i, xs)" "The element at index i, from 0; nil past either end. The INDEX comes first.";
    List: "first" "first(xs)" "The first element; raises on []. retsu's first answers nil.";
    List: "second" "second(xs)" "The second element; raises when there is none.";
    List: "third" "third(xs)" "The third element; raises when there is none.";
    List: "fourth" "fourth(xs)" "The fourth element; raises when there is none.";
    List: "last" "last(xs)" "The last element; raises on []. retsu's last answers nil.";
    List: "rest" "rest(xs)" "All but the first; raises on []. retsu's rest answers [].";
    List: "next" "next(xs)" "All but the first; raises on [].";
    List: "butlast" "butlast(xs)" "All but the last; raises on [].";
    List: "car" "car(xs)" "The first element. Prefer first.";
    List: "cdr" "cdr(xs)" "All but the first ([] for a one-element list); raises on []. Prefer rest.";
    List: "cons" "cons(x, tail)" "A new list with x in front. Shares tail rather than copying it, and is in place when tail is held nowhere else.";
    List: "append" "append(lists...)" "The lists joined, in order; nil counts as []. Persistent: O(log n), sharing structure with the operands, and in place when the first list is held nowhere else (an accumulator in a tail call), so building a list one element at a time is linear.";
    List: "take" "take(n, xs)" "The first n elements, or all of them. The COUNT comes first.";
    List: "drop" "drop(n, xs)" "All but the first n. The COUNT comes first.";
    List: "reverse" "reverse(seq)" "The list or string backwards. Raises on nil.";
    List: "range" "range(a[, b][, step])" "Ints from a up to but not including b by step; range(n) is 0 to n - 1. Native, so any length is safe.";
    List: "flatten" "flatten(xs)" "Every nested list spliced in, to any depth.";
    List: "distinct" "distinct(xs)" "The elements with repeats removed, first occurrence kept, compared with ==.";
    List: "frequencies" "frequencies(xs)" "A map from each element to how many times it occurs.";
    List: "zip" "zip(xs, ys)" "[[x1, y1], [x2, y2], …], as long as the shorter list.";
    List: "interleave" "interleave(xs, ys)" "[x1, y1, x2, y2, …], as long as the shorter list allows.";
    List: "intersperse" "intersperse(sep, xs)" "xs with sep between each pair. The SEPARATOR comes first.";
    List: "position" "position(x, xs)" "The index of the first element == x, or -1.";
    List: "member?" "member?(x, xs)" "Whether some element == x. The ELEMENT comes first.";
    List: "partition" "partition(f, xs)" "[kept, rejected]: the elements f accepts, then the rest.";
    List: "sort_keyed" "sort_keyed(key, xs)" "A stable sort by key(x), under compare's rules; native, so safe at any length. Mixed key kinds raise.";
    List: "iterate" "iterate(f, x, n)" "[x, f(x), f(f(x)), …], n elements.";
    List: "repeatedly" "repeatedly(f, n)" "A list of n calls to the zero-argument function f. The FUNCTION comes first.";
    // ── maps ──────────────────────────────────────────────────────────────
    Map: "get" "get(m, k)" "The value at key k, or nil. Raises on nil and on a list.";
    Map: "assoc" "assoc(m, k, v)" "A new map with k set to v; m is unchanged. Persistent: O(log n), and in place when m is held nowhere else (an accumulator in a tail call). Raises on nil.";
    Map: "dissoc" "dissoc(m, k)" "A new map without k; unchanged when k is absent.";
    Dispatch: "verb_for" "verb_for(space, verb, f)" "Register f as the handler of a master verb for a space. The verb is one of read, need, has?, put, update, delete, create, diff, info, exists?; another name raises :usage. Registering again replaces. Spaces call it at the top of their bidama.";
    Dispatch: "space_for" "space_for(kind, space)" "Name the space that owns untagged values of a kind: :map, :list, :string, :int, :float, :bool, :keyword or :function. A kind already owned by another space raises :usage.";
    Dispatch: "in_space" "in_space(space, value)" "The value as a subject of a space: {space: s, of: value}. Master verbs call the space's handler with the value itself. A value already in another space raises :usage.";
    Dispatch: "space_of" "space_of(value)" "The space a master verb would dispatch the value to (its tag, else the owner of its kind), or nil.";
    Dispatch: "read" "read(source, more...)" "The whole content of a source, by the source's space: in_space(\"gitto\", repo) reads a file at a ref. Raises :usage when no space owns the subject or the space has no handler.";
    Dispatch: "need" "need(store, key, more...)" "One entry, raising :not_found when absent. A plain map goes to jisho.";
    Dispatch: "has?" "has?(store, key, more...)" "Whether the key is present. A plain map goes to jisho.";
    Dispatch: "put" "put(store, key, value, more...)" "Create or replace an entry; a plain map goes to jisho, which returns a new map.";
    Dispatch: "update" "update(store, key, f, more...)" "Replace an entry with f of the old value; raises :not_found when absent. A plain map goes to jisho.";
    Dispatch: "delete" "delete(store, key, more...)" "Make an entry absent; absent counts as done. A plain map goes to jisho; in_space(\"gitto\", repo) deletes a branch or tag.";
    Dispatch: "create" "create(store, key, value, more...)" "Add a new entry, refusing to overwrite; in_space(\"gitto\", repo) makes a branch or tag.";
    Dispatch: "diff" "diff(a, b, more...)" "The differences between two values as change records, by the space of a: diff(in_space(\"gitto\", repo), from, to) compares two refs.";
    Dispatch: "info" "info(subject, more...)" "The current state of the subject as a record: in_space(\"gitto\", repo) is the repository's state.";
    Dispatch: "exists?" "exists?(subject, more...)" "Whether the subject is there; in_space(\"gitto\", repo) asks about a ref.";
    Map: "dig" "dig(tree, keys...)" "The value at the path of keys through nested maps and lists, or nil at the first step that is absent or cannot be entered. A list takes an Int index, negative from the end; dig(tree) is tree.";
    Map: "bury" "bury(tree, keys..., value)" "A new tree with value at the path of keys, every missing level made as a map. Refuses with :bad_path when a value on the way is neither nil, a map nor a list, so data is never replaced silently; a list index may be one past the end; bury(tree, value) is value.";
    Map: "zipmap" "zipmap(keys, values)" "A map pairing keys with values, as long as the shorter list.";
    Map: "record_name" "record_name(v)" "The name a record carries, `pkg::point` for one a bidama declares; nil for any other value.";
    Map: "record_fields" "record_fields(r)" "A record's fields as a plain map, without its name: the map a service writes when its JSON carries no name. Anything but a record raises.";
    Map: "map_entries" "map_entries(m)" "Every [key, value] pair of a map, ordered by key, total over every key kind: nil, then false and true, then numbers by value (an Int before an equal Float, NaN last), then strings, symbols and keywords, each by its text; [] for nil.";
    // ── functions ─────────────────────────────────────────────────────────
    Function: "map" "map(f, xs, more...)" "f applied to each element; with two lists, f(x, y) pairwise. The FUNCTION comes first. nil maps to [].";
    Function: "filter" "filter(f, xs)" "The elements f accepts. The FUNCTION comes first.";
    Function: "remove" "remove(f, xs)" "The elements f rejects.";
    Function: "reduce" "reduce(f, [init, ]xs)" "Fold from the left: reduce((acc, x) -> …, 0, xs). Without init, the first element is the start.";
    Function: "foldl" "foldl(f, init, xs)" "reduce with an init: f(acc, x) from the left.";
    Function: "foldr" "foldr(f, init, xs)" "Fold from the right: f(x, acc).";
    Function: "find" "find(xs, f)" "The first element f accepts, or nil. The COLLECTION comes first; nil is the empty list. find(f, xs) is still answered, because tatara-lisp's state machines and buses call it so.";
    Function: "flat_map" "flat_map(xs, f)" "f applied to each element, the lists it returns joined in order (one level); f may return nil for none. The COLLECTION comes first.";
    Function: "group_by" "group_by(xs, f)" "A map from f(x) to the list of the elements with that key, each list in order. The key must be a scalar. The COLLECTION comes first.";
    Function: "some" "some(f, xs)" "true when f accepts an element, else nil (not false).";
    Function: "any?" "any?(f, xs)" "Whether f accepts some element; false for [].";
    Function: "every?" "every?(f, xs)" "Whether f accepts every element; true for [].";
    Function: "apply" "apply(f, args..., xs)" "Call f with the elements of the last list as its arguments. With f a name it is written as a splat, max(*xs) (B0042); apply stays for a function computed by an expression.";
    Function: "identity" "identity(x)" "x.";
    Function: "const" "const(x)" "A function that ignores its argument and returns x.";
    Function: "comp" "comp(f, g)" "The function x -> f(g(x)).";
    Function: "compose" "compose(fs...)" "Right to left: compose(f, g)(x) is f(g(x)).";
    Function: "pipe" "pipe(fs...)" "Left to right: pipe(f, g)(x) is g(f(x)).";
    Function: "partial" "partial(f, args...)" "f with its first arguments fixed: partial(f, 1)(2) is f(1, 2).";
    Function: "flip" "flip(f)" "f with its two arguments swapped.";
    Function: "juxt" "juxt(fs...)" "The function x -> [f(x), g(x), …].";
    Function: "tap" "tap(f, x)" "Call f(x) for its effect and return x.";
    Function: "memoize" "memoize(f)" "f, remembering each argument's answer.";
    Function: "def_hash" "def_hash(f)" "The engine's identity of the definition f is bound under, as b3: and 64 hex digits: the hash of its resolved tree and @doc, with each definition it names by that one's hash, so it changes exactly when f or anything f reaches changes, never on a rename. It is the def_hash that run's crash traces and receipts name for f. Nil for a function no definition binds (a lambda, a builtin) and in a door that identifies no program (a session, an appliance); blue run, test, profile and trace identify theirs. Reads no host state; raises unless f is a function.";
    Function: "volatile" "volatile(f)" "Declares that f must run on every call: neither f nor any definition reaching it is answered from the call memo. Nil; raises unless f is a function.";
    Function: "par_map" "par_map(f, xs)" "map(f, xs), on the project's schedulers when the work pays: the first call, timed, prices the rest, and the rest runs apart when it saves more than twice what a worker costs to start. f must only compute; it and each element travel as a spawned process's do, the slices are joined in order, so the answer is map's. A callback or element that cannot travel, or a worker that raises, maps on this thread, which raises the error map raises. blue run --timings counts each parallel map.";
    Function: "suspends" "suspends(f)" "Declares that f may suspend: it reaches receive, sleep_for, sleep_until or net_wait, directly or through what it calls. A restricted file must declare each definition that does (A-colour, B0101); one with no parameters is declared as suspends(() -> f). Nil; raises unless f is a function.";
    Function: "decorate" "decorate(f, keys-and-values...)" "f with metadata attached; it still calls as f.";
    Function: "visit" "visit(f, x)" "f(x).";
    // ── predicates ────────────────────────────────────────────────────────
    Predicate: "nil?" "nil?(x)" "Whether x is nil (okite D0010). x.nil? says the same and is the spelling blue writes (B0047).";
    Predicate: "bool?" "bool?(x)" "The same as boolean?, which is how it is written (B0036).";
    Predicate: "boolean?" "boolean?(x)" "Whether x is true or false.";
    Predicate: "integer?" "integer?(x)" "Whether x is an Int; integer?(1.0) is false.";
    Predicate: "float?" "float?(x)" "Whether x is a Float. 6 / 2 is the Int 3, while 7 / 2 is 3.5.";
    Predicate: "number?" "number?(x)" "Whether x is an Int or a Float.";
    Predicate: "string?" "string?(x)" "Whether x is a string.";
    Predicate: "keyword?" "keyword?(x)" "Whether x is a keyword such as :done.";
    Predicate: "symbol?" "symbol?(x)" "Whether x is a Lisp symbol; false for keywords.";
    Predicate: "list?" "list?(x)" "Whether x is a list. nil is not one: list?(nil) is false (okite D0010).";
    Predicate: "map?" "map?(x)" "Whether x is a map. A parsed JSON object is not one.";
    Predicate: "procedure?" "procedure?(x)" "Whether x can be called.";
    Predicate: "empty?" "empty?(xs)" "Whether xs is nil or has no elements.";
    Predicate: "null?" "null?(x)" "Whether x is nil or []. The Lisp word; prefer retsu's is_empty.";
    Predicate: "pair?" "pair?(x)" "Whether x is a non-empty list.";
    Predicate: "atom?" "atom?(x)" "Whether x is a scalar rather than a list; false for nil.";
    Predicate: "some?" "some?(x)" "Whether x is not nil.";
    Predicate: "even?" "even?(n)" "Whether n is even.";
    Predicate: "odd?" "odd?(n)" "Whether n is odd.";
    Predicate: "zero?" "zero?(n)" "Whether n is 0.";
    Predicate: "positive?" "positive?(n)" "Whether n > 0.";
    Predicate: "negative?" "negative?(n)" "Whether n < 0.";
    Predicate: "equal?" "equal?(a, b)" "Structural equality; what == lowers to.";
    Predicate: "eq?" "eq?(a, b)" "Identity: true for the same keyword or string, false for two equal lists. Use ==.";
    Predicate: "is?" "is?(x, type)" "Whether x has the type named by a keyword: is?(5, :int). Value first.";
    Predicate: "the" "the(type, x)" "x, after asserting its type: the(:int, 5). Type first.";
    Predicate: "cast" "cast(type, x)" "x checked against, or narrowed to, the type a keyword names: cast(:float, 5) is 5.0. Type first.";
    Predicate: "foreign?" "foreign?(x)" "Whether x is an opaque value a host handed in.";
    Predicate: "promise?" "promise?(x)" "Whether x is a delayed value.";
    Predicate: "chan?" "chan?(x)" "Whether x is a channel.";
    Predicate: "go?" "go?(x)" "Whether x is a fiber.";
    // ── errors ────────────────────────────────────────────────────────────
    Error: "raise" "raise(kind_or_error[, message[, opts]])" "Raise an error: raise(:not_found, \"no repo #{name}\"); opts is {data: value, cause: e}. raise(e) raises e again unchanged. Uncaught, the run prints kind: message, every cause, the stack, and exits 1. The error's fields are e.kind, e.message, e.data, e.cause and e.trace, the raise site as file:line.";
    Error: "error" "error(kind, message[, data])" "An error VALUE, raising nothing. throw(error(k, m)) is written raise(k, m) (B0037).";
    Error: "throw" "throw(err)" "Raise any value. Written raise(err) (B0037).";
    Error: "error?" "error?(x)" "Whether x is an error value; true inside a catch handler.";
    Error: "error_message" "error_message(e)" "The message of an error value. Written e.message (B0036).";
    Error: "error_kind" "error_kind(e)" "The kind of an error value, a keyword. Written e.kind (B0036).";
    Error: "gensym" "gensym([prefix])" "A fresh unique symbol, for macros that need a private name.";
    Lisp: "chain_rules" "chain_rules" "Every conversion-chain rewrite the check stage, the formatter and the evaluator share, as [id, slug, outer, soundness, cases] rows; a case is [label, kind or nil, lhs, rhs] with lhs and rhs one-parameter lambda forms for eval. okite's laws evaluate both sides.";
    Lisp: "builtin_names" "builtin_names" "Every name this reference documents, as strings: what a bare name falls to when no definition or import has it. A catalogue reads it to say which definitions share a builtin's name.";
    // ── JSON ──────────────────────────────────────────────────────────────
    Json: "json_parse" "json_parse(text)" "Parse JSON. An object becomes a list of [key, value] pairs, not a map; read it with json_get or deeta. null is nil.";
    Json: "json_read" "json_read(text)" "Parse JSON with every object a map keyed by its field names, read with get and map_entries; an array is a list, null is nil.";
    Json: "json_stringify" "json_stringify(v)" "Compact JSON text, a map's keys sorted, a keyword as its name.";
    Json: "json_write" "json_write(v)" "Compact JSON text where a list is always an array and a map is always an object, the inverse of json_read: an array of [string, value] pairs stays an array, a map's keys sorted, a keyword as its name.";
    Json: "json_canonical" "json_canonical(text)" "The JSON document in text as canonical JSON: every object's keys sorted, no whitespace, numbers and strings as serde_json writes them, so equal documents hash alike. Unlike json_stringify(json_read(text)), an array of [string, value] pairs stays an array. Raises when text is not JSON.";
    Json: "json_get" "json_get(obj, key)" "The field of a parsed JSON object, or nil. Raises when obj is not an object.";
    Json: "json_get_or" "json_get_or(obj, key, default)" "The field of a parsed JSON object, or default.";
    // ── the seam ───────────────────────────────────────────────
    Seam: "seam_emit" "seam_emit(v[, catalogue])" "v in the seam's flat layout (docs/BLUE-SEAM.md) as hex text, in the version the named catalogue emits: canonical, so equal values emit equal text on every backend. Raises when v has no seam form, a function for one, or when no catalogue has the name.";
    Seam: "seam_take" "seam_take(hex[, catalogue])" "The value a seam buffer holds, after the verifier admits it under the named catalogue: a version the catalogue does not hold is bad_version, a tag that version does not define is bad_tag. Raises when hex is not hex or the verifier refuses the buffer, and names the fault.";
    Seam: "seam_tags" "seam_tags(hex[, catalogue])" "The node tags a verified seam buffer carries, as the bytes on the wire, ascending and each once: what its emitter emits, which the ABI matrix counts against a retired tag.";
    Seam: "seam_schema" "seam_schema([catalogue])" "A seam catalogue as data (\"shipping\", what every backend reads and emits, when none is named; \"overlap-fixture\" adds a version 2 for the cross-version rows): {name, emits, versions, faults}, each version {version, note, tags} and each tag {code, name, layout, standing, replacement, emitted}. faults lists every break of the evolution law (docs/BACKENDS-ABI.md §7), empty when it holds.";
    Nix: "nix_parse" "nix_parse(source)" "Nix source as rnix's lossless syntax tree: {root, errors}. A node is {kind, start, end, children}, a token {kind, start, end, text}; kinds are rnix's names (NODE_ATTR_SET, TOKEN_IDENT), offsets count characters, and each error is {message, start, end}. The nikkusu bidama queries it.";
    Xml: "xml_parse" "xml_parse(text)" "Parse an XML document to its root element, a map {name, attributes, children, text}: name keeps its namespace prefix, attributes maps each name to its unescaped value, children lists the child elements, text joins the element's own character data (whitespace between child elements dropped). Comments, processing instructions and the DOCTYPE are dropped. Only the five predefined entities and character references expand: a DTD entity declaration or any other reference raises :xml_refused, so nothing is fetched or multiplied. A document that is not well-formed raises :xml_malformed. The maakuappu bidama queries it.";
    Xml: "xml_render" "xml_render(element)" "An element map as XML text, escaped so xml_parse reads it back equal: attributes in key order, an element with no text and no children as <name/>. A name that is not an XML name, a character XML 1.0 cannot hold or a value of the wrong kind raises :xml_refused.";
    // ── files ─────────────────────────────────────────────────────────────
    File: "read_bytes" "read_bytes(path[, offset, length])" "The file's bytes as a list of integers 0..255, or the length bytes from offset. Past the end there are fewer, or none. Raises when it cannot be read.";
    File: "read_u32s" "read_u32s(path, offset, count)" "count little-endian 32-bit integers from offset, as a list; fewer past the end. Raises when the file cannot be read.";
    File: "write_bytes" "write_bytes(path, bytes[, at])" "Write a byte list or string to path, replacing what is there; with at, only the bytes from that offset on are replaced, and a gap past the end reads as zeros. Nil.";
    File: "resize_file" "resize_file(path, size)" "Cut a file to size bytes, or extend it with zeros. Nil; raises when nothing is there.";
    File: "read_file" "read_file(path)" "The file's text. Raises when it cannot be read; shisutemu's read_or(path, default) does not.";
    File: "write_file" "write_file(path, text)" "Replace the file's contents with text; nil.";
    File: "write_program" "write_program(path, text)" "Write a blue program in its canonical form: text through the formatter, then to the file; raises when text does not parse. Every producer of a .b file writes with it (B0064).";
    File: "append_file" "append_file(path, text)" "Add text to the end of the file, creating it; nil.";
    File: "rename_file" "rename_file(from, to)" "Move a file, atomically on one filesystem: write a temporary beside to, then rename.";
    File: "rm" "rm(path)" "Delete a file; raises when it is absent.";
    File: "rm_rf" "rm_rf(path)" "Delete a file or a directory tree; nil when there is nothing.";
    File: "mkdir" "mkdir(path)" "Create one directory; nil if it exists.";
    File: "mkdir_p" "mkdir_p(path)" "Create a directory and its parents.";
    File: "temp_dir" "temp_dir(label)" "A new, empty directory under TMPDIR named after label, owned by this run: removed when the run ends, however it ends. fairu's with_temp_dir(label, f) removes it when f returns.";
    File: "path_exists" "path_exists(path)" "Whether anything is at path.";
    File: "is_file?" "is_file?(path)" "Whether path is a regular file.";
    File: "is_dir?" "is_dir?(path)" "Whether path is a directory.";
    File: "file_size" "file_size(path)" "The size in bytes.";
    File: "file_mtime_ms" "file_mtime_ms(path)" "The last modification time, in Unix milliseconds.";
    File: "file_status" "file_status(path[, follow])" "What the machine keeps about a path: {kind:, size:, mode:, links:, inode:, device:, owner:, group:, accessed:, modified:, changed:}. kind is :file, :dir, :link, :pipe, :socket, :char_device, :block_device or :other, mode is the permission bits, and the times are Unix nanoseconds. A link is followed unless follow is false. Raises when nothing is there.";
    File: "ls" "ls(dir)" "The entries of a directory as full paths, sorted.";
    File: "walk_dir" "walk_dir(root)" "Every file under root, as paths, in no fixed order: sort before comparing.";
    File: "glob" "glob(pattern)" "Paths matching * and ** relative to the current directory. An absolute pattern finds nothing; walk_dir and filter instead.";
    File: "path_join" "path_join(part, more...)" "The parts joined with /.";
    File: "path_basename" "path_basename(path)" "The last component: \"b.txt\" of \"a/b.txt\".";
    File: "path_dirname" "path_dirname(path)" "Everything before the last component.";
    File: "path_extension" "path_extension(path)" "The extension without its dot, or nil.";
    File: "cwd" "cwd" "The current directory.";
    File: "append_log" "append_log(log, record)" "Add one record, a line of text, to the end of an append-only log, creating the log and its directories; nil. A record holding a newline or not a string raises :bad_option, and a log whose last record is torn raises :parse_error, writing nothing. Needs the storage_append capability, which filesystem holds; nothing in it truncates, overwrites or removes.";
    File: "read_log" "read_log(log)" "Every record append_log wrote to a log, in order, as strings. An absent log raises :not_found, and one whose last record is torn raises :parse_error. Needs the storage_append capability, which filesystem holds.";
    Device: "play_audio" "play_audio(clip)" "Play a clip, {rate:, channels:, samples:} with the samples interleaved numbers from -1.0 to 1.0, on the default output device, and answer nil once it has played. A clip that is not whole frames of such samples raises :bad_option; a host with no audio system raises :unsupported, and one with no output device :not_found. Needs the audio_out capability.";
    Device: "audio_out_format" "audio_out_format" "The default output device's format, {rate:, channels:}, or nil when there is none. Needs the audio_out capability.";
    Device: "capture_audio" "capture_audio(frames, format)" "Capture frames frames (0 to 16777216) from the default input device in format {rate:, channels:}: a clip {rate:, channels:, samples:}. A bad count or format raises :bad_option; a host with no audio system raises :unsupported, one with no input device :not_found, and a device that stalls :timeout. Needs the audio_in capability.";
    Device: "audio_in_format" "audio_in_format" "The default input device's format, {rate:, channels:}, or nil when there is none. Needs the audio_in capability.";
    Device: "canvas_open" "canvas_open(opts)" "A black canvas of opts {width:, height:} pixels, 1 to 4096 each, titled opts title: (\"blue\"), shown by the canvas server listening at $BLUE_CANVAS_SOCKET, else $XDG_RUNTIME_DIR/garasu/canvas.sock. No server listening raises :not_found. Needs the display capability.";
    Device: "canvas_clear" "canvas_clear(canvas, color)" "Fill the canvas with a color, \"#rgb\" or \"#rrggbb\"; nil. What is drawn shows at the next canvas_present. Needs the display capability.";
    Device: "canvas_fill_rect" "canvas_fill_rect(canvas, x, y, width, height, color)" "Fill a rectangle with its top left at x, y, clipped to the canvas; nil. Needs the display capability.";
    Device: "canvas_text" "canvas_text(canvas, x, y, text, color)" "Draw text in an 8 by 8 pixel font with its top left at x, y, one cell a character; a character outside printable ASCII draws as ?. nil. Needs the display capability.";
    Device: "canvas_present" "canvas_present(canvas)" "Show what has been drawn: canvas_pixel reads it, and the canvas server receives it. Needs the display capability.";
    Device: "canvas_pixel" "canvas_pixel(canvas, x, y)" "The shown color at x, y as \"#rrggbb\", or nil outside the canvas. Needs the display capability.";
    Device: "canvas_close" "canvas_close(canvas)" "Close the canvas; nil. Closing twice is done, and any other word on a closed canvas raises :closed. Needs the display capability.";
    // ── processes ─────────────────────────────────────────────────────────
    Process: "exec_capture" "exec_capture(cmd, args...)" "Run a command, no shell: [[:status, n], [:stdout, s], [:stderr, s]], a keyed list read by field: cap.status, cap.stdout, cap.stderr.";
    Process: "exec_check" "exec_check(cmd, args...)" "Run a command, no shell; its exit status as an Int. Output passes through.";
    Process: "exec_ok?" "exec_ok?(cmd, args...)" "Whether a command exits 0.";
    Process: "exec_with_stdin" "exec_with_stdin(input, cmd, args...)" "exec_capture, with input written to the command's stdin. The INPUT comes first.";
    Process: "exec_exchange" "exec_exchange(bytes, n, ms, cmd, args...)" "One request and reply over a child's stdio, for binary protocols: bytes (Ints 0..=255) are written and stdin stays open until n bytes of stdout arrive, stdout closes or ms pass; stdin then closes, and a child still running at ms is ended. :stdout is the list of bytes read, :status -1 when the child had to be ended.";
    Process: "exec_within" "exec_within(ms, cmd, args...)" "Run a command, no shell, for at most ms: the capture form of exec_capture plus [:timed_out, b]. A child still running at ms is ended with its whole process group, and :status is -1.";
    Process: "exec_open" "exec_open([opts, ]cmd, args...)" "Start a command, no shell, and answer at once, in opts dir: with the variables of opts env: ([[name, value], …]) added, or with only those when opts alone: is true, and with stderr joined to stdout (:stderr is then nil) when opts merged: is true: [[:child, c], [:pid, n], [:stdin, h], [:stdout, h], [:stderr, h]]. net_wait waits on each h, tcp_read reads stdout and stderr, tcp_write writes stdin and tcp_close closes it. The child leads its own process group, and one still running when c is dropped is ended with that group.";
    Process: "exec_ended" "exec_ended(child)" "How the child of exec_open ended, without waiting: nil while it runs, then [[:status, n], [:signal, n]], where :status is -1 for a child a signal ended and :signal is nil for one that left by itself.";
    Process: "exec_with_env" "exec_with_env(env, cmd, args...)" "exec_capture with extra environment variables, given as [[name, value], …].";
    Process: "exec_into" "exec_into(env, cmd, args...)" "Replace this process with a command run with extra environment variables, given as [[name, value], …]; stdio is inherited. Returns only by raising, when the command cannot start.";
    Process: "exit_with" "exit_with(code)" "End the program now with this exit status, after flushing stdout and stderr. A typed outcome a caller must branch on (EX_TEMPFAIL 75 for a hold) leaves this way, not as an uncaught error.";
    Process: "sh_exec" "sh_exec(script)" "Run a script through sh; the same result as exec_capture. Prefer exec_capture, which cannot be injected into.";
    // ── environment ───────────────────────────────────────────────────────
    Environment: "getenv" "getenv(name[, default])" "An environment variable, or default (nil when none is given).";
    Environment: "env_required" "env_required(name)" "An environment variable; raises, naming it, when unset.";
    Environment: "env_push" "env_push(pairs)" "Lay [[name, value], …] over the environment for this thread: getenv and env_required read the innermost layer first. Pair it with env_pop; tesuto's with_env scopes both.";
    Environment: "env_pop" "env_pop" "Drop the innermost env_push layer.";
    Environment: "stdin_push" "stdin_push(lines)" "Lay the lines over standard input for this thread: read_line_stdin answers them in order, then nil. Pair it with stdin_pop; tesuto's with_stdin scopes both.";
    Environment: "stdin_pop" "stdin_pop" "Drop the innermost stdin_push layer.";
    Environment: "argv" "argv" "The program's own arguments: what follows the file in blue run file -- a b.";
    Environment: "argv_get" "argv_get(i[, default])" "One argument by index, or default.";
    Terminal: "read_line" "read_line" "One line from standard input without its line break, or nil at the end of input. Needs the terminal capability.";
    Terminal: "read_line_stdin" "read_line_stdin" "One line from standard input without its line break, or nil at the end of input. Needs no terminal: a program that serves requests over a pipe reads with it.";
    Terminal: "is_terminal" "is_terminal(fd)" "Whether the stream fd (0 input, 1 output, 2 errors) is a terminal; false for any other number. Needs the terminal capability.";
    Environment: "self_exe" "self_exe" "The path of the blue running this program, or nil outside the CLI. Spawn it to run blue; a sandbox has no blue on PATH.";
    // ── time ──────────────────────────────────────────────────────────────
    Clock: "now" "now" "Unix time in seconds.";
    Clock: "now_ms" "now_ms" "Unix time in milliseconds.";
    Clock: "now_ns" "now_ns" "Unix time in nanoseconds.";
    Clock: "now_rfc3339" "now_rfc3339" "The current UTC time as RFC 3339 text.";
    Clock: "elapsed_since" "elapsed_since(start_ns)" "Nanoseconds since start_ns, a value of now_ns.";
    Clock: "sleep" "sleep(seconds)" "Pause for whole seconds.";
    Clock: "sleep_ms" "sleep_ms(ms)" "Pause for milliseconds.";
    // ── network ───────────────────────────────────────────────────────────
    Kernel: "bpf_syscall" "bpf_syscall(command, size, fields, fd_result)" "One bpf(2) call on a struct of size bytes built from fields, each [offset, kind, value]: kind :u8 :u16 :u32 :u64 an integer, :bytes bytes laid in place, :in bytes whose address goes at offset, :out a capacity whose buffer's address goes there, :inout bytes whose buffer comes back, :strings names whose array of pointers' address goes there, :fd a descriptor's number. Answers {ret:, errno:, attr:, out:, fd:}: errno nil on success, attr the struct after the call, out each :out and :inout buffer in order, fd a descriptor when fd_result is true and the call made one. The kernel's refusal is an answer, so a verifier log comes back with it. Off Linux raises :unsupported. Needs the kernel_bpf capability, which holds the kernel: grant it to what would otherwise run as root.";
    Kernel: "perf_event_open" "perf_event_open(size, fields, pid, cpu, group, flags)" "A perf event descriptor for a struct of size bytes built from fields as bpf_syscall builds its own, a pid and a cpu; group is a descriptor or nil. A refusal raises :kernel_refused with data {errno:}. Off Linux raises :unsupported. Needs the kernel_bpf capability.";
    Kernel: "fd_open" "fd_open(path)" "A kernel descriptor on a path, opened read-only: a cgroup directory, a network namespace file. A refusal raises :kernel_refused with data {errno:}. Needs the kernel_bpf capability.";
    Kernel: "fd_ioctl" "fd_ioctl(fd, request, argument)" "ioctl(2) on a kernel descriptor: the call's result. A refusal raises :kernel_refused with data {errno:}. Needs the kernel_bpf capability.";
    Kernel: "fd_close" "fd_close(fd)" "Close a kernel descriptor now rather than when its last reference goes. A second close does nothing. Nil. Needs the kernel_bpf capability.";
    Kernel: "fd_number" "fd_number(fd)" "A kernel descriptor's number, nil once it is closed. Needs the kernel_bpf capability.";
    Kernel: "ringbuf_open" "ringbuf_open(map_fd, size)" "A consumer of a BPF ring buffer map whose size in bytes is a power of two: the map's pages mapped into this process. Off Linux raises :unsupported. Needs the kernel_bpf capability.";
    Kernel: "ringbuf_next" "ringbuf_next(ring, timeout_ms)" "The next record's bytes, waiting at most timeout_ms (0 only checks); nil when none came. A discarded record is skipped. Needs the kernel_bpf capability.";
    Network: "nats_connect" "nats_connect(url[, timeout_ms])" "A NATS connection to nats://[user:pass@|token@]host[:port] (port 4222), confirmed by a PING before it returns. Plain TCP: a server requiring TLS is refused. Raises when it cannot connect.";
    Network: "nats_publish" "nats_publish(conn, subject, payload[, reply])" "Publish a string to one subject (no wildcards); nil. With reply, the receiver answers there (a JetStream pull names its inbox this way). Also answers the server's pings, so a publish-only loop stays connected.";
    Network: "nats_inbox" "nats_inbox(conn)" "A fresh reply subject unique to this connection, for nats_subscribe and the reply of nats_publish.";
    Network: "nats_request" "nats_request(conn, subject, payload, timeout_ms)" "Publish and wait for one reply; the reply's payload as a string. Raises on timeout and when no one is subscribed (no responders).";
    Network: "nats_subscribe" "nats_subscribe(conn, subject[, queue])" "A subscription to a subject, wildcards * and > allowed; with a queue group, one member of the group gets each message. Read it with nats_next_message.";
    Network: "nats_next_message" "nats_next_message(sub, timeout_ms)" "{subject:, payload:, status:, headers:, reply:} for the next message, waiting at most timeout_ms (0 only checks); nil when none came. status is the header block's code (JetStream's 404 and 408) or nil, headers its text or nil. reply is nil unless the sender wants an answer: publish to it.";
    Network: "nats_unsubscribe" "nats_unsubscribe(sub)" "Stop a subscription; messages already queued for it are dropped. nil.";
    Network: "nats_close" "nats_close(conn)" "Close the connection; every later call on it raises. nil.";
    Network: "http_request" "http_request(method, url, headers, body, timeout_ms)" "One HTTP/1.1 request to an http:// url, or to an https:// url over TLS (rustls, the server's certificate verified against the Mozilla roots, or against the authorities in the PEM file BLUE_TLS_ROOTS names, which then stand in their place; the wasm targets refuse it by name): {status:, headers:, body:}, headers as lower-case [name, value] pairs. headers is nil, a map or [[name, value], …]; body is nil or a string. Any status is an answer; only a failed exchange raises. timeout_ms nil is measured: ten times the slowest answer the host gave this process, at least 1 s, or 30 s for a host not yet heard from.";
    Network: "http_batch" "http_batch(requests)" "Each request, a list [method, url, headers, body, timeout_ms] as http_request takes, sent at once, each on a thread of its own where the host gives threads, else one after another: the answers in the order the requests are listed, or the error of the first that failed in that order. The cascade's rule PERFORMANCE R18 writes it for a run of reads a definition makes one after another; --timings counts each batch.";
    Network: "http_pipe" "http_pipe(method, url, headers, body_file, timeout_ms)" "One HTTP/1.1 request whose body and reply are files, never values: body_file (a path, or nil) is streamed to the upstream, and the reply's body is spooled to a temp file: {status:, headers:, body_file:}, body_file nil for HEAD, 204 and 304. Hand body_file to http_respond's {file:} and remove it with rm_rf once answered. One deadline for the whole call, reset per chunk; a failed or truncated exchange raises and leaves no spool.";
    Network: "tcp_connect_ms" "tcp_connect_ms(host, port, timeout_ms)" "Open one TCP connection to host:port and close it at once: the milliseconds the connect took, the handshake only (name resolution is not counted). A failed connect is an answer, not a raise: [:error, why, detail], why one of :unresolved, :timeout, :refused, :unreachable or :failed. A bad port or timeout raises.";
    Network: "tcp_listen" "tcp_listen(addr)" "A non-blocking TCP listener bound to addr (host:port; port 0 picks one), or, for unix:/path, a listener at that path, which must not be there yet and stays after the close. Wait for a connection with net_wait([[l, :read]]), then tcp_accept. Raises when it cannot bind.";
    Network: "tcp_port" "tcp_port(listener)" "The port a listener from tcp_listen is bound to. Raises for one at a path.";
    Network: "tcp_accept" "tcp_accept(listener)" "The next waiting connection, non-blocking, or nil when none is waiting. Never blocks.";
    Network: "tcp_connect" "tcp_connect(addr, timeout_ms)" "A non-blocking TCP connection to addr (host:port), connected within timeout_ms, or, for unix:/path, one to the listener at that path. Raises when it cannot connect.";
    Network: "serial_open" "serial_open(path)" "A serial port (a USB CDC-ACM device, /dev/cu.*) opened raw: cfmakeraw, CLOCAL and CREAD, no line discipline, 921600 carried to the device. The handle is a connection: the tcp words and net_wait drive it unchanged.";
    Network: "usb_control_in" "usb_control_in(vid, pid, request_type, request, value, index, length, timeout_ms)" "One raw USB control transfer, device-to-host, to the default endpoint of the first attached device with that vendor and product id: the bytes it returned. request_type is the whole bmRequestType byte (direction is always in). The reach a BootRom protocol needs when its SETUP packet is one no serial channel carries. Raises when no such device is attached or the transfer fails.";
    Network: "tcp_read" "tcp_read(conn, max)" "At most max bytes as a list of Ints: [] when none are ready, nil when the peer has closed (or after tcp_close). Never blocks; wait with net_wait([[conn, :read]]).";
    Network: "tcp_write" "tcp_write(conn, bytes)" "Write bytes (a list of Ints 0 to 255, or a string) without blocking: how many went out, 0 when the socket is full. The caller keeps the rest and waits with net_wait([[conn, :write]]).";
    Network: "tcp_close" "tcp_close(x[, :write])" "Close a connection, a listener or a socket from udp_open. Closing twice is done. With :write only this side of a connection ends: the peer reads what is on its way and then nil, and this side can still read. nil.";
    Network: "udp_open" "udp_open(addr)" "A socket for datagrams, bound to host:port (port 0 picks a free one; net_ends says which). Wait for it with net_wait and close it with tcp_close. Raises when the address cannot be bound.";
    Network: "udp_send" "udp_send(socket, bytes, to)" "Send one datagram, whole, to host:port: true when it went out, false when the socket is full and net_wait([[socket, :write]]) should be asked first. Raises when it is longer than the network carries.";
    Network: "udp_read" "udp_read(socket[, :peek])" "The next datagram as [bytes, from], where from is the sender's host:port; nil when none is there. An empty datagram is [[], from]. With :peek it stays for the next read.";
    Network: "net_ends" "net_ends(x)" "The two ends of a connection, a listener or a datagram socket: {here:, there:}, each host:port, or unix:/path for a socket at a path (unix: for an end with no path); nil for an end it does not have.";
    Network: "net_wait" "net_wait(interests[, timeout_ms])" "Wait until a handle is ready: interests are [[handle, :read | :write | :both], …] of tcp_listen, tcp_accept and tcp_connect handles; the answer is [[handle, :read | :write | :closed], …], or [] when timeout_ms passed on the node clock (nil or no timeout waits as long as it takes; 0 only checks). Level-triggered, over poll(2). A process waiting here parks: every other process runs, and timers fire; the program waiting here drives them. A deadline or timeout around the wait raises :timeout at it. On the virtual clock a wait with nothing ready jumps to the next deadline, and a wait with no deadline waits on the sockets in real time. With blue run --record, each answer and the node time it came at go on the run's tape.";
    Network: "pg_connect" "pg_connect(url[, timeout_ms])" "A PostgreSQL connection to postgres://user@host[:port]/database (a password, when the server asks for one, rides in the url's userinfo after a colon), speaking the wire protocol over plain TCP: trust, password and SCRAM-SHA-256 authentication; md5 and TLS are refused by name. Raises when it cannot connect.";
    Network: "pg_query" "pg_query(conn, sql, params)" "One statement with $1… parameters (nil, true/false, numbers or text): {columns:, rows:, command:}, each row a map from column name to value, integers, floats and booleans typed, everything else text.";
    Network: "pg_execute" "pg_execute(conn, sql)" "A script of statements, unparameterised: the list of their command tags. Raises naming the first failure.";
    Network: "pg_close" "pg_close(conn)" "Close the connection; every later call on it raises. nil.";
    Network: "resp_connect" "resp_connect(host, port, password, tls[, timeout_ms])" "A RESP (Valkey, Redis) connection, authenticated with password when it is not nil and confirmed by a PING. tls true speaks TLS (rustls, the server's certificate verified against the Mozilla roots); tls false is allowed only for 127.0.0.1. Raises when it cannot connect.";
    Network: "resp_command" "resp_command(conn, args)" "Send one command, a list of text or numbers, and return its reply: text, an integer, nil or a list. A server error raises.";
    Network: "resp_pipeline" "resp_pipeline(conn, commands)" "Send every command in one write and return their replies in order. Raises naming the first server error.";
    Network: "resp_next" "resp_next(conn, timeout_ms)" "The next reply the server pushes (a subscribed connection's messages), waiting at most timeout_ms (0 only checks what has arrived); nil when none came.";
    Network: "resp_close" "resp_close(conn)" "Close the connection; every later call on it raises. nil.";
    Network: "http_listen" "http_listen(addr[, opts])" "A listening HTTP/1.1 server socket on host:port (port 0 picks a free one). Raises when the address cannot be bound. opts: max_request (bytes, 1 MiB by default; past it the request is answered 413), slowest (bytes a second, 8192 by default; a caller whose body stays slower than that for 5 s is left, and so is one who takes an answer slower) and spool (a directory: each body is also written there, whole and byte for byte, named by the request's body_file, and removed once the request is answered).";
    Network: "http_listener_port" "http_listener_port(listener)" "The TCP port the listener is bound to.";
    Network: "http_next_request" "http_next_request(listener, timeout_ms)" "{method:, path:, query:, headers:, body:, exchange:} for the next request, waiting at most timeout_ms (0 only checks); nil when none came. Callers are read side by side; while somebody waits, who has held a place longest gives way, and an answer that is not taken at once leaves beside the next request. While 64 answers or 64 MiB are on their way, none is given until one is done; a caller who then takes less than 256 KiB a second, or nothing for 2 s, is left. A malformed request, or one with a control character in its head, is answered 400 and skipped. Answer it with http_respond.";
    Network: "flash_open" "flash_open(addr_or_wire)" "The Flash channel of a dual-pulse wire: a UDP socket bound to host:port (port 0 picks a free one), or the Flash channel opened on a wire tide_open made, so both share one socket. Needs the comm_flash capability; the host holds each wire to the Flash rate and kodou paces under it.";
    Network: "flash_put" "flash_put(wire, peer, payload)" "Send one Flash frame (framing byte 0x02, then the payload) to host:port at once, ahead of any Tide frame still queued: the datagram's bytes. A datagram past 1280 bytes raises and sends nothing. The host holds each wire to flash_bytes_per_second (16384) a second and one second's worth at once, on the frame's clock (a whole-program clock provider, else the host's): a send past it raises :rate_limited, catchable because it breaches no capability, with data {bytes:, rate:, burst:, wait_ms:} (wait_ms nil when no wait fits), and sends nothing. kodou::emit paces under it.";
    Network: "flash_next" "flash_next(wire, timeout_ms)" "{from:, payload:, bytes:} for the next Flash frame, waiting at most timeout_ms (0 only checks); nil when none came. A datagram that is no frame or no UTF-8 is dropped and counted as malformed.";
    Network: "flash_stats" "flash_stats(wire)" "{address:, port:, sent:, received:, dropped:, malformed:, refused:, rate:} of the wire's Flash channel; dropped counts frames past its 256-frame inbox, refused the sends its rate refused, rate its bytes a second.";
    Network: "flash_close" "flash_close(wire)" "Close the wire's Flash channel; the socket closes with its last channel. nil.";
    Network: "tide_open" "tide_open(addr_or_wire[, opts])" "The Tide channel of a dual-pulse wire, bound to host:port or joined to a wire flash_open made; opts {ring_frames:, ring_bytes:} hold its send ring and its inbox each to that many frames (64) and bytes (65536, at least 1280). Needs the comm_scavenger capability.";
    Network: "tide_put" "tide_put(wire, peer, payload)" "Queue one Tide frame for host:port in the send ring: how many of the oldest queued frames it evicted to fit. A frame past 1280 bytes with its 9-byte header raises.";
    Network: "tide_release" "tide_release(wire, max_bytes, stamp_ms)" "Send queued Tide frames from the oldest while their datagrams total at most max_bytes, each stamped stamp_ms (framing byte 0x01, the stamp as 8 bytes, then the payload): the bytes sent. kodou passes the window its LEDBAT controller allows.";
    Network: "tide_send" "tide_send(wire, peer, payload, stamp_ms)" "Send one Tide frame at once, past the ring: the datagram's bytes. For an acknowledgement, which no window holds.";
    Network: "tide_next" "tide_next(wire, timeout_ms)" "{from:, payload:, bytes:, sent_ms:} for the oldest Tide frame in the inbox, waiting at most timeout_ms (0 only checks); nil when none came. The inbox evicts its oldest frame past its bounds.";
    Network: "tide_stats" "tide_stats(wire)" "{address:, port:, sent:, received:, dropped:, malformed:, queued:, queued_bytes:, evicted:, evicted_in:, ring_frames:, ring_bytes:} of the wire's Tide channel.";
    Network: "tide_close" "tide_close(wire)" "Close the wire's Tide channel and drop what its ring holds; the socket closes with its last channel. nil.";
    Network: "http_respond" "http_respond(request, status, headers, body)" "Answer a request from http_next_request once and close its connection; headers as for http_request, body nil, a string, or {file: path}, whose bytes are streamed as they are. A caller who takes the answer slower than 5 s and 1 s for each 64 kB is left, which raises. A second answer raises. nil.";
    // ── crypto ────────────────────────────────────────────────────────────
    Crypto: "blake3_hex" "blake3_hex(data)" "The BLAKE3-256 hash of a string or byte list, in lowercase hex. shomei's hash_message wraps it.";
    Crypto: "digest_hex" "digest_hex(algorithm, data)" "The digest of a string or byte list in lowercase hex. The algorithm is \"sha1\", \"sha256\", \"sha512\" or \"blake3\" (a string or a keyword); any other name raises. shomei's hash wraps it.";
    Crypto: "hmac_hex" "hmac_hex(algorithm, key, data)" "The HMAC of data under key in lowercase hex, for \"sha1\", \"sha256\" or \"sha512\"; key and data are a string or byte list, and an empty key is allowed. blake3 and unknown names raise. shomei's hash with key: wraps it.";
    Crypto: "bytes_equal?" "bytes_equal?(a, b)" "Whether two strings or byte lists hold the same bytes. It reads every position of the longer side whether or not an earlier byte differs. A difference in length is false. shomei's same? wraps it.";
    Crypto: "random_bytes" "random_bytes(n)" "A list of n random byte integers (0..=255) from the operating system, n from 0 to 1048576. Raises when n is not an integer in range or the source cannot be read. Needs the entropy capability.";
    Crypto: "ed25519_keypair" "ed25519_keypair(seed_hex)" "[secret, public] in hex for a 32-byte seed. The caller supplies the seed; random_bytes draws one.";
    Crypto: "ed25519_sign" "ed25519_sign(secret_hex, message)" "The Ed25519 signature of a message, in hex.";
    Crypto: "ed25519_verify" "ed25519_verify(public_hex, message, signature_hex)" "Whether the signature is valid.";
    Crypto: "p256_keypair" "p256_keypair(seed_hex)" "The ECDSA P-256 keypair for a 32-byte seed: [secret_hex, public_hex], the public key an uncompressed point. A seed that is zero or not below the curve's order is refused.";
    Crypto: "p256_sign" "p256_sign(secret_hex, message)" "The ECDSA P-256 signature over the SHA-256 of a message, DER-encoded, in hex; the same message is signed the same way twice (RFC 6979).";
    Crypto: "p256_verify" "p256_verify(public_hex, message, signature_hex)" "Whether a DER-encoded ECDSA P-256 signature over the SHA-256 of a message is valid, the kind a passkey makes.";
    Crypto: "x25519_keypair" "x25519_keypair(seed_hex)" "[secret, public] in hex for a 32-byte X25519 secret (RFC 7748). The caller supplies the seed; random_bytes draws one.";
    Crypto: "x25519_shared" "x25519_shared(secret_hex, peer_public_hex)" "The 32-byte X25519 shared secret in hex. A peer key of low order gives an all-zero secret, which raises :refused.";
    Crypto: "chacha20poly1305_seal" "chacha20poly1305_seal(key_hex, nonce_hex, aad, plaintext)" "The ChaCha20-Poly1305 (RFC 8439) ciphertext and its 16-byte tag in hex, for a 32-byte key and a 12-byte nonce; aad and plaintext are a string or byte list. Never seal twice under one key and nonce.";
    Crypto: "chacha20poly1305_open" "chacha20poly1305_open(key_hex, nonce_hex, aad, sealed_hex)" "The plaintext of a sealed message as a byte list. A tag, ciphertext, aad or nonce that does not verify raises :tampered and gives no plaintext.";
    Crypto: "bao_outboard" "bao_outboard(data)" "{root:, outboard:} in hex for a string or byte list: root is its BLAKE3 hash, the same as blake3_hex(data), and outboard is the Bao chunk tree that proves any range of it.";
    Crypto: "bao_slice" "bao_slice(data, outboard_hex, start, length)" "The Bao slice in hex that proves bytes start to start + length of data against its root, from the data and its outboard.";
    Crypto: "bao_verify_slice" "bao_verify_slice(root_hex, slice_hex, start, length)" "The bytes of the range a slice proves, as a byte list, verified against the root. A slice that does not verify raises :tampered and gives no bytes.";
    Crypto: "threshold_deal" "threshold_deal(k, n)" "A k-of-n threshold group (RFC 9591 FROST over Ed25519, 2 <= k <= n) from one trusted dealer: {group:, key:, min:, max:, shares:}. group is the public key package in hex, key the 32-byte Ed25519 verifying key in hex, each share {participant:, key:, min:, secret:} whose secret prints as foreign. The dealer holds the whole key while it runs; threshold_dkg_start makes a group no process holds whole. Needs the mpc_threshold capability.";
    Crypto: "threshold_dkg_start" "threshold_dkg_start(participant, k, n)" "Round one of distributed key generation for one participant: {secret:, broadcast: {from:, package:}}. Send the broadcast to every participant and keep the secret, which only threshold_dkg_exchange reads, once.";
    Crypto: "threshold_dkg_exchange" "threshold_dkg_exchange(secret, broadcasts)" "Round two, with the secret threshold_dkg_start answered: checks every other participant's broadcast and its proof of knowledge and answers {secret:, sends: [{from:, to:, package:}]}; send each package only to the participant named in to. Its own broadcast in the list is ignored; a duplicate or unknown sender, a missing one or a failed proof raises :refused.";
    Crypto: "threshold_dkg_finish" "threshold_dkg_finish(secret, broadcasts, sends)" "Round three, with the secret threshold_dkg_exchange answered: checks the packages sent to this participant against their broadcasts and answers {share:, group:, key:}. Packages for other participants are ignored. No participant ever holds the group's secret.";
    Crypto: "threshold_commit" "threshold_commit(share, message)" "Signing round one for one share: {nonces:, commitment: {participant:, hex:}}. Send the commitment to the coordinator and keep the nonces, which sign once.";
    Crypto: "threshold_sign" "threshold_sign(share, nonces, message, commitments)" "Signing round two: this share's signature share {participant:, hex:} over the message for these commitments, at least k of them and its own among them. The nonces are spent; a second use, nonces made for another message or share, or too few commitments raises :refused.";
    Crypto: "threshold_aggregate" "threshold_aggregate(group, message, commitments, signature_shares)" "The 64-byte Ed25519 signature in hex from at least k signature shares, checked under the group's key, so ed25519_verify(key, message, sig) is true. Fewer than k raises :refused with {have:, need:}; a share that does not verify raises :tampered with {culprits:}.";
    Crypto: "threshold_share_export" "threshold_share_export(share)" "The whole secret share in hex, for its holder's own storage; the one word that prints it. threshold_share_import reads it back.";
    Crypto: "threshold_share_import" "threshold_share_import(hex)" "A share from threshold_share_export's hex, {participant:, key:, min:, secret:}. Raises :decode_error when the hex is no share.";
    // ── output ────────────────────────────────────────────────────────────
    Output: "write_stdout" "write_stdout(text)" "Write text to stdout exactly, no newline added. The way a command prints.";
    Output: "write_stderr" "write_stderr(text)" "Write text to stderr exactly.";
    Output: "println" "println(xs...)" "Print values with a newline, strings with their quotes. For output a person reads, use write_stdout.";
    Output: "print" "print(x)" "Print a value and a newline, a string with its quotes.";
    Output: "display" "display(x)" "Print a value's Lisp rendering, no newline.";
    Output: "newline" "newline" "Print a newline.";
    // ── delayed values ────────────────────────────────────────────────────
    Lazy: "force" "force(p)" "The value of a promise, computed once; a non-promise is returned as is.";
    Lazy: "cycle" "cycle(xs)" "A tatara-lisp lazy sequence repeating xs. blue's list words do not force it: take(2, cycle(xs)) is not a plain list.";
    Lazy: "realize" "realize(lazy)" "A finite tatara-lisp lazy sequence forced into a list. On anything built from cycle it does not terminate.";
    Cell: "cell" "cell(v)" "A cell holding v: the one value that changes in place. Read it with cell_get, replace its content with cell_put. A cell is local to the process that made it.";
    Cell: "cell_get" "cell_get(c)" "The value a cell holds.";
    Cell: "cell_put" "cell_put(c, v)" "Replace a cell's content with v; the answer is v.";
    Cell: "cell_number" "cell_number(c)" "A number that belongs to this cell alone while the program runs, whatever it holds: a key to find the cell by in a map. Only whether two numbers are equal has a meaning; the numbers of another run may differ.";
    Cell: "cell?" "cell?(x)" "Whether x is a cell.";
    // ── concurrency ───────────────────────────────────────────────────────
    Concurrency: "chan" "chan([capacity])" "A tatara-lisp channel. Its put and take words (>! and <!) have no blue spelling.";
    Concurrency: "close!" "close!(ch)" "Close a channel.";
    Concurrency: "drain!" "drain!(ch)" "Every value waiting in a channel, as a list.";
    Concurrency: "go" "go(f)" "A pending fiber for a zero-argument function. Running it (go-run) has no blue spelling.";
    Concurrency: "coroutine" "coroutine(f)" "A function that can stop in the middle and go on later. Nothing of f runs until the first coroutine_resume; f takes the first value sent, or nothing. A coroutine that is dropped before its end runs no more of its code, its ensure parts included.";
    Concurrency: "coroutine_resume" "coroutine_resume(c, v)" "Run c until it hands a value over or ends, and answer that value. v is the answer of the coroutine_yield c stopped at. An error c does not rescue leaves here and ends c. Resuming one that has ended, or that runs already, raises.";
    Concurrency: "coroutine_yield" "coroutine_yield(v)" "Stop this coroutine, hand v to whoever resumed it, and answer what the next coroutine_resume sends. It works at any depth of calls, but not inside a function a built-in calls, such as the one given to map: that raises, as it does outside of a coroutine.";
    Concurrency: "coroutine_done?" "coroutine_done?(c)" "Whether a coroutine has ended, by its last value or by an error.";
    Predicate: "coroutine?" "coroutine?(x)" "Whether x is a coroutine.";
    // ── blue processes ────────────────────────────────────────────────────
    Actor: "spawn" "spawn(f[, args][, opts])" "Start a process running f(args...) and return its pid. f's code and copies of the data it reaches go with it; a host handle does not, so open it inside. Processes run while the program waits (receive); the program ends when it does. opts {scheduling: :normal | :idle}: :normal (the default) changes nothing; :idle runs each of its slices on a thread the OS gives its lowest priority (nice 19 on Linux, the background band on darwin), apart from the node: the node runs its other processes while that thread waits for a core, and the process still acts only while the program waits. A host with no such class raises :unsupported. :realtime, the class the OS never preempts, raises :permission_denied: the OS gives it only to a privileged process.";
    Actor: "spawn_link" "spawn_link(f[, args][, opts])" "spawn, linked to the caller: an abnormal exit of either ends the other, unless it traps exits. opts as for spawn.";
    Actor: "spawn_server" "spawn_server(handler, state[, opts])" "A process that answers each message m with state = handler(m, state). Its state is what defmigrate transforms and evict carries. opts as for spawn, and dispatch_steps: n, the most steps one message's handler may take, met with the project's bounds({dispatch_steps:}) so each only narrows. Past it the process exits [:runaway, \"execution budget exhausted: steps per dispatch (limit n)\"], as a step bound ends one; nothing the handler did to the state lands, and a supervisor restarts it from the state before that message. A positive integer, or :bad_option.";
    Actor: "send" "send(pid, msg)" "Copy msg into pid's mailbox and return msg. A function or handle is refused; a send to a process that has exited is dropped.";
    Actor: "receive" "receive([pattern][, timeout_ms][, on_timeout])" "The oldest message matching pattern (:_ matches anything, a list or map matches by shape), waiting for one. After timeout_ms, on_timeout (default nil). Waiting forever with no possible sender raises a deadlock.";
    Actor: "self" "self" "This process's pid. The program itself is 0.";
    Actor: "node_time" "node_time" "Milliseconds on this node's clock. Under blue test the clock is virtual: it starts at 0 and moves only when every process waits, jumping to the next deadline. Under blue run it is the wall clock since the node started.";
    Actor: "sleep_for" "sleep_for(ms)" "Wait ms on the node clock without holding the node: a process parks, the program runs the other processes meanwhile. Raises :timeout at the deadline this process holds, when that comes first.";
    Actor: "sleep_until" "sleep_until(t)" "sleep_for, to the node time t (milliseconds).";
    Actor: "after" "after(ms, msg[, pid])" "Deliver a copy of msg to pid (this process when omitted) ms from now on the node clock; returns the timer's number. Timers fire in the order of their times, and timers with one time in the order they were set.";
    Actor: "deadline" "deadline(t, f)" "f(), which must finish by the node time t: every wait inside it, and in every process it spawns, raises :timeout at t, and f returning after t raises :timeout too. A nested deadline only narrows. Only the program narrows its deadline today; a process holds the one it was spawned under.";
    Actor: "timeout" "timeout(ms, f)" "deadline(node_time + ms, f).";
    Actor: "context" "context" "What this process inherits and passes to every process it spawns: {clock: :virtual or :real, deadline: the node time or nil}.";
    Actor: "remaining" "remaining" "Milliseconds left before this process's deadline, or nil when it holds none.";
    Actor: "alive?" "alive?(pid)" "true while pid is running or waiting.";
    Actor: "link" "link(pid)" "Link to pid: an abnormal exit of either ends the other. false when pid is not alive.";
    Actor: "unlink" "unlink(pid)" "Remove a link; true.";
    Actor: "monitor" "monitor(pid)" "Watch pid and return a ref; its exit arrives as [:down, ref, pid, reason] ([:down, ref, pid, :noproc] if it is gone).";
    Actor: "demonitor" "demonitor(ref)" "Stop a monitor; true.";
    Actor: "exit" "exit(pid, reason)" "Send pid an exit signal: it ends with reason unless it traps exits (:normal ends nothing, :kill cannot be trapped). exit(self, r) raises.";
    Actor: "trap_exit" "trap_exit(flag)" "While true, exit signals arrive as [:exit, pid, reason] messages instead of ending this process. Returns the previous flag.";
    Actor: "supervisor" "supervisor(strategy, children[, max_restarts[, policy]])" "Start children (functions, [f, args] pairs, or [:server, handler, state[, opts]] with spawn_server's opts) under :one_for_one, :one_for_all or :rest_for_one and return the supervisor's pid. A crashed child restarts with an empty mailbox; past max_restarts (default 3) the supervisor gives up. policy is {window_ms:, backoff_ms:}: restarts are counted within window_ms, and each restart waits the next backoff_ms entry. Each crash writes a trace for blue replay.";
    Actor: "supervisor_adopt" "supervisor_adopt(sup, f[, args])" "Start f(args...) as a new child of a running supervisor and return its pid; the supervisor restarts it under its own strategy and restart window. Raises when sup is not a supervisor, f is not a function or args is not a list.";
    Actor: "children" "children(sup)" "The pids a supervisor holds, in the order it started them. Under :one_for_one a child that finishes without crashing leaves the list and its memory is freed; under the other strategies it stays, since a sibling's crash starts it again.";
    Actor: "defmigrate" "defmigrate(target, new_fn[, transform])" "Swap the code of process target, or of every process running that function, at its next boundary without dropping its mailbox; a server's state becomes transform(state). A migration that raises leaves the old code running. Returns [[pid, :ok or [:error, why]], …].";
    Actor: "evict" "evict(pid, wire, peer)" "Move process pid off this node at its next message boundary: a server between two messages, with its code, state and its own dispatch_steps, and from a held node its mailbox journal, its count of host calls and the root of the state its incarnation began with, so its crash trace and receipt on the peer cover the whole incarnation; a plain process (spawn) parked at receive, with its code and its VM frames, so its locals, the closures it holds and the cells they share go on where they were, what is left of a receive timeout, and its tape, so a crash on the peer replays from its start; from a held node also its mailbox journal and its count of host calls, so its crash trace and receipt there count both nodes (a tape, or a server's journal, the send ring cannot hold stays behind with the rest of its account, and the process moves without it). Its scheduling class and waiting messages go too; a plain process still running stops at its next receive and takes nothing more here. They become a blue-image, queued as Tide frames for peer (host:port) on wire, and the process leaves the node: its monitors get [:down, ref, pid, :evicted], and each linked process, which must trap exits, gets [:exit, pid, :evicted] and is linked no more. A supervised process's supervisor drops it, and the image carries its restart: on the peer it runs under a one_for_one supervisor of its own that restarts it as its old one would (a server from the state its old one began it with, a plain process from its code), its restarts so far counted against the same max_restarts. tide_release sends the frames at the pace the program allows; accept on the peer's wire resumes it. Returns {image: \"b3:…\", frames:, bytes:}. Only the program evicts, since it waits for the boundary. Refused by name, and the process keeps running here: the program itself (the door runs it on the tree-walker, not on a VM this node holds), a supervisor, a plain process whose frames hold a value with no data form (a host handle, a promise, a tree-walker closure) or run code a migration replaced, a linked process whose partner does not trap exits, and an image the send ring has no room for. Needs the comm_scavenger capability.";
    Actor: "accept" "accept(wire, timeout_ms)" "Resume a process another node evicted to this wire: waits at most timeout_ms (0 only checks) for every frame of one blue-image, checks it hashes to its name, starts it here with the same code, state or frames, scheduling class and waiting messages, a server's dispatch_steps met with this node's bound, and returns its new pid; nil when no whole image came. A plain process goes on inside the receive it moved at, its functions rebuilt from its code, and its tape starts with the entries it made before the move, so a crash trace of it here replays from its start (blue replay refuses one whose carried entries are not the ones that came); on a held node its mailbox journal and host-call count start from the ones it brought, so its crash trace and receipt here count both nodes, and a server's receipt begins at the input root it brought (blue replay and blue receipt verify refuse a cut or edited carried part by name); an image with no tape, from an older blue or a tape past its bound, starts a tape marked truncated. A supervised process arrives under a one_for_one supervisor of its own, which restarts it as its old one would. A frame of the image that is malformed, or an image whose bytes hash to another name, raises :decode_error. Frames this node cannot resume (a native function it does not register, code its blue compiles to another chunk) are refused by name and nothing is admitted; the process has already left the node it came from. Other Tide frames stay in the inbox for tide_next. An accepted process runs under this node's frame, never more. Needs the comm_scavenger capability.";
};

/// The row for a name, if blue describes it.
#[must_use]
pub fn doc_of(name: &str) -> Option<&'static NameDoc> {
    NAMES.iter().find(|d| d.name == name)
}

/// Whether the builtin `name` calls its argument at position `i`: a
/// parameter its signature names as a function (`f`, `g`, `pred`, …), or a
/// position past the named ones in a signature that takes a function. A name
/// with no row, or a signature that does not parse, answers yes.
///
/// ```
/// use blue_lang_runtime::docs::calls_argument;
/// assert!(calls_argument("map", 0));
/// assert!(!calls_argument("map", 1));
/// assert!(!calls_argument("length", 0));
/// ```
#[must_use]
pub fn calls_argument(name: &str, i: usize) -> bool {
    use blue_lang_check::contracts::{kinds_of_parameter, parameters, Kind};
    let Some(ps) = doc_of(name).and_then(|d| parameters(d.signature)) else {
        return true;
    };
    let function = |p: &str| kinds_of_parameter(p) == Some(&[Kind::Fn][..]);
    match ps.get(i) {
        Some(p) if !p.is_empty() => function(p),
        _ => ps.iter().any(|p| function(p)),
    }
}

/// Whether the builtin `name` calls any of its arguments
/// ([`calls_argument`] at some position).
#[must_use]
pub fn calls_arguments(name: &str) -> bool {
    use blue_lang_check::contracts::parameters;
    doc_of(name)
        .and_then(|d| parameters(d.signature))
        .map_or(true, |ps| (0..=ps.len()).any(|i| calls_argument(name, i)))
}

#[must_use]
pub fn signatures() -> &'static blue_lang_check::contracts::Signatures {
    static SIGNATURES: std::sync::OnceLock<blue_lang_check::contracts::Signatures> =
        std::sync::OnceLock::new();
    SIGNATURES.get_or_init(|| {
        let rows: Vec<blue_lang_check::contracts::BuiltinRow> = NAMES
            .iter()
            .map(|d| blue_lang_check::contracts::BuiltinRow {
                name: d.name,
                signature: d.signature,
                kinded: d.topic.kinded(),
                guard: d.topic == Topic::Predicate && !matches!(d.name, "nil?" | "some?"),
            })
            .collect();
        blue_lang_check::contracts::Signatures::new(&rows)
    })
}

impl Topic {
    #[must_use]
    pub const fn kinded(self) -> bool {
        matches!(
            self,
            Topic::Number | Topic::Text | Topic::List | Topic::Map | Topic::Function
        )
    }
}
