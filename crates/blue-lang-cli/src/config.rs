//! blue's typed configuration surface — [`BlueConfig`], eight fields.
//!
//! ```text
//! blue config bare        # zero-opinion floor
//! blue config default     # the prescribed defaults, which are the constants
//! blue config env         # resolved from BLUE_TIER
//! blue config default --diff bare
//! ```
//!
//! # The rule that decides what may live here
//!
//! **A knob is admissible only if it is a BOUND, never a preference.** Raising
//! or lowering either field below changes no program's meaning: the same source
//! either resolves/parses, or is refused for exceeding a limit. Nothing in
//! between. That is what makes exposing them safe — a bound cannot freeze a
//! design guess as a public interface, because there is no design to guess at.
//! A *preference* (how something should look, which semantics to pick) would
//! do exactly that, so preferences do not go in this file.
//!
//! Each field also had to already have a **shipped, overridable default in
//! code**. All eight do, and the `prescribed_default()` below returns those
//! constants *by name* rather than copying their values — so the config cannot
//! drift from what the code actually does.
//!
//! # Why these bounds, and not the three the waiver used to name
//!
//! blue's `pending-shikumi: M1` waiver claimed three knobs were "blocked on an
//! unsettled design". Measured 2026-08-01, two of those three are not blocked —
//! they are **settled against being configurable at all**, which is a different
//! and much stronger statement:
//!
//! * **Formatter width** — settled AGAINST. `blue_lang_fmt`'s module docs say
//!   it outright: "There is no configuration type in this crate, and that is
//!   the feature… there is nowhere to put a knob." blue makes FORM an axis
//!   with exactly one way to write a thing, and the content-addressed
//!   identity of a definition rests on that single rendering. A width
//!   option would forfeit both. Typing it would be a regression, not progress.
//!
//! * **Posture ceiling** — settled elsewhere. §V.24 moved ceilings to the
//!   ROOT, as a Bluefile input: `blue_lang_waku::Waku` deliberately carries no
//!   ceiling ("a frame is a *position*, and narrowing is something the root
//!   does to it"), and `blue_lang_bidama::resolve(bidama, ceiling)` takes it as
//!   an argument. A daemon-level ceiling knob would re-introduce the
//!   package-declares-a-ceiling shape §V.24 names as Cargo's documented
//!   anti-pattern.
//!
//! * **Flash rate** — `flash_bytes_per_second`, the bytes a second (and, as
//!   one second's burst, the bytes at once) the host lets one wire's Flash
//!   channel send, default `blue_lang_runtime::wire::DEFAULT_FLASH_RATE`
//!   (16 KiB/s, the rate ibuki's bucket models). A send past it is refused
//!   with a catchable `:rate_limited`, so raising or lowering it changes only
//!   whether a burst is refused, never what a frame means.
//!
//! * **Execution budget** — was unsettled for a concrete reason: no default
//!   constant existed to expose. tatara-lisp-eval 0.3.63 gave both executors
//!   one budget and made exceeding it a catchable error instead of a stack
//!   overflow, so it is now two bounds here — `max_call_depth` (default
//!   `DEFAULT_MAX_DEPTH`) and `max_steps` (default unbounded). Both pass the
//!   admission rule: raising either changes no terminating program's value,
//!   only whether a runaway is refused — and neither DEFAULT may change what a
//!   program does today, which is why depth (past which blue used to abort)
//!   is bounded by default and steps (past which programs ran fine) are not.
//!
//! * **Memory** — two bounds on live bytes, `max_alloc_bytes` for code the
//!   caller wrote (`blue run`, `blue test`; unbounded by default, since runs
//!   that hold a lot worked before) and `guest_max_alloc_bytes` for doors that
//!   run code they did not write (sessions, live evaluation, project rules, a
//!   Bluefile; 1 GiB by default). Both pass the admission rule: a program under either returns
//!   what it always did, and one past it is refused with `memory-exhausted`.
//!
//! * **Schedulers** — `schedulers`, the threads `blue run` runs a program's
//!   `:normal` processes on when its project declares none (A6 of
//!   docs/ASYNC.md); a project's `schedulers(n)` wins. 1 by default, the
//!   node's own thread. It passes the admission rule as a resource, not a
//!   preference: a program's answers are the same on any count (A-parity),
//!   except where it declares a race.
//!
//! # Tier honesty
//!
//! The eight-field surface is **only-mitigated** against a ninth knob creeping
//! in — `the_surface_is_exactly_eight_knobs` is an exhaustive destructure, so
//! adding a field is an `E0027` compile error in the test binary rather than
//! something structurally unrepresentable. It forces acknowledgement, not
//! justification.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigTier {
    Bare,
    Discovered,
    Default,
    Custom(PathBuf),
}

