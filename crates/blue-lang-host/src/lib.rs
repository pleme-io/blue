pub use blue_lang_host_macros::host;
pub use blue_lang_runtime::domain::{domain_form, DomainError};
pub use blue_lang_runtime::host_surface::FILE as SURFACE_FILE;
pub use blue_lang_runtime::hosted::{CallError, FramedError, Hosted};
pub use blue_lang_runtime::session::{
    frame_granting, pure_frame, Config as SessionConfig, Failure, Item, Load as SessionLoad,
    Outcome, Paired, Session, Step, Stop,
};
pub use blue_lang_runtime::uses::{Entry, Loader, NoLoader};
pub use blue_lang_runtime::RunError;
pub use blue_lang_waku::Capability;
pub use tatara_lisp::TataraDomain;
pub use tatara_lisp_eval::vm::Budget;
pub use tatara_lisp_eval::{
    Arity, EvalError, FromValue, Interpreter, IntoValue, MapKey, Span, Value,
};

#[cfg(feature = "packages")]
pub use blue_lang_pkg::embedded::Standard;

#[cfg(feature = "packages")]
pub mod world;

/// One package compiled into the host, beside the standard distribution.
///
/// A host that ships its own bidama with `include_str!` loads it under
/// `name` from `files` (label, source); every other name, and every
/// package's `needs` and `version`, is answered by [`Standard`].
#[cfg(feature = "packages")]
#[derive(Debug, Clone, Copy)]
pub struct Embedded<'a> {
    pub name: &'a str,
    pub files: &'a [(&'a str, &'a str)],
}

#[cfg(feature = "packages")]
impl Loader for Embedded<'_> {
    fn load(&self, name: &str) -> Result<Vec<(String, String)>, String> {
        if name == self.name {
            Ok(self
                .files
                .iter()
                .map(|(label, text)| ((*label).to_owned(), (*text).to_owned()))
                .collect())
        } else {
            Standard.load(name)
        }
    }

    fn needs(
        &self,
        package: &str,
        entry_dir: Option<&std::path::Path>,
    ) -> Option<std::collections::BTreeSet<String>> {
        Standard.needs(package, entry_dir)
    }

    fn version(&self, package: &str, entry_dir: Option<&std::path::Path>) -> Option<String> {
        Standard.version(package, entry_dir)
    }

    fn children(&self, name: &str) -> Vec<String> {
        Standard.children(name)
    }

    fn moved(&self, name: &str) -> Option<blue_lang_runtime::uses::PackageMove> {
        if name == self.name {
            return None;
        }
        Standard.moved(name)
    }
}

/// One package compiled into the host, over any other loader: every other
/// name, and every package's `needs` and `version`, is answered by `rest`.
#[cfg(feature = "packages")]
#[derive(Clone, Copy)]
pub struct EmbeddedOver<'a> {
    pub own: Embedded<'a>,
    pub rest: &'a dyn Loader,
}

#[cfg(feature = "packages")]
impl Loader for EmbeddedOver<'_> {
    fn load(&self, name: &str) -> Result<Vec<(String, String)>, String> {
        if name == self.own.name {
            self.own.load(name)
        } else {
            self.rest.load(name)
        }
    }

    fn needs(
        &self,
        package: &str,
        entry_dir: Option<&std::path::Path>,
    ) -> Option<std::collections::BTreeSet<String>> {
        self.rest.needs(package, entry_dir)
    }

    fn version(&self, package: &str, entry_dir: Option<&std::path::Path>) -> Option<String> {
        self.rest.version(package, entry_dir)
    }

    fn moved(&self, name: &str) -> Option<blue_lang_runtime::uses::PackageMove> {
        if name == self.own.name {
            return None;
        }
        self.rest.moved(name)
    }

    /// A level compiled in this way is a child of the level above it, so a
    /// chain of these holds a whole tree.
    fn children(&self, name: &str) -> Vec<String> {
        let mut out = self.rest.children(name);
        let own = self.own.name;
        if own
            .rsplit_once('/')
            .is_some_and(|(parent, _)| parent == name)
            && !out.iter().any(|c| c == own)
        {
            out.push(own.to_string());
            out.sort();
        }
        out
    }
}

pub trait Host: Sized + 'static {
    const SURFACE: &'static [HostFn];

    fn install_into<O: 'static>(interp: &mut Interpreter<O>, part: fn(&mut O) -> &mut Self);

    fn install(interp: &mut Interpreter<Self>) {
        Self::install_into(interp, |h| h);
    }
}

impl Host for () {
    const SURFACE: &'static [HostFn] = &[];

    fn install_into<O: 'static>(_: &mut Interpreter<O>, _: fn(&mut O) -> &mut Self) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostFn {
    pub name: &'static str,
    pub params: &'static [&'static str],
    pub required: usize,
    pub doc: &'static str,
}

