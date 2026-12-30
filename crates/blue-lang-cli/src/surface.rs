use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};
use std::sync::OnceLock;

pub const GOLDEN: &str = include_str!("../surface.golden.json");
pub const SUBCOMMAND_FIELD: &str = "cmd";

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Command {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub long_about: Option<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub hide: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<Arg>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<Group>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<Command>,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Takes {
    #[default]
    Flag,
    One,
    Many,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Ty {
    #[default]
    String,
    Path,
    Usize,
    U64,
    U32,
    Choice,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Arg {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub long: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<usize>,
    pub takes: Takes,
    #[serde(skip_serializing_if = "is_string")]
    pub ty: Ty,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub long_help: Option<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub required: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub default: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_values: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_values: Option<usize>,
    #[serde(skip_serializing_if = "is_false")]
    pub trailing: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub hyphen_values: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub last: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub hide: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub required_unless: Vec<String>,
}

fn is_string(t: &Ty) -> bool {
    *t == Ty::String
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Default)]
#[serde(default)]
pub struct Group {
    pub id: String,
    pub args: Vec<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub required: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub multiple: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub requires: Vec<String>,
}

pub fn read(src: &str) -> Result<Command, String> {
    serde_json::from_value(crate::literal::read(src)?)
        .map_err(|e| format!("the surface table does not read as a command tree: {e}"))
}

pub fn write(table: &Command) -> String {
    let json = serde_json::to_value(table).unwrap_or(Json::Null);
    let value = to_value(&json);
    let mut out = blue_lang_runtime::literal::render_value(&value);
    out.push('\n');
    out
}

fn to_value(j: &Json) -> tatara_lisp_eval::Value {
    use tatara_lisp_eval::{MapKey, Value};
    match j {
        Json::Array(xs) => Value::list(xs.iter().map(to_value)),
        Json::Object(m) => Value::map(m.iter().map(|(k, v)| {
            (
                MapKey::Keyword(std::sync::Arc::from(k.as_str())),
                to_value(v),
            )
        })),
        other => blue_lang_runtime::json::json_to_value(other),
    }
}

pub fn table() -> &'static Command {
    static TABLE: OnceLock<Command> = OnceLock::new();
    TABLE.get_or_init(|| {
        serde_json::from_str(include_str!("../surface.json"))
            .unwrap_or_else(|e| panic!("surface.json, which gen/surface.b writes: {e}"))
    })
}

impl Command {
    pub fn find(&self, name: &str) -> Option<&Command> {
        self.commands.iter().find(|c| c.name == name)
    }

    fn arg(&self, id: &str) -> Option<&Arg> {
        self.args.iter().find(|a| a.id == id)
    }

    fn long(&self, name: &str) -> Option<&Arg> {
        self.args.iter().find(|a| a.long.as_deref() == Some(name))
    }

    fn short(&self, c: char) -> Option<&Arg> {
        self.args
            .iter()
            .find(|a| a.short.as_deref().and_then(|s| s.chars().next()) == Some(c))
    }

    fn positionals(&self) -> Vec<&Arg> {
        let mut p: Vec<&Arg> = self.args.iter().filter(|a| a.position.is_some()).collect();
        p.sort_by_key(|a| a.position);
        p
    }

    fn members(&self, id: &str) -> Vec<String> {
        self.groups
            .iter()
            .find(|g| g.id == id)
            .map_or_else(|| vec![id.to_owned()], |g| g.args.clone())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Parsed(Json),
    Help(String),
    Missing(String),
    Version(String),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Refusal {
    pub message: String,
    pub usage: String,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "error: {}\n\nUsage: {}\n\nFor more information, try '--help'.",
            self.message, self.usage
        )
    }
}

pub fn cli(argv: &[std::ffi::OsString]) -> Result<crate::Cli, std::process::ExitCode> {
    use std::process::ExitCode;
    let words: Vec<String> = argv
        .iter()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    match parse(table(), &words) {
        Ok(Outcome::Parsed(j)) => serde_json::from_value(j).map_err(|e| {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }),
        Ok(Outcome::Help(text) | Outcome::Version(text)) => {
            print!("{text}");
            Err(ExitCode::SUCCESS)
        }
        Ok(Outcome::Missing(text)) => {
            eprint!("{text}");
            Err(ExitCode::from(2))
        }
        Err(refusal) => {
            eprintln!("{refusal}");
            Err(ExitCode::from(2))
        }
    }
}

pub fn parse(root: &Command, words: &[String]) -> Result<Outcome, Refusal> {
    Level {
        path: vec![root.name.clone()],
    }
    .parse(root, words)
}

struct Level {
    path: Vec<String>,
}

#[derive(Default)]
struct Seen {
    values: std::collections::BTreeMap<String, Vec<String>>,
    order: Vec<String>,
}

impl Seen {
    fn add(&mut self, id: &str, value: Option<String>) {
        let e = self.values.entry(id.to_owned()).or_default();
        if let Some(v) = value {
            e.push(v);
        }
        if !self.order.iter().any(|o| o == id) {
            self.order.push(id.to_owned());
        }
    }

    fn has(&self, id: &str) -> bool {
        self.values.contains_key(id)
    }
}

impl Level {
    fn refuse(&self, cmd: &Command, message: String) -> Refusal {
        Refusal {
            message,
            usage: usage(&self.path, cmd),
        }
    }

    fn parse(&self, cmd: &Command, words: &[String]) -> Result<Outcome, Refusal> {
        let mut seen = Seen::default();
        let positionals = cmd.positionals();
        let mut cursor = 0usize;
        let mut escaped = false;
        let mut sub: Option<(Json, String)> = None;
        let mut i = 0usize;
        while i < words.len() {
            let w = &words[i];
            i += 1;
            let pending = positionals.get(cursor).copied();
            if escaped || pending.is_some_and(|p| p.trailing && seen.has(&p.id)) {
                self.positional(
                    cmd,
                    &positionals,
                    &mut cursor,
                    &mut seen,
                    w.clone(),
                    escaped,
                )?;
                continue;
            }
            if w == "--" {
                escaped = true;
                continue;
            }
            if let Some(body) = w.strip_prefix("--").filter(|b| !b.is_empty()) {
                let (name, inline) = match body.split_once('=') {
                    Some((n, v)) => (n, Some(v.to_owned())),
                    None => (body, None),
                };
                if name == "help" {
                    return Ok(Outcome::Help(help(&self.path, cmd, true)));
                }
                if name == "version" && self.path.len() == 1 {
                    return Ok(Outcome::Version(version()));
                }
                match cmd.long(name) {
                    Some(a) => self.option(
                        cmd,
                        a,
                        inline,
                        words,
                        &mut i,
                        &mut seen,
                        &format!("--{name}"),
                    )?,
                    None if pending.is_some_and(|p| p.hyphen_values || p.trailing) => {
                        self.positional(
                            cmd,
                            &positionals,
                            &mut cursor,
                            &mut seen,
                            w.clone(),
                            false,
                        )?;
                    }
                    None => {
                        return Err(
                            self.refuse(cmd, format!("unexpected argument '--{name}' found"))
                        )
                    }
                }
                continue;
            }
            if w.len() > 1 && w.starts_with('-') {
                let mut chars = w[1..].char_indices();
                let first = chars.clone().next().map(|(_, c)| c);
                let known = first.is_some_and(|c| {
                    c == 'h' || (c == 'V' && self.path.len() == 1) || cmd.short(c).is_some()
                });
                if !known && pending.is_some_and(|p| p.hyphen_values || p.trailing) {
                    self.positional(cmd, &positionals, &mut cursor, &mut seen, w.clone(), false)?;
                    continue;
                }
                while let Some((at, c)) = chars.next() {
                    if c == 'h' {
                        return Ok(Outcome::Help(help(&self.path, cmd, false)));
                    }
                    if c == 'V' && self.path.len() == 1 {
                        return Ok(Outcome::Version(version()));
                    }
                    let Some(a) = cmd.short(c) else {
                        return Err(self.refuse(cmd, format!("unexpected argument '-{c}' found")));
                    };
                    if a.takes == Takes::Flag {
                        self.flag(cmd, a, &mut seen)?;
                        continue;
                    }
                    let rest = &w[1 + at + c.len_utf8()..];
                    let inline =
                        (!rest.is_empty()).then(|| rest.trim_start_matches('=').to_owned());
                    self.option(cmd, a, inline, words, &mut i, &mut seen, &format!("-{c}"))?;
                    break;
                }
                continue;
            }
            if !cmd.commands.is_empty() {
                if w == "help" {
                    return Ok(Outcome::Help(self.help_for(cmd, &words[i..])));
                }
                let Some(c) = cmd.find(w) else {
                    return Err(self.refuse(cmd, format!("unrecognized subcommand '{w}'")));
                };
                let mut path = self.path.clone();
                path.push(c.name.clone());
                match (Level { path }).parse(c, &words[i..])? {
                    Outcome::Parsed(j) => sub = Some((j, c.name.clone())),
                    other => return Ok(other),
                }
                break;
            }
            self.positional(cmd, &positionals, &mut cursor, &mut seen, w.clone(), false)?;
        }
        self.finish(cmd, seen, sub)
    }

    fn help_for(&self, cmd: &Command, rest: &[String]) -> String {
        let mut path = self.path.clone();
        let mut at = cmd;
        for w in rest {
            match at.find(w) {
                Some(c) => {
                    path.push(c.name.clone());
                    at = c;
                }
                None => break,
            }
        }
        help(&path, at, true)
    }

    fn positional(
        &self,
        cmd: &Command,
        positionals: &[&Arg],
        cursor: &mut usize,
        seen: &mut Seen,
        w: String,
        escaped: bool,
    ) -> Result<(), Refusal> {
        if escaped {
            if let Some(last) = positionals.iter().find(|p| p.last) {
                seen.add(&last.id, Some(w));
                return Ok(());
            }
        }
        loop {
            let Some(p) = positionals.get(*cursor) else {
                return Err(self.refuse(cmd, format!("unexpected argument '{w}' found")));
            };
            if p.last && !escaped {
                return Err(self.refuse(cmd, format!("unexpected argument '{w}' found")));
            }
            if p.takes == Takes::Many {
                seen.add(&p.id, Some(w));
                return Ok(());
            }
            if seen.has(&p.id) {
                *cursor += 1;
                continue;
            }
            seen.add(&p.id, Some(w));
            *cursor += 1;
            return Ok(());
        }
    }

    fn flag(&self, cmd: &Command, a: &Arg, seen: &mut Seen) -> Result<(), Refusal> {
        if seen.has(&a.id) {
            return Err(self.refuse(
                cmd,
                format!(
                    "the argument '{}' cannot be used multiple times",
                    display(a)
                ),
            ));
        }
        seen.add(&a.id, None);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn option(
        &self,
        cmd: &Command,
        a: &Arg,
        inline: Option<String>,
        words: &[String],
        i: &mut usize,
        seen: &mut Seen,
        spelled: &str,
    ) -> Result<(), Refusal> {
        if a.takes == Takes::Flag {
            if inline.is_some() {
                return Err(self.refuse(cmd, format!("unexpected value for '{spelled}'")));
            }
            return self.flag(cmd, a, seen);
        }
        if a.takes == Takes::One && seen.has(&a.id) {
            return Err(self.refuse(
                cmd,
                format!(
                    "the argument '{}' cannot be used multiple times",
                    display(a)
                ),
            ));
        }
        if let Some(v) = inline {
            seen.add(&a.id, Some(v));
            return Ok(());
        }
        let max = a.max_values.unwrap_or(1);
        let min = a.min_values.unwrap_or(1);
        let mut taken = 0usize;
        while taken < max {
            let Some(next) = words.get(*i) else { break };
            let flagish = next.len() > 1 && next.starts_with('-') && !a.hyphen_values;
            if flagish || (taken >= min && next == "--") {
                break;
            }
            seen.add(&a.id, Some(next.clone()));
            *i += 1;
            taken += 1;
        }
        if taken < min {
            return Err(self.refuse(
                cmd,
                format!(
                    "a value is required for '{}' but none was supplied",
                    display(a)
                ),
            ));
        }
        Ok(())
    }

    fn finish(
        &self,
        cmd: &Command,
        mut seen: Seen,
        sub: Option<(Json, String)>,
    ) -> Result<Outcome, Refusal> {
        let present: Vec<String> = seen.order.clone();
        for id in &present {
            let a = cmd.arg(id).expect("seen args are table args");
            for v in seen.values.get(id).into_iter().flatten() {
                if a.ty == Ty::Choice && !a.choices.iter().any(|c| c == v) {
                    return Err(self.refuse(
                        cmd,
                        format!(
                            "invalid value '{v}' for '{}'\n  [possible values: {}]",
                            display(a),
                            a.choices.join(", ")
                        ),
                    ));
                }
                if matches!(a.ty, Ty::Usize | Ty::U64 | Ty::U32) && v.parse::<u64>().is_err() {
                    return Err(self.refuse(
                        cmd,
                        format!(
                            "invalid value '{v}' for '{}': invalid digit found in string",
                            display(a)
                        ),
                    ));
                }
            }
            for other in &a.conflicts {
                for m in cmd.members(other) {
                    if m != *id && seen.has(&m) {
                        let o = cmd.arg(&m).expect("conflicts name table args");
                        return Err(self.refuse(
                            cmd,
                            format!(
                                "the argument '{}' cannot be used with '{}'",
                                display(a),
                                display(o)
                            ),
                        ));
                    }
                }
            }
            for need in &a.requires {
                if !cmd.members(need).iter().any(|m| seen.has(m)) {
                    return Err(self.refuse(
                        cmd,
                        format!(
                            "the following required arguments were not provided:\n  {}",
                            required_name(cmd, need)
                        ),
                    ));
                }
            }
        }
        for g in &cmd.groups {
            let hit: Vec<&String> = g.args.iter().filter(|m| seen.has(m)).collect();
            if g.required && hit.is_empty() {
                return Err(self.refuse(
                    cmd,
                    format!(
                        "the following required arguments were not provided:\n  {}",
                        required_name(cmd, &g.id)
                    ),
                ));
            }
            if !g.multiple && hit.len() > 1 {
                let a = cmd.arg(hit[1]).expect("group members are table args");
                let b = cmd.arg(hit[0]).expect("group members are table args");
                return Err(self.refuse(
                    cmd,
                    format!(
                        "the argument '{}' cannot be used with '{}'",
                        display(a),
                        display(b)
                    ),
                ));
            }
            if !hit.is_empty() {
                for need in &g.requires {
                    if !cmd.members(need).iter().any(|m| seen.has(m)) {
                        return Err(self.refuse(
                            cmd,
                            format!(
                                "the following required arguments were not provided:\n  {}",
                                required_name(cmd, need)
                            ),
                        ));
                    }
                }
                for other in &g.conflicts {
                    for m in cmd.members(other) {
                        if seen.has(&m) {
                            let o = cmd.arg(&m).expect("conflicts name table args");
                            let a = cmd.arg(hit[0]).expect("group members are table args");
                            return Err(self.refuse(
                                cmd,
                                format!(
                                    "the argument '{}' cannot be used with '{}'",
                                    display(a),
                                    display(o)
                                ),
                            ));
                        }
                    }
                }
            }
        }
        let missing: Vec<&Arg> = cmd
            .args
            .iter()
            .filter(|a| (a.required || !a.required_unless.is_empty()) && !seen.has(&a.id))
            .filter(|a| {
                a.required_unless.is_empty()
                    || !a
                        .required_unless
                        .iter()
                        .any(|u| cmd.members(u).iter().any(|m| seen.has(m)))
            })
            .collect();
        if !missing.is_empty() {
            let names: Vec<String> = missing.iter().map(|a| display(a)).collect();
            return Err(self.refuse(
                cmd,
                format!(
                    "the following required arguments were not provided:\n  {}",
                    names.join("\n  ")
                ),
            ));
        }
        if !cmd.commands.is_empty() && sub.is_none() {
            return Ok(Outcome::Missing(help(&self.path, cmd, true)));
        }
        let mut fields = Map::new();
        for a in &cmd.args {
            let given = seen.values.remove(&a.id);
            let present = given.is_some();
            let values = match given {
                Some(v) if !v.is_empty() || a.takes == Takes::Flag => v,
                _ => a.default.clone(),
            };
            let typed: Vec<Json> = values.iter().map(|v| typed(a.ty, v)).collect();
            let j = match a.takes {
                Takes::Flag => Json::Bool(present),
                Takes::One => typed.into_iter().next().unwrap_or(Json::Null),
                Takes::Many => Json::Array(typed),
            };
            fields.insert(a.id.clone(), j);
        }
        if let Some((j, name)) = sub {
            let mut variant = Map::new();
            variant.insert(name, j);
            fields.insert(SUBCOMMAND_FIELD.to_owned(), Json::Object(variant));
        }
        if fields.is_empty() {
            return Ok(Outcome::Parsed(Json::Null));
        }
        Ok(Outcome::Parsed(Json::Object(fields)))
    }
}

fn typed(ty: Ty, v: &str) -> Json {
    match ty {
        Ty::Usize | Ty::U64 | Ty::U32 => v
            .parse::<u64>()
            .map_or_else(|_| Json::String(v.to_owned()), Json::from),
        _ => Json::String(v.to_owned()),
    }
}

fn value_name(a: &Arg) -> String {
    a.value_name.clone().unwrap_or_else(|| a.id.to_uppercase())
}

fn display(a: &Arg) -> String {
    match (&a.long, a.position) {
        (Some(l), _) if a.takes == Takes::Flag => format!("--{l}"),
        (Some(l), _) => format!("--{l} <{}>", value_name(a)),
        (None, _) if a.takes == Takes::Many => format!("<{}>...", value_name(a)),
        (None, _) => format!("<{}>", value_name(a)),
    }
}

fn required_name(cmd: &Command, id: &str) -> String {
    let names: Vec<String> = cmd
        .members(id)
        .iter()
        .filter_map(|m| cmd.arg(m))
        .map(display)
        .collect();
    if names.len() > 1 {
        format!("<{}>", names.join("|"))
    } else {
        names.into_iter().next().unwrap_or_else(|| id.to_owned())
    }
}

fn version() -> String {
    format!("blue {}\n", env!("CARGO_PKG_VERSION"))
}

pub fn usage(path: &[String], cmd: &Command) -> String {
    let mut parts = vec![path.join(" ")];
    if cmd.args.iter().any(|a| a.position.is_none() && !a.hide) {
        parts.push("[OPTIONS]".into());
    }
    for a in cmd.positionals() {
        let n = value_name(a);
        let shown = match (a.required, a.takes == Takes::Many) {
            (true, true) => format!("<{n}>..."),
            (true, false) => format!("<{n}>"),
            (false, true) => format!("[{n}]..."),
            (false, false) => format!("[{n}]"),
        };
        parts.push(if a.last { format!("-- {shown}") } else { shown });
    }
    if !cmd.commands.is_empty() {
        parts.push("<COMMAND>".into());
    }
    parts.join(" ")
}

pub fn help(path: &[String], cmd: &Command, long: bool) -> String {
    let pick = |short: &Option<String>, full: &Option<String>| {
        if long {
            full.clone().or_else(|| short.clone())
        } else {
            short.clone()
        }
    };
    let mut out = String::new();
    if let Some(about) = pick(&cmd.about, &cmd.long_about) {
        out.push_str(&about);
        out.push_str("\n\n");
    }
    out.push_str(&format!("Usage: {}\n", usage(path, cmd)));
    let shown: Vec<&Command> = cmd.commands.iter().filter(|c| !c.hide).collect();
    if !shown.is_empty() {
        out.push_str("\nCommands:\n");
        let w = shown.iter().map(|c| c.name.len()).max().unwrap_or(0).max(4);
        for c in shown {
            out.push_str(&format!(
                "  {:w$}  {}\n",
                c.name,
                c.about.as_deref().unwrap_or("")
            ));
        }
        out.push_str(&format!(
            "  {:w$}  Print this message or the help of the given subcommand(s)\n",
            "help"
        ));
    }
    let positionals: Vec<&Arg> = cmd.positionals().into_iter().filter(|a| !a.hide).collect();
    if !positionals.is_empty() {
        out.push_str("\nArguments:\n");
        for a in positionals {
            entry(&mut out, &display(a), pick(&a.help, &a.long_help), a, long);
        }
    }
    out.push_str("\nOptions:\n");
    for a in cmd.args.iter().filter(|a| a.position.is_none() && !a.hide) {
        let mut spelled = a
            .short
            .as_ref()
            .map_or_else(|| "    ".to_owned(), |s| format!("-{s}, "));
        spelled.push_str(&display(a));
        entry(&mut out, &spelled, pick(&a.help, &a.long_help), a, long);
    }
    entry(
        &mut out,
        "-h, --help",
        Some("Print help".into()),
        &Arg::default(),
        false,
    );
    if path.len() == 1 {
        entry(
            &mut out,
            "-V, --version",
            Some("Print version".into()),
            &Arg::default(),
            false,
        );
    }
    out
}

fn entry(out: &mut String, spelled: &str, text: Option<String>, a: &Arg, long: bool) {
    let mut text = text.unwrap_or_default();
    if !a.default.is_empty() {
        text.push_str(&format!(" [default: {}]", a.default.join(", ")));
    }
    if a.ty == Ty::Choice && !a.choices.is_empty() {
        text.push_str(&format!(" [possible values: {}]", a.choices.join(", ")));
    }
    if long {
        out.push_str(&format!("  {spelled}\n"));
        for line in text.trim().lines() {
            out.push_str(&format!("          {line}\n"));
        }
        out.push('\n');
    } else {
        out.push_str(&format!(
            "  {spelled}  {}\n",
            text.trim().lines().next().unwrap_or("")
        ));
    }
}

fn sample(a: &Arg) -> String {
    match a.ty {
        Ty::Path => "x.b".into(),
        Ty::Usize | Ty::U64 | Ty::U32 => "3".into(),
        Ty::Choice => a.choices.last().cloned().unwrap_or_default(),
        Ty::String => "s".into(),
    }
}

fn spelled(a: &Arg) -> Vec<String> {
    let mut out = match (&a.long, &a.short) {
        (Some(l), _) => vec![format!("--{l}")],
        (None, Some(s)) => vec![format!("-{s}")],
        (None, None) => Vec::new(),
    };
    if a.takes != Takes::Flag {
        out.push(sample(a));
    }
    out
}

fn base(cmd: &Command) -> Vec<String> {
    let mut out = Vec::new();
    for a in cmd
        .args
        .iter()
        .filter(|a| a.required && a.position.is_none())
    {
        out.extend(spelled(a));
    }
    let mut tail = Vec::new();
    for a in cmd.positionals().into_iter().filter(|a| a.required) {
        if a.last {
            tail.push("--".to_owned());
        }
        tail.push(sample(a));
    }
    out.extend(tail);
    out
}

pub fn corpus(cmd: &Command, path: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
    out.push(path.clone());
    let mut help = path.clone();
    help.push("--help".into());
    out.push(help);
    if !cmd.commands.is_empty() {
        for c in &cmd.commands {
            path.push(c.name.clone());
            corpus(c, path, out);
            path.pop();
        }
        return;
    }
    let required = base(cmd);
    let mut whole = path.clone();
    whole.extend(required.clone());
    out.push(whole.clone());
    for a in &cmd.args {
        if a.position.is_some() {
            let mut v = path.clone();
            v.extend(required.clone());
            v.push(sample(a));
            out.push(v);
            continue;
        }
        let mut v = path.clone();
        v.extend(spelled(a));
        v.extend(required.clone());
        out.push(v.clone());
        v.extend(spelled(a));
        out.push(v);
        if a.takes != Takes::Flag {
            if let Some(l) = &a.long {
                let mut eq = path.clone();
                eq.push(format!("--{l}={}", sample(a)));
                eq.extend(required.clone());
                out.push(eq);
            }
            let mut bare = path.clone();
            bare.extend(required.clone());
            bare.extend(spelled(a).into_iter().take(1));
            out.push(bare);
            if a.ty != Ty::String && a.ty != Ty::Path {
                let mut bad = path.clone();
                bad.extend(spelled(a).into_iter().take(1));
                bad.push("not-a-value".into());
                bad.extend(required.clone());
                out.push(bad);
            }
        }
    }
    let mut stray = whole.clone();
    stray.push("--no-such-flag".into());
    out.push(stray);
    let mut extra = whole;
    extra.extend(["--".to_owned(), "after".to_owned(), "-x".to_owned()]);
    out.push(extra);
}

pub fn by_table(table: &Command, argv: &[String]) -> String {
    match parse(table, argv) {
        Ok(Outcome::Parsed(j)) => match serde_json::from_value::<crate::Cli>(j.clone()) {
            Ok(cli) => format!("ok {cli:?}"),
            Err(e) => format!("unreadable {e}: {j}"),
        },
        Ok(Outcome::Help(_)) => "help".into(),
        Ok(Outcome::Missing(_)) => "missing".into(),
        Ok(Outcome::Version(_)) => "version".into(),
        Err(_) => "refused".into(),
    }
}

pub const HAND: &[&[&str]] = &[
    &["--version"],
    &["-V"],
    &["help"],
    &["help", "run"],
    &["run", "x.b", "--", "a", "-b"],
    &["run", "--allow", "filesystem", "--allow", "network", "x.b"],
    &["explain", "--raises", "x.b", "--kind", "s"],
    &["nope"],
];

pub fn argvs(table: &Command) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    corpus(table, &mut Vec::new(), &mut out);
    out.extend(
        HAND.iter()
            .map(|h| h.iter().map(|s| (*s).to_owned()).collect()),
    );
    out
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
pub struct Golden {
    pub argv: Vec<String>,
    pub answer: String,
}

pub fn golden(table: &Command) -> String {
    let rows: Vec<Golden> = argvs(table)
        .into_iter()
        .map(|argv| Golden {
            answer: by_table(table, &argv),
            argv,
        })
        .collect();
    let mut out = serde_json::to_string_pretty(&rows).unwrap_or_default();
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_round_trips_through_blue() {
        assert_eq!(
            &read(&write(table())).expect("written table reads"),
            table()
        );
    }

    #[test]
    fn every_golden_argv_gets_the_answer_clap_gave() {
        let shipped: Vec<Golden> = serde_json::from_str(GOLDEN).expect("surface.golden.json reads");
        assert!(
            shipped.len() > 900,
            "the golden file holds {} argvs",
            shipped.len()
        );
        assert!(
            shipped
                .iter()
                .filter(|g| g.answer.starts_with("ok "))
                .count()
                > 300
        );
        let wrong: Vec<String> = shipped
            .iter()
            .filter_map(|g| {
                let now = by_table(table(), &g.argv);
                (now != g.answer)
                    .then(|| format!("{:?}\n  golden: {}\n  table:  {now}", g.argv, g.answer))
            })
            .collect();
        assert!(
            wrong.is_empty(),
            "{} of {} differ:\n{}",
            wrong.len(),
            shipped.len(),
            wrong.join("\n")
        );
    }

    #[test]
    fn every_command_in_the_table_reaches_a_cmd_variant() {
        fn walk(cmd: &Command, path: &mut Vec<String>, out: &mut Vec<String>) {
            if cmd.commands.is_empty() {
                if let Outcome::Parsed(j) =
                    parse(table(), path).unwrap_or(Outcome::Missing(String::new()))
                {
                    if serde_json::from_value::<crate::Cli>(j.clone()).is_err() {
                        out.push(path.join(" "));
                    }
                }
                return;
            }
            for c in &cmd.commands {
                path.push(c.name.clone());
                walk(c, path, out);
                path.pop();
            }
        }
        let mut unread = Vec::new();
        walk(table(), &mut Vec::new(), &mut unread);
        assert!(
            unread.is_empty(),
            "table commands no Cmd variant reads: {unread:?}"
        );
    }
}