impl ConfigTier {
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        let normalized = raw.trim().to_ascii_lowercase();
        match normalized.as_str() {
            "" | "default" => Self::Default,
            "bare" => Self::Bare,
            "discovered" => Self::Discovered,
            _ => Self::Custom(PathBuf::from(normalized)),
        }
    }

    #[must_use]
    pub fn from_env(var: &str) -> Self {
        std::env::var(var).map_or(Self::Default, |raw| Self::parse(&raw))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum TierArg {
    Bare,
    Discovered,
    Default,
    Custom,
    Env,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum OutputFormat {
    Yaml,
    Json,
    Blue,
}

#[derive(Debug, Clone, clap::Args)]
pub struct ConfigShowCommand {
    #[arg(value_enum, default_value_t = TierArg::Env)]
    pub tier: TierArg,
    #[arg(long)]
    pub path: Option<PathBuf>,
    #[arg(value_enum, long, default_value_t = OutputFormat::Yaml)]
    pub format: OutputFormat,
    #[arg(long, value_enum)]
    pub diff: Option<TierArg>,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigShowError {
    #[error("`tier custom` requires --path <FILE>")]
    CustomTierWithoutPath,
    #[error("JSON serialization failed: {0}")]
    Json(#[from] serde_json::Error),
}

impl ConfigShowCommand {
    fn tier_of(
        arg: TierArg,
        env_var: &str,
        path: Option<&PathBuf>,
    ) -> Result<ConfigTier, ConfigShowError> {
        Ok(match arg {
            TierArg::Bare => ConfigTier::Bare,
            TierArg::Discovered => ConfigTier::Discovered,
            TierArg::Default => ConfigTier::Default,
            TierArg::Custom => ConfigTier::Custom(
                path.cloned()
                    .ok_or(ConfigShowError::CustomTierWithoutPath)?,
            ),
            TierArg::Env => ConfigTier::from_env(env_var),
        })
    }

    pub fn render(&self, env_var: &str) -> Result<String, ConfigShowError> {
        let cfg = BlueConfig::resolve_tier(Self::tier_of(self.tier, env_var, self.path.as_ref())?);
        if let Some(arg) = self.diff {
            let baseline =
                BlueConfig::resolve_tier(Self::tier_of(arg, env_var, self.path.as_ref())?);
            return Ok(unified_diff(&baseline.to_yaml(), &cfg.to_yaml()));
        }
        Ok(match self.format {
            OutputFormat::Yaml => cfg.to_yaml(),
            OutputFormat::Json => serde_json::to_string_pretty(&cfg)?,
            OutputFormat::Blue => cfg.to_blue(),
        })
    }

    pub fn run(&self, env_var: &str) -> Result<(), ConfigShowError> {
        print!("{}", self.render(env_var)?);
        Ok(())
    }
}

fn unified_diff(baseline: &str, candidate: &str) -> String {
    let a: Vec<&str> = baseline.lines().collect();
    let b: Vec<&str> = candidate.lines().collect();
    let mut out = String::new();
    for i in 0..a.len().max(b.len()) {
        match (a.get(i), b.get(i)) {
            (Some(x), Some(y)) if x == y => out.push_str(&format!(" {x}\n")),
            (x, y) => {
                if let Some(x) = x {
                    out.push_str(&format!("-{x}\n"));
                }
                if let Some(y) = y {
                    out.push_str(&format!("+{y}\n"));
                }
            }
        }
    }
    out
}

type Scalar = Option<u64>;

fn yaml_scalar(raw: &str) -> Result<Scalar, String> {
    let v = raw
        .split(" #")
        .next()
        .unwrap_or("")
        .trim()
        .trim_matches(|c| c == '"' || c == '\'');
    match v {
        "null" | "~" | "" => Ok(None),
        n => n
            .replace('_', "")
            .parse::<u64>()
            .map(Some)
            .map_err(|_| format!("`{n}` is not a whole number or null")),
    }
}

fn read_yaml(src: &str) -> Result<Vec<(String, Scalar)>, String> {
    let mut out = Vec::new();
    for line in src.lines() {
        let t = line.trim_end();
        if t.trim().is_empty() || t.trim_start().starts_with('#') || t.trim() == "---" {
            continue;
        }
        if t.starts_with(' ') || t.starts_with('\t') {
            return Err(format!("nested YAML is not a bound: `{t}`"));
        }
        let (k, v) = t
            .split_once(':')
            .ok_or_else(|| format!("`{t}` is not `key: value`"))?;
        out.push((k.trim().to_string(), yaml_scalar(v)?));
    }
    Ok(out)
}

fn read_blue(src: &str) -> Result<Vec<(String, Scalar)>, String> {
    use blue_lang_syntax::{Atom, Sexp};
    let forms = blue_lang_syntax::parse_program(src).map_err(|e| e.to_string())?;
    let Some(Sexp::List(items)) = forms.first() else {
        return Err("a blue config is one map literal".into());
    };
    let rest = match items.first() {
        Some(Sexp::Atom(Atom::Symbol(s))) if s == blue_lang_syntax::LOWERED_MAP => &items[1..],
        _ => return Err("a blue config is one map literal".into()),
    };
    rest.chunks(2)
        .map(|pair| match pair {
            [Sexp::Atom(Atom::Keyword(k)), Sexp::Atom(Atom::Int(n))] => u64::try_from(*n)
                .map(|n| (k.clone(), Some(n)))
                .map_err(|_| format!("`{k}` must not be negative")),
            [Sexp::Atom(Atom::Keyword(k)), Sexp::Nil] => Ok((k.clone(), None)),
            other => Err(format!(
                "a bound is `key: integer` or `key: nil`, got {other:?}"
            )),
        })
        .collect()
}

fn as_usize(key: &str, v: Scalar) -> Result<usize, String> {
    v.and_then(|n| usize::try_from(n).ok())
        .ok_or_else(|| format!("`{key}` must be a whole number"))
}

/// The environment variable naming which tier to materialize.
pub const TIER_ENV: &str = "BLUE_TIER";

/// The environment variable naming a YAML config file.
///
/// This is the name substrate's module trio derives from `blue`
/// (`mkModuleTrio` uppercases and appends `_CONFIG`), so the nix side and this
/// constant have to agree — `blue_config_env_matches_the_module_trio` pins it.
pub const CONFIG_ENV: &str = "BLUE_CONFIG";

/// Every bound the `blue` binary reads from configuration.
///
/// `#[serde(default)]`: a YAML that omits a key takes that key's prescribed
/// default. Without it, a file deployed before a key existed failed to
/// deserialize as a WHOLE, and blue silently ran on every default — the
/// operator's own bounds included — which is how adding `max_call_depth` first
/// broke `solver_max_steps_is_read_from_the_deployed_yaml` (red run,
/// 2026-09-29).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct BlueConfig {
    /// Search steps the version solver may take before reporting.
    ///
    /// Read by `blue deps`, which passes it to `Solver::with_max_steps`. The
    /// solver does not learn incompatibilities, so a pathological graph can
    /// search a long time; the bound makes that *report* rather than hang.
    /// Raising it never changes which resolution is correct — only how long
    /// blue is willing to look for it.
    pub solver_max_steps: usize,

    /// Expression/statement nesting the parser accepts before refusing.
    ///
    /// Read by every `blue` subcommand that parses, via
    /// `blue_lang_runtime::parse_with_depth`. Without a bound, deep input does
    /// not fail — it **aborts the process** with a stack overflow that
    /// `catch_unwind` cannot catch. Raising it never changes what a program
    /// means; it only moves the line between "typed `Err`" and "SIGABRT",
    /// which is why the default sits far below the measured overflow point.
    pub max_expr_depth: usize,

    /// Nested (non-tail) calls a program may have alive at once.
    ///
    /// Read by every subcommand that evaluates, via
    /// `blue_lang_runtime::set_execution_bounds`. Past it the call is refused
    /// with a catchable `:depth_exceeded` error naming the function; before
    /// tatara-lisp-eval 0.3.63 the same recursion **aborted the process** at
    /// 4-6k frames, where no `try` could see it. The evaluator now grows its
    /// stack on demand, so the bound is this number and not the thread's
    /// stack size. Tail calls do not count against it.
    pub max_call_depth: usize,

    /// Evaluation steps a run may take; `null` (`nil` in `blue.b`) lifts it.
    ///
    /// Set, a loop with no exit ends in a `:fuel_exhausted` error naming the
    /// function instead of running until killed; a `try` observes that error
    /// but cannot spend past it. Unbounded by default, because long runs are
    /// behaviour blue has always had: a host running untrusted code sets it.
    pub max_steps: Option<usize>,

    /// Live bytes one evaluation of code its caller wrote may hold (`blue
    /// run`, an appliance, each test `blue test` runs, each process they
    /// spawn); `null` lifts it.
    ///
    /// Past it the run ends in a fatal `memory-exhausted` error, which no
    /// `rescue` catches, and a process exits a runaway its supervisor sees.
    /// Unbounded by default: a run that holds a lot worked before this bound
    /// existed.
    pub max_alloc_bytes: Option<u64>,

    /// Live bytes one evaluation may hold at a door that runs code it did not
    /// write: a session (`eval`, `repl`, `serve`), live evaluation in the
    /// editor, a project rule, a Bluefile (resolving a dependency evaluates
    /// its manifest); `null` lifts it. 1 GiB by default.
    pub guest_max_alloc_bytes: Option<u64>,

    pub flash_bytes_per_second: u64,

    /// Threads `blue run` runs a program's `:normal` processes on when its
    /// project declares no `schedulers(n)`; at least 1, the default.
    pub schedulers: usize,
}

impl BlueConfig {
    /// The execution bounds, as the runtime takes them.
    #[must_use]
    pub fn execution_bounds(&self) -> blue_lang_runtime::ExecutionBounds {
        blue_lang_runtime::ExecutionBounds {
            max_call_depth: self.max_call_depth,
            max_steps: self.max_steps,
            max_alloc_bytes: self.max_alloc_bytes,
            guest_max_alloc_bytes: self.guest_max_alloc_bytes,
            max_dispatch_steps: None,
        }
    }
}

impl Default for BlueConfig {
    fn default() -> Self {
        Self::prescribed_default()
    }
}

impl BlueConfig {
    const KEYS: [&'static str; 8] = [
        "solver_max_steps",
        "max_expr_depth",
        "max_call_depth",
        "max_steps",
        "max_alloc_bytes",
        "guest_max_alloc_bytes",
        "flash_bytes_per_second",
        "schedulers",
    ];

    fn entries(&self) -> [(&'static str, Scalar); 8] {
        [
            (Self::KEYS[0], Some(self.solver_max_steps as u64)),
            (Self::KEYS[1], Some(self.max_expr_depth as u64)),
            (Self::KEYS[2], Some(self.max_call_depth as u64)),
            (Self::KEYS[3], self.max_steps.map(|n| n as u64)),
            (Self::KEYS[4], self.max_alloc_bytes),
            (Self::KEYS[5], self.guest_max_alloc_bytes),
            (Self::KEYS[6], Some(self.flash_bytes_per_second)),
            (Self::KEYS[7], Some(self.schedulers as u64)),
        ]
    }

    #[must_use]
    pub fn to_yaml(&self) -> String {
        self.entries()
            .iter()
            .map(|(k, v)| {
                format!(
                    "{k}: {}\n",
                    v.map_or_else(|| "null".to_string(), |n| n.to_string())
                )
            })
            .collect()
    }

    #[must_use]
    pub fn to_blue(&self) -> String {
        let body: Vec<String> = self
            .entries()
            .iter()
            .map(|(k, v)| {
                format!(
                    "  {k}: {}",
                    v.map_or_else(|| "nil".to_string(), |n| n.to_string())
                )
            })
            .collect();
        format!("{{\n{}\n}}\n", body.join(",\n"))
    }

    pub fn overlay(mut self, pairs: &[(String, Scalar)]) -> Result<Self, String> {
        for (k, v) in pairs {
            match k.as_str() {
                "solver_max_steps" => self.solver_max_steps = as_usize(k, *v)?,
                "max_expr_depth" => self.max_expr_depth = as_usize(k, *v)?,
                "max_call_depth" => self.max_call_depth = as_usize(k, *v)?,
                "max_steps" => self.max_steps = v.map(|n| n as usize),
                "max_alloc_bytes" => self.max_alloc_bytes = *v,
                "guest_max_alloc_bytes" => self.guest_max_alloc_bytes = *v,
                "flash_bytes_per_second" => {
                    self.flash_bytes_per_second =
                        v.ok_or_else(|| format!("`{k}` must be a whole number"))?
                }
                "schedulers" => self.schedulers = as_usize(k, *v)?,
                _ => {}
            }
        }
        Ok(self)
    }

    pub fn from_source(path: &std::path::Path, src: &str) -> Result<Self, String> {
        let pairs = if path.extension().is_some_and(|e| e == "b") {
            read_blue(src)?
        } else {
            read_yaml(src)?
        };
        Self::prescribed_default().overlay(&pairs)
    }

    #[must_use]
    pub fn resolve_tier(tier: ConfigTier) -> Self {
        match tier {
            ConfigTier::Bare | ConfigTier::Discovered => Self::bare(),
            ConfigTier::Default => Self::prescribed_default(),
            ConfigTier::Custom(path) => match std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|src| Self::from_source(&path, &src))
            {
                Ok(cfg) => cfg,
                Err(e) => {
                    eprintln!(
                        "blue: config {} not used ({e}); running on the prescribed defaults",
                        path.display()
                    );
                    Self::prescribed_default()
                }
            },
        }
    }

    #[must_use]
    pub fn bare() -> Self {
        Self {
            solver_max_steps: 0,
            max_expr_depth: 0,
            max_call_depth: 0,
            max_steps: Some(0),
            max_alloc_bytes: Some(0),
            guest_max_alloc_bytes: Some(0),
            flash_bytes_per_second: 0,
            schedulers: 1,
        }
    }

    #[must_use]
    pub fn prescribed_default() -> Self {
        // The CONSTANTS, never copies of their values. A literal here would be
        // a second place for each bound to be stated, and the two would drift
        // the first time someone tuned one — the `INFIX`-table defect wearing
        // a config hat.
        Self {
            solver_max_steps: blue_lang_pkg::DEFAULT_MAX_STEPS,
            max_expr_depth: blue_lang_syntax::MAX_EXPR_DEPTH,
            max_call_depth: blue_lang_runtime::ExecutionBounds::DEFAULT.max_call_depth,
            max_steps: blue_lang_runtime::ExecutionBounds::DEFAULT.max_steps,
            max_alloc_bytes: blue_lang_runtime::ExecutionBounds::DEFAULT.max_alloc_bytes,
            guest_max_alloc_bytes: blue_lang_runtime::ExecutionBounds::DEFAULT
                .guest_max_alloc_bytes,
            flash_bytes_per_second: blue_lang_runtime::wire::DEFAULT_FLASH_RATE,
            schedulers: blue_lang_proc::node::DEFAULT_SCHEDULERS,
        }
    }
}

/// Resolve the config the `blue` binary should run with.
///
/// Precedence, highest first:
///
/// 1. `BLUE_TIER` — an explicit operator override, so it wins outright.
/// 2. `BLUE_CONFIG` naming a file that exists — the YAML the module trio
///    deploys, overlaid on the prescribed defaults.
/// 3. The prescribed defaults.
///
/// A `BLUE_CONFIG` pointing at a file that is **absent** falls through to (3)
/// rather than failing: the module trio writes the YAML on activation, and a
/// binary that refuses to start between activations would be worse than one
/// that runs on its own defaults.
#[must_use]
pub fn resolve() -> BlueConfig {
    BlueConfig::resolve_tier(tier_from_env())
}

fn tier_from_env() -> ConfigTier {
    if std::env::var_os(TIER_ENV).is_some() {
        return ConfigTier::from_env(TIER_ENV);
    }
    match std::env::var_os(CONFIG_ENV) {
        Some(raw) => {
            let path = PathBuf::from(raw);
            if path.is_file() {
                ConfigTier::Custom(path)
            } else {
                ConfigTier::Default
            }
        }
        None => ConfigTier::Default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The gate on "exactly eight knobs".
    ///
    /// An exhaustive destructure: an eighth field makes this `E0027 pattern does
    /// not mention field`, so the test binary stops compiling and `cargo test`
    /// goes red. Red run recorded 2026-08-01 by adding a `formatter_width`
    /// field — `error[E0027]: pattern does not mention field
    /// `formatter_width`` — then removing it. Re-recorded 2026-09-29: adding
    /// `max_call_depth` and `max_steps` failed it the same way until the
    /// pattern named them. Re-recorded 2026-10-30: adding `max_alloc_bytes`
    /// and `guest_max_alloc_bytes` failed it the same way.
    ///
    /// Tier-honest: this catches an addition, it does not make one
    /// unrepresentable. Whoever updates the pattern has to have read the rule
    /// in this module's docs, which is the whole mechanism.
    #[test]
    fn the_surface_is_exactly_eight_knobs() {
        let BlueConfig {
            solver_max_steps: _,
            max_expr_depth: _,
            max_call_depth: _,
            max_steps: _,
            max_alloc_bytes: _,
            guest_max_alloc_bytes: _,
            flash_bytes_per_second: _,
            schedulers: _,
        } = BlueConfig::prescribed_default();
    }

    #[test]
    fn bare_is_zero_opinion() {
        let b = BlueConfig::bare();
        assert_eq!(b.solver_max_steps, 0);
        assert_eq!(b.max_expr_depth, 0);
        assert_eq!(b.max_call_depth, 0);
        assert_eq!(
            b.max_steps,
            Some(0),
            "the floor runs nothing, like its siblings"
        );
        assert_eq!(b.max_alloc_bytes, Some(0));
        assert_eq!(b.guest_max_alloc_bytes, Some(0));
        assert_eq!(
            b.flash_bytes_per_second, 0,
            "the floor sends no Flash frame"
        );
        assert_eq!(b.schedulers, 1, "the floor runs on the node's own thread");
    }

    /// The prescribed tier IS the shipped constants — not a copy of them.
    ///
    /// This is the test that makes the config non-decorative in the other
    /// direction: tune `DEFAULT_MAX_STEPS` or `MAX_EXPR_DEPTH` and the
    /// prescribed tier follows automatically, because it never held a literal.
    #[test]
    fn prescribed_default_is_the_constants_themselves() {
        let d = BlueConfig::prescribed_default();
        assert_eq!(d.solver_max_steps, blue_lang_pkg::DEFAULT_MAX_STEPS);
        assert_eq!(d.max_expr_depth, blue_lang_syntax::MAX_EXPR_DEPTH);
        assert_eq!(
            d.execution_bounds(),
            blue_lang_runtime::ExecutionBounds::DEFAULT
        );
        assert_eq!(d.max_call_depth, tatara_lisp_eval::vm::DEFAULT_MAX_DEPTH);
        assert_eq!(
            d.max_steps, None,
            "a default step bound would end runs that work today"
        );
        assert_eq!(d.solver_max_steps, 100_000, "the shipped value, pinned");
        assert_eq!(d.max_expr_depth, 256, "the shipped value, pinned");
        assert_eq!(d.max_call_depth, 100_000, "the shipped value, pinned");
        assert_eq!(d.max_steps, None, "the shipped value, pinned");
        assert_eq!(
            d.max_alloc_bytes, None,
            "a default memory bound on `blue run` would end runs that work today"
        );
        assert_eq!(
            d.guest_max_alloc_bytes,
            Some(blue_lang_runtime::memory::GUEST_MAX_ALLOC_BYTES)
        );
        assert_eq!(
            d.guest_max_alloc_bytes,
            Some(1 << 30),
            "the shipped value, pinned"
        );
        assert_eq!(
            d.flash_bytes_per_second,
            blue_lang_runtime::wire::DEFAULT_FLASH_RATE
        );
        assert_eq!(
            d.flash_bytes_per_second, 16_384,
            "the shipped value, pinned"
        );
        assert_eq!(d.schedulers, blue_lang_proc::node::DEFAULT_SCHEDULERS);
        assert_eq!(d.schedulers, 1, "the shipped value, pinned");
    }

    #[test]
    fn bare_and_default_differ() {
        assert_ne!(BlueConfig::bare(), BlueConfig::prescribed_default());
    }

    #[test]
    fn default_trait_delegates_to_prescribed() {
        assert_eq!(BlueConfig::default(), BlueConfig::prescribed_default());
    }

    #[test]
    fn resolve_tier_dispatches_each_tier() {
        assert_eq!(
            BlueConfig::resolve_tier(ConfigTier::Bare),
            BlueConfig::bare()
        );
        assert_eq!(
            BlueConfig::resolve_tier(ConfigTier::Default),
            BlueConfig::prescribed_default()
        );
    }

    #[test]
    fn the_deployed_yaml_and_blue_dot_b_resolve_to_the_same_config() {
        let mut d = BlueConfig::prescribed_default();
        d.solver_max_steps = 7;
        d.max_steps = Some(9);
        d.max_alloc_bytes = None;
        let yaml =
            BlueConfig::from_source(std::path::Path::new("blue.yaml"), &d.to_yaml()).expect("yaml");
        let blue =
            BlueConfig::from_source(std::path::Path::new("blue.b"), &d.to_blue()).expect("blue");
        assert_eq!(yaml, d);
        assert_eq!(blue, d);
    }

    #[test]
    fn a_partial_file_overlays_the_prescribed_defaults() {
        let cfg = BlueConfig::from_source(std::path::Path::new("blue.yaml"), "max_steps: 5\n")
            .expect("yaml");
        assert_eq!(cfg.max_steps, Some(5));
        assert_eq!(
            cfg.solver_max_steps,
            BlueConfig::prescribed_default().solver_max_steps
        );
    }

    #[test]
    fn a_bad_value_refuses_the_file_and_runs_on_defaults() {
        assert!(
            BlueConfig::from_source(std::path::Path::new("blue.yaml"), "schedulers: lots\n")
                .is_err()
        );
        assert!(
            BlueConfig::from_source(std::path::Path::new("blue.yaml"), "a:\n  b: 1\n").is_err()
        );
    }

    #[test]
    fn the_shipped_blue_dot_b_is_read_as_the_prescribed_defaults() {
        let path = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../blue.b"));
        let src = std::fs::read_to_string(path).expect("blue.b sits at the workspace root");
        assert_eq!(
            BlueConfig::from_source(path, &src),
            Ok(BlueConfig::prescribed_default())
        );
    }

    #[test]
    fn the_diff_marks_only_the_changed_bounds() {
        let diff = unified_diff(
            &BlueConfig::bare().to_yaml(),
            &BlueConfig::prescribed_default().to_yaml(),
        );
        assert!(
            diff.contains("-solver_max_steps: 0\n+solver_max_steps: 100000\n"),
            "{diff}"
        );
        assert!(diff.contains(" schedulers: 1\n"), "{diff}");
    }

    #[test]
    fn the_tier_names_parse_as_shikumi_parsed_them() {
        assert_eq!(ConfigTier::parse(" Bare "), ConfigTier::Bare);
        assert_eq!(ConfigTier::parse(""), ConfigTier::Default);
        assert_eq!(ConfigTier::parse("discovered"), ConfigTier::Discovered);
        assert_eq!(
            ConfigTier::parse("/etc/blue.yaml"),
            ConfigTier::Custom(PathBuf::from("/etc/blue.yaml"))
        );
    }

    /// The nix module trio and this struct must agree on the YAML key names.
    ///
    /// They are a **silent** contract otherwise: serde ignores unknown keys, so
    /// renaming a field here would leave the deployed YAML setting nothing at
    /// all, and blue would run on defaults while an operator read their own
    /// config file and believed it. Reading `flake.nix` is crude, and it is the
    /// only thing on either side that can see both.
    ///
    /// Red run recorded 2026-08-01: a `#[serde(rename = "max_expression_depth")]`
    /// on `max_expr_depth` — the wire-name drift this exists to catch, in its
    /// purest form — turned this red with
    /// ``flake.nix must emit the `max_expression_depth` key``.
    #[test]
    fn every_field_is_emitted_by_the_module_trio() {
        let json =
            serde_json::to_value(BlueConfig::prescribed_default()).expect("BlueConfig serializes");
        let keys: Vec<String> = json
            .as_object()
            .expect("BlueConfig is a struct, so a JSON object")
            .keys()
            .cloned()
            .collect();
        assert_eq!(keys.len(), 8, "eight knobs, per this module's docs");

        let flake =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../flake.nix"))
                .expect("the workspace flake is two directories up from this crate");
        for key in keys {
            assert!(
                flake.contains(&key),
                "flake.nix must emit the `{key}` key in its shikumiDefaults — \
                 otherwise the deployed YAML sets nothing and blue silently \
                 runs on defaults"
            );
        }
    }

    /// The env-var name has to match what `mkModuleTrio` derives from the tool
    /// name, or the deployed YAML is never found.
    #[test]
    fn blue_config_env_matches_the_module_trio() {
        // substrate/lib/module-trio.nix:248 — uppercase, `-` → `_`, + "_CONFIG".
        assert_eq!(CONFIG_ENV, "BLUE_CONFIG");
        assert_eq!(TIER_ENV, "BLUE_TIER");
    }

    /// `blue.b` — blue configured in blue — lowers to what shikumi accepts.
    ///
    /// shikumi's `sexp_to_value_root` takes the first top-level form, drops a
    /// leading head symbol, and requires the remainder to be a kwargs list:
    /// non-empty, even length, every even slot an `Atom::Keyword`. That
    /// predicate is re-stated here against the tree blue's OWN parser produces,
    /// which is the honest form of the claim available from inside this repo —
    /// see the note below on why the provider is not called directly.
    ///
    /// **Executed evidence, recorded because this test cannot produce it:**
    /// the shipped `shikumi::blue_provider::load_from_str` was run against this
    /// exact source on 2026-08-01 and returned
    /// `Dict({"max_expr_depth": Num(I64(…)), "solver_max_steps": Num(I64(…))})`,
    /// which then resolved through `BlueConfig::resolve_progressive_with` into
    /// a populated `BlueConfig`. Three near-miss surface forms were measured to
    /// FAIL in the same run; `blue.b`'s header records which and why.
    ///
    /// **Why the provider is not a dependency here.** shikumi's `blue` feature
    /// pins `blue-lang-syntax = "0.0.2"` from crates.io. Turning it on inside
    /// this workspace resolves a SECOND copy of blue's parser beside the local
    /// path dep, so the assertion would be about a published 0.0.2 rather than
    /// the 0.0.9 this repo ships and tests — a test that measures the wrong
    /// parser is worse than one that measures the shape. Closing that gap is
    /// shikumi's bump to make, not blue's.
    #[test]
    fn blue_dot_b_lowers_to_a_shape_shikumi_accepts() {
        let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../blue.b"))
            .expect("blue.b sits at the workspace root");
        let forms = blue_lang_syntax::parse_program(&src).expect("blue.b must parse");
        assert_eq!(forms.len(), 1, "shikumi reads the FIRST form and only it");

        let blue_lang_syntax::Sexp::List(items) = &forms[0] else {
            panic!("a config form must be a list, got {:?}", forms[0]);
        };
        // `sexp_to_value_root`: a leading Symbol is the head and is dropped.
        // For a map literal that head is `hash-map`.
        let start = match items.first() {
            Some(blue_lang_syntax::Sexp::Atom(blue_lang_syntax::Atom::Symbol(s))) => {
                assert_eq!(s, blue_lang_syntax::LOWERED_MAP);
                1
            }
            other => panic!("expected a head symbol, got {other:?}"),
        };
        let rest = &items[start..];

        // `is_kwargs_list`, restated.
        assert!(!rest.is_empty(), "an empty body maps to an empty dict");
        assert_eq!(rest.len() % 2, 0, "kwargs pair up");
        let keys: Vec<&str> = rest
            .iter()
            .step_by(2)
            .map(|s| match s {
                blue_lang_syntax::Sexp::Atom(blue_lang_syntax::Atom::Keyword(k)) => k.as_str(),
                other => panic!(
                    "every key must be a KEYWORD — a string key is `Atom::Str` and \
                     shikumi's kwargs test rejects it. Got {other:?}"
                ),
            })
            .collect();
        assert_eq!(
            keys,
            vec![
                "solver_max_steps",
                "max_expr_depth",
                "max_call_depth",
                "max_steps",
                "max_alloc_bytes",
                "guest_max_alloc_bytes",
                "flash_bytes_per_second",
                "schedulers"
            ]
        );

        // And the values are the prescribed bounds, so the file documents the
        // shipped defaults rather than drifting from them. `nil` is an absent
        // bound (shikumi maps `Sexp::Nil` to none): how an unbounded `Option`
        // field is stated.
        let bounds: Vec<Option<i64>> = rest
            .iter()
            .skip(1)
            .step_by(2)
            .map(|s| match s {
                blue_lang_syntax::Sexp::Atom(blue_lang_syntax::Atom::Int(n)) => Some(*n),
                blue_lang_syntax::Sexp::Nil => None,
                other => panic!("a bound must be an integer or nil, got {other:?}"),
            })
            .collect();
        let d = BlueConfig::prescribed_default();
        assert_eq!(
            bounds,
            vec![
                Some(d.solver_max_steps as i64),
                Some(d.max_expr_depth as i64),
                Some(d.max_call_depth as i64),
                d.max_steps.map(|n| n as i64),
                d.max_alloc_bytes.map(|n| n as i64),
                d.guest_max_alloc_bytes.map(|n| n as i64),
                Some(d.flash_bytes_per_second as i64),
                Some(d.schedulers as i64)
            ],
            "blue.b must state the shipped defaults"
        );
    }

    /// An absent `BLUE_CONFIG` target degrades to the prescribed tier rather
    /// than erroring — see [`resolve`]'s docs for why that is the right choice.
    #[test]
    fn a_missing_config_file_falls_through_to_the_prescribed_tier() {
        let missing = std::path::PathBuf::from("/nonexistent/blue/blue.yaml");
        assert!(!missing.is_file(), "precondition");
        // Exercised through the same predicate `tier_from_env` applies, without
        // mutating process-global env (which would race other tests).
        let tier = if missing.is_file() {
            ConfigTier::Custom(missing)
        } else {
            ConfigTier::Default
        };
        assert_eq!(
            BlueConfig::resolve_tier(tier),
            BlueConfig::prescribed_default()
        );
    }
}