#[must_use]
pub fn surface_json<H: Host>() -> String {
    blue_lang_runtime::host_surface::render(
        H::SURFACE
            .iter()
            .map(|f| (f.name, f.params, f.required, f.doc)),
    )
}

#[derive(Debug, thiserror::Error)]
pub enum SurfaceFile {
    #[error(
        "{path} does not match the host's surface; write it with blue_lang_host::write_surface"
    )]
    Stale { path: String },
    #[error("{path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

pub fn write_surface<H: Host>(path: &std::path::Path) -> Result<(), SurfaceFile> {
    std::fs::write(path, surface_json::<H>()).map_err(|source| SurfaceFile::Io {
        path: path.display().to_string(),
        source,
    })
}

pub fn surface_fresh<H: Host>(path: &std::path::Path) -> Result<(), SurfaceFile> {
    let shown = path.display().to_string();
    let committed = std::fs::read_to_string(path).map_err(|source| SurfaceFile::Io {
        path: shown.clone(),
        source,
    })?;
    if committed == surface_json::<H>() {
        Ok(())
    } else {
        Err(SurfaceFile::Stale { path: shown })
    }
}

#[must_use]
pub fn host_effect_names() -> Vec<&'static str> {
    Capability::host_effects()
        .into_iter()
        .flat_map(Capability::names)
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Domain<T>(pub T);

impl<T: TataraDomain> FromValue for Domain<T> {
    fn from_value(v: &Value, at: Span) -> Result<Self, EvalError> {
        blue_lang_runtime::domain::compile_value(v)
            .map(Domain)
            .map_err(|e| EvalError::native_fn(T::KEYWORD, e.to_string(), at))
    }
}

type Extension<'a, H> = Box<dyn FnOnce(&mut Interpreter<H>) + 'a>;

