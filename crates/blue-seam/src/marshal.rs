//! The B0 boundary marshalers: Sexp↔SeamBuf in both directions
//! (`BLUE-SEAM.md` §5, B0 row) and the corpus wire codec.
//!
//! At the B0/B1 boundary blue's value heap (`tatara_lisp_eval::Value` —
//! the runtime face of a Sexp) marshals once into a seam buffer and
//! unmarshals once out; the canonical preorder emission makes the
//! round-trip byte-stable, which is what S1 locks over the corpus. The
//! wire codec is the corpus's lossless textual transport for values a
//! plain JSON column would flatten (keyword vs string vs symbol); it is
//! the harness's crate, not the ABI's.
//!
//! The `OwnedSeamBuf` a hosted zone holds as its opaque byte-backed
//! variant lives in [`crate::ownership`]; the runtime-variant integration
//! itself is Phase 5 wiring.

use serde_json::Value as Json;

use tatara_lisp_eval::value::MapKey;
use tatara_lisp_eval::Value;

use crate::fault::{Fault, MarshalRefusal};
use crate::fuel::SeamBudget;
use crate::ty::SeamType;
use crate::verify::{verify, Verified};
use crate::write::{to_flat, Layout};

pub fn sexp_to_flat(
    ty: &SeamType,
    value: &Value,
    budget: &mut SeamBudget,
) -> Result<(Vec<u8>, Layout), Fault> {
    to_flat(ty, value, budget)
}

pub fn flat_to_sexp(buf: &[u8], verified: &Verified) -> Result<Value, Fault> {
    crate::read::to_value(buf, verified)
}

pub fn verify_flat(buf: &[u8], ty: &SeamType, budget: &mut SeamBudget) -> Result<Verified, Fault> {
    verify(buf, ty, budget)
}

pub fn wire_to_value(wire: &Json) -> Result<Value, Fault> {
    let obj = wire.as_object().ok_or_else(|| wire_fault(wire))?;
    let t = obj
        .get("$t")
        .and_then(|v| v.as_str())
        .ok_or_else(|| wire_fault(wire))?;
    Ok(match t {
        "nil" => Value::Nil,
        "bool" => Value::Bool(req_bool(obj, wire)?),
        "int" => Value::Int(req_i64(obj, wire)?),
        "float" => Value::Float(req_f64(obj, wire)?),
        "str" => Value::Str(string_of(req_str(obj, wire)?)),
        "sym" => Value::Symbol(string_of(req_str(obj, wire)?)),
        "kw" => Value::Keyword(string_of(req_str(obj, wire)?)),
        "list" => {
            let items = req_array(obj, wire)?;
            let mut vs = Vec::with_capacity(items.len());
            for item in items {
                vs.push(wire_to_value(item)?);
            }
            Value::list(vs)
        }
        "map" => {
            let entries = req_array(obj, wire)?;
            let mut pairs = Vec::with_capacity(entries.len());
            for e in entries {
                let pair = e.as_array().ok_or_else(|| wire_fault(e))?;
                if pair.len() != 2 {
                    return Err(wire_fault(e));
                }
                let k = wire_to_value(&pair[0])?;
                let v = wire_to_value(&pair[1])?;
                let mk = MapKey::from_value(&k).ok_or_else(|| {
                    Fault::Marshal(MarshalRefusal::UnhashableKey {
                        found: format!("{k:?}"),
                    })
                })?;
                pairs.push((mk, v));
            }
            Value::map(pairs)
        }
        _ => return Err(wire_fault(wire)),
    })
}

fn wire_fault(wire: &Json) -> Fault {
    Fault::Marshal(MarshalRefusal::TypeMismatch {
        expected: "wire value".to_string(),
        found: wire.to_string(),
    })
}

fn string_of(s: &str) -> std::sync::Arc<str> {
    std::sync::Arc::from(s.to_string())
}

fn req_obj<'a>(v: &'a Json, _outer: &Json) -> Result<&'a serde_json::Map<String, Json>, Fault> {
    v.as_object().ok_or_else(|| wire_fault(v))
}

fn req_str<'a>(obj: &'a serde_json::Map<String, Json>, outer: &Json) -> Result<&'a str, Fault> {
    obj.get("v")
        .and_then(|v| v.as_str())
        .ok_or_else(|| wire_fault(outer))
}

fn req_bool(obj: &serde_json::Map<String, Json>, outer: &Json) -> Result<bool, Fault> {
    obj.get("v")
        .and_then(|v| v.as_bool())
        .ok_or_else(|| wire_fault(outer))
}

fn req_i64(obj: &serde_json::Map<String, Json>, outer: &Json) -> Result<i64, Fault> {
    obj.get("v")
        .and_then(|v| v.as_i64())
        .ok_or_else(|| wire_fault(outer))
}

fn req_f64(obj: &serde_json::Map<String, Json>, outer: &Json) -> Result<f64, Fault> {
    obj.get("v")
        .and_then(|v| v.as_f64())
        .ok_or_else(|| wire_fault(outer))
}

fn req_array<'a>(obj: &'a serde_json::Map<String, Json>, outer: &Json) -> Result<&'a Vec<Json>, Fault> {
    obj.get("e")
        .and_then(|v| v.as_array())
        .ok_or_else(|| wire_fault(outer))
}