pub struct Load<'a, H: Host> {
    entry: Entry<'a>,
    loader: &'a dyn Loader,
    extensions: Vec<Extension<'a, H>>,
    frame: Option<(&'a dyn Fn(&str) -> bool, Budget)>,
    posture: Option<Vec<Capability>>,
    withheld: Withheld,
    canonical: Canonical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Withheld {
    #[default]
    Breach,
    Catchable,
}

pub const POSTURE: &str = "this program's posture";

impl<'a, H: Host> Load<'a, H> {
    #[must_use]
    pub fn loader(mut self, loader: &'a dyn Loader) -> Self {
        self.loader = loader;
        self
    }

    #[must_use]
    pub fn extend(mut self, install: impl FnOnce(&mut Interpreter<H>) + 'a) -> Self {
        self.extensions.push(Box::new(install));
        self
    }

    #[must_use]
    pub fn part<P: Host>(self, project: fn(&mut H) -> &mut P) -> Self {
        self.extend(move |interp| P::install_into(interp, project))
    }

    #[must_use]
    pub fn canonical(mut self, canonical: Canonical) -> Self {
        self.canonical = canonical;
        self
    }

    #[must_use]
    pub fn frame(mut self, permits: &'a dyn Fn(&str) -> bool, budget: Budget) -> Self {
        self.frame = Some((permits, budget));
        self
    }

    #[must_use]
    pub fn posture(mut self, allowed: &[Capability]) -> Self {
        self.posture = Some(allowed.to_vec());
        self
    }

    #[must_use]
    pub fn catchable(mut self) -> Self {
        self.withheld = Withheld::Catchable;
        self
    }

    pub fn load(self, host: &mut H) -> Result<Program<H>, Error> {
        if self.canonical == Canonical::Required {
            let label = self.entry.path.map_or_else(
                || "the host's entry program".to_owned(),
                |p| p.display().to_string(),
            );
            blue_lang_pkg::canonical::require(&label, self.entry.text)?;
        }
        let extensions = self.extensions;
        let refused = refused_by(self.posture.as_deref());
        let withheld = self.withheld;
        let install = move |interp: &mut Interpreter<H>| {
            H::install(interp);
            for extension in extensions {
                extension(interp);
            }
            for capability in refused {
                for name in capability.names() {
                    interp.register_fn(name, Arity::Any, move |_: &[Value], _: &mut H, span| {
                        Err(match withheld {
                            Withheld::Breach => {
                                blue_lang_runtime::breach(name, capability, POSTURE, span)
                            }
                            Withheld::Catchable => EvalError::native_fn(
                                name.to_owned(),
                                format!("this program's posture refuses {}", capability.label()),
                                span,
                            ),
                        })
                    });
                }
            }
        };
        let hosted = match self.frame {
            Some((permits, budget)) => blue_lang_runtime::hosted::load_hosted_in_frame(
                self.entry,
                self.loader,
                host,
                install,
                permits,
                budget,
            )?,
            None => blue_lang_runtime::hosted::load_hosted(self.entry, self.loader, host, install)?,
        };
        Ok(Program { hosted })
    }
}

#[must_use]
pub fn refused_by(allowed: Option<&[Capability]>) -> Vec<Capability> {
    allowed.map_or_else(Vec::new, |allowed| {
        Capability::host_effects()
            .into_iter()
            .filter(|c| !allowed.contains(c))
            .collect()
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Canonical {
    #[default]
    Required,
    AsWritten,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    NotCanonical(#[from] blue_lang_pkg::canonical::Refusal),
    #[error(transparent)]
    Load(#[from] RunError),
    #[error(transparent)]
    Framed(#[from] FramedError),
    #[error(transparent)]
    Call(#[from] CallError),
    #[error("{name} returned a value the host cannot read: {message}")]
    Returned { name: String, message: String },
}

pub trait Args {
    fn into_args(self) -> Vec<Value>;
}

impl Args for Vec<Value> {
    fn into_args(self) -> Vec<Value> {
        self
    }
}

macro_rules! args_tuple {
    ($($t:ident),*) => {
        impl<$($t: IntoValue),*> Args for ($($t,)*) {
            #[allow(non_snake_case)]
            fn into_args(self) -> Vec<Value> {
                let ($($t,)*) = self;
                vec![$($t.into_value()),*]
            }
        }
    };
}

args_tuple!();
args_tuple!(A);
args_tuple!(A, B);
args_tuple!(A, B, C);
args_tuple!(A, B, C, D);
args_tuple!(A, B, C, D, E);
args_tuple!(A, B, C, D, E, F);
args_tuple!(A, B, C, D, E, F, G);
args_tuple!(A, B, C, D, E, F, G, I);

pub struct Program<H: Host> {
    hosted: Hosted<H>,
}

impl<H: Host> Program<H> {
    #[must_use]
    pub fn builder(entry: Entry<'_>) -> Load<'_, H> {
        #[cfg(feature = "packages")]
        let loader: &dyn Loader = &Standard;
        #[cfg(not(feature = "packages"))]
        let loader: &dyn Loader = &NoLoader;
        Load {
            entry,
            loader,
            extensions: Vec::new(),
            frame: None,
            posture: None,
            withheld: Withheld::Breach,
            canonical: Canonical::Required,
        }
    }

    #[cfg(feature = "packages")]
    pub fn load(entry: Entry<'_>, host: &mut H) -> Result<Self, Error> {
        Self::load_with(entry, &Standard, host)
    }

    pub fn load_with(entry: Entry<'_>, loader: &dyn Loader, host: &mut H) -> Result<Self, Error> {
        Self::builder(entry).loader(loader).load(host)
    }

    pub fn load_in_frame(
        entry: Entry<'_>,
        loader: &dyn Loader,
        host: &mut H,
        permits: &dyn Fn(&str) -> bool,
        budget: Budget,
    ) -> Result<Self, Error> {
        Self::builder(entry)
            .loader(loader)
            .frame(permits, budget)
            .load(host)
    }

    #[must_use]
    pub fn defines(&self, name: &str) -> bool {
        self.hosted.defines(name)
    }

    pub fn call<R: FromValue>(
        &mut self,
        name: &str,
        args: impl Args,
        host: &mut H,
    ) -> Result<R, Error> {
        let value = self.hosted.try_call(name, args.into_args(), host)?;
        read(name, &value)
    }

    pub fn call_budgeted<R: FromValue>(
        &mut self,
        name: &str,
        args: impl Args,
        host: &mut H,
        budget: Budget,
    ) -> Result<R, Error> {
        let value = self
            .hosted
            .call_budgeted(name, args.into_args(), host, budget)?;
        read(name, &value)
    }

    #[must_use]
    pub fn hosted(&self) -> &Hosted<H> {
        &self.hosted
    }

    #[must_use]
    pub fn into_hosted(self) -> Hosted<H> {
        self.hosted
    }
}

fn read<R: FromValue>(name: &str, value: &Value) -> Result<R, Error> {
    R::from_value(value, Span::synthetic()).map_err(|e| Error::Returned {
        name: name.to_owned(),
        message: e.short_message(),
    })
}

#[doc(hidden)]
pub mod __private {
    use super::{EvalError, IntoValue, Span, Value};

    #[must_use]
    pub fn argument(
        name: &str,
        position: usize,
        label: &str,
        e: &EvalError,
        span: Span,
    ) -> EvalError {
        EvalError::native_fn(
            name.to_owned(),
            format!("argument {position} ({label}): {}", e.short_message()),
            span,
        )
    }

    pub fn fallible<T: IntoValue, E: std::fmt::Display>(
        name: &str,
        result: Result<T, E>,
        span: Span,
    ) -> Result<Value, EvalError> {
        result
            .map(IntoValue::into_value)
            .map_err(|e| EvalError::native_fn(name.to_owned(), e.to_string(), span))
    }
}
