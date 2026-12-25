//! The linear-time untrusted verifier (`BLUE-SEAM.md` §4).
//!
//! One O(N) pass checks alignment, offset bounds, non-overlap,
//! acyclicity, UTF-8 and enum tags; the canonical-form check joins it for
//! signed buffers, closing the re-encoding malleability trap. The walk is
//! an ITERATIVE worklist over the type graph — the stack carries only
//! data-driven nesting (regions, map pairs), so a cyclic buffer cannot
//! drive it, a heapless zone can run it, and fuel bounds it. Every
//! refusal names its check: `oob_offset`, `bad_tag`, `overlap`,
//! `non_canonical`, `bad_alignment`, `bad_utf8`, `bad_version`.
//!
//! The trusted seam skips this pass; the untrusted seam runs it once and
//! reads are zero-copy afterwards (`read`).

use std::collections::HashSet;

use crate::fault::{Fault, Interval, NonCanonical, VerifyRefusal};
use crate::fuel::SeamBudget;
use crate::read;
use crate::schema::{Catalogue, Schema, SHIPPING};
use crate::ty::{
    align_up, payload_align, SeamType, ENUM_ALIGN, LEN_WIDTH, NODE_HEADER, NODE_SIZE,
    NODE_SLOT_ALIGN, TAG_BOOL, TAG_BYTES, TAG_FLOAT, TAG_INT, TAG_KEYWORD, TAG_LIST, TAG_MAP,
    TAG_NIL, TAG_STR, TAG_SYMBOL,
};
use crate::write::{reach_width, Layout, NodeOut};

const BASE_ALIGN: u64 = 16;

static VALUE_TY: SeamType = SeamType::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verified {
    pub layout: Layout,
    pub root: u64,
}

pub fn base_alignment(base: usize) -> Result<(), Fault> {
    if !(base as u64).is_multiple_of(BASE_ALIGN) {
        return Err(Fault::Verify(VerifyRefusal::BadAlignment {
            at: 0,
            align: BASE_ALIGN,
        }));
    }
    Ok(())
}

pub fn verify(buf: &[u8], ty: &SeamType, budget: &mut SeamBudget) -> Result<Verified, Fault> {
    verify_in(buf, ty, budget, &SHIPPING)
}

pub fn verify_in(
    buf: &[u8],
    ty: &SeamType,
    budget: &mut SeamBudget,
    catalogue: &Catalogue,
) -> Result<Verified, Fault> {
    ty.validate()?;
    budget.enter()?;
    let result = walk_in(buf, ty, budget, catalogue);
    budget.exit();
    result
}

pub fn verify_signed(
    buf: &[u8],
    ty: &SeamType,
    budget: &mut SeamBudget,
) -> Result<Verified, Fault> {
    verify_signed_in(buf, ty, budget, &SHIPPING)
}

pub fn verify_signed_in(
    buf: &[u8],
    ty: &SeamType,
    budget: &mut SeamBudget,
    catalogue: &Catalogue,
) -> Result<Verified, Fault> {
    let verified = verify_in(buf, ty, budget, catalogue)?;
    let value = read::to_value_in(buf, ty, &verified, catalogue)?;
    let schema = schema_of(buf, catalogue)?;
    let (re_emitted, _) = crate::write::to_flat_in(ty, &value, budget, schema)?;
    if re_emitted.as_slice() != buf {
        return Err(Fault::Verify(VerifyRefusal::NonCanonical {
            at: 0,
            why: NonCanonical::TrailingGarbage {
                expected_end: re_emitted.len() as u64,
                end: buf.len() as u64,
            },
        }));
    }
    Ok(verified)
}

/// The schema a buffer's version byte names in `catalogue`, or
/// `bad_version` when the catalogue does not hold it.
pub fn schema_of(buf: &[u8], catalogue: &Catalogue) -> Result<&'static Schema, Fault> {
    let tag = buf.first().copied().unwrap_or(0);
    catalogue
        .schema(tag)
        .ok_or(Fault::Verify(VerifyRefusal::BadVersion { tag }))
}

pub fn walk(buf: &[u8], ty: &SeamType, budget: &mut SeamBudget) -> Result<Verified, Fault> {
    walk_in(buf, ty, budget, &SHIPPING)
}

pub fn walk_in(
    buf: &[u8],
    ty: &SeamType,
    budget: &mut SeamBudget,
    catalogue: &Catalogue,
) -> Result<Verified, Fault> {
    let schema = schema_of(buf, catalogue)?;
    let mut w = Walk {
        schema,
        buf,
        nodes: Vec::new(),
        intervals: Vec::new(),
        visited: HashSet::new(),
        budget,
        work: Vec::new(),
    };
    let root = align_up(1, ty.align()?.max(1));
    w.check_zero(1, root)?;
    let root_end = match ty.scalar() {
        Some(s) => {
            w.require(root, s.size())?;
            root + s.size()
        }
        None => match ty {
            SeamType::Struct(_) | SeamType::FixedArray { .. } | SeamType::Enum(_) => {
                w.layout_cursor(ty, root)?
            }
            _ => w.node_and_cascade(ty, root)?,
        },
    };
    for (interval, _) in &w.intervals {
        if interval.start < root_end {
            return Err(Fault::Verify(VerifyRefusal::Overlap {
                a: interval.clone(),
                b: Interval {
                    start: 0,
                    end: root_end,
                },
            }));
        }
    }
    w.sweep()?;
    let max_end = w
        .intervals
        .iter()
        .map(|(i, _)| i.end)
        .max()
        .unwrap_or(root_end)
        .max(root_end);
    if max_end != w.buf.len() as u64 {
        return Err(Fault::Verify(VerifyRefusal::NonCanonical {
            at: max_end,
            why: NonCanonical::TrailingGarbage {
                expected_end: max_end,
                end: w.buf.len() as u64,
            },
        }));
    }
    let mut nodes = w.nodes;
    nodes.sort_by_key(|n| n.slot_pos);
    Ok(Verified {
        layout: Layout {
            total: w.buf.len() as u64,
            root,
            nodes,
        },
        root,
    })
}

struct Walk<'t, 'b> {
    schema: &'static Schema,
    buf: &'b [u8],
    nodes: Vec<NodeOut>,
    intervals: Vec<(Interval, usize)>,
    visited: HashSet<u64>,
    budget: &'b mut SeamBudget,
    work: Vec<(u64, &'t SeamType)>,
}

impl<'t, 'b> Walk<'t, 'b> {
    fn spend(&self) -> Result<(), Fault> {
        self.budget.spend(1)
    }

    fn require(&self, at: u64, size: u64) -> Result<(), Fault> {
        if at.saturating_add(size) > self.buf.len() as u64 {
            return Err(Fault::Verify(VerifyRefusal::OobOffset {
                at,
                rel: size as i64,
                end: self.buf.len() as u64,
            }));
        }
        Ok(())
    }

    fn check_zero(&self, at: u64, end: u64) -> Result<(), Fault> {
        for i in at..end.min(self.buf.len() as u64) {
            if self.buf[i as usize] != 0 {
                return Err(Fault::Verify(VerifyRefusal::NonCanonical {
                    at: i,
                    why: NonCanonical::NonzeroPadding,
                }));
            }
        }
        Ok(())
    }

    fn check_align(&self, at: u64, align: u64) -> Result<(), Fault> {
        if align > 1 && !at.is_multiple_of(align) {
            return Err(Fault::Verify(VerifyRefusal::BadAlignment { at, align }));
        }
        Ok(())
    }

    fn read_rel(&self, pos: u64) -> Result<i64, Fault> {
        let at = (pos + NODE_HEADER) as usize;
        Ok(i32::from_le_bytes([
            self.buf[at],
            self.buf[at + 1],
            self.buf[at + 2],
            self.buf[at + 3],
        ]) as i64)
    }

    fn read_len(&self, pos: u64) -> Result<u32, Fault> {
        let at = (pos + NODE_HEADER + LEN_WIDTH) as usize;
        Ok(u32::from_le_bytes([
            self.buf[at],
            self.buf[at + 1],
            self.buf[at + 2],
            self.buf[at + 3],
        ]))
    }

    fn struct_cursor(&self, ty: &SeamType, base: u64) -> Result<u64, Fault> {
        let SeamType::Struct(fields) = ty else {
            return Err(mismatch(ty));
        };
        self.spend()?;
        let mut cur = base;
        for f in fields {
            cur = self.field_cursor(&f.ty, cur)?;
        }
        Ok(cur)
    }

    fn field_cursor(&self, ty: &SeamType, cur: u64) -> Result<u64, Fault> {
        match ty.scalar() {
            Some(s) => {
                let at = align_up(cur, s.align());
                self.require(at, s.size())?;
                Ok(at + s.size())
            }
            None => match ty {
                SeamType::Struct(_) => {
                    let base = align_up(cur, ty.align()?.max(1));
                    self.struct_cursor(ty, base)
                }
                SeamType::FixedArray { .. } => {
                    let base = align_up(cur, ty.align()?.max(1));
                    self.array_cursor(ty, base)
                }
                SeamType::Enum(_) => {
                    let base = align_up(cur, ENUM_ALIGN);
                    self.enum_cursor(ty, base)
                }
                _ if ty.is_variable_node() => {
                    let base = align_up(cur, NODE_SLOT_ALIGN);
                    self.require(base, NODE_SIZE)?;
                    Ok(base + NODE_SIZE)
                }
                _ => Err(mismatch(ty)),
            },
        }
    }

    fn array_cursor(&self, ty: &SeamType, base: u64) -> Result<u64, Fault> {
        let SeamType::FixedArray { elem, len } = ty else {
            return Err(mismatch(ty));
        };
        let stride = elem.fixed_size().ok_or_else(|| mismatch(elem))?;
        let total = stride.saturating_mul(*len as u64);
        self.require(base, total)?;
        Ok(base + total)
    }

    fn enum_cursor(&self, ty: &SeamType, base: u64) -> Result<u64, Fault> {
        let SeamType::Enum(variants) = ty else {
            return Err(mismatch(ty));
        };
        self.spend()?;
        self.require(base, 1)?;
        let tag = self.buf[base as usize] as u64;
        if tag as usize >= variants.len() {
            return Err(Fault::Verify(VerifyRefusal::BadTag {
                at: base,
                tag,
                expected: format!("0..={}", variants.len() - 1),
            }));
        }
        let payload = &variants[tag as usize].ty;
        let pa = payload_align(payload)?;
        let pat = align_up(base + 1, pa.max(1));
        match payload.scalar() {
            Some(s) => {
                self.require(pat, s.size())?;
                Ok(pat + s.size())
            }
            None => {
                let SeamType::Struct(fields) = payload else {
                    return Err(mismatch(payload));
                };
                let mut cur = pat;
                for f in fields {
                    let s = f.ty.scalar().ok_or_else(|| mismatch(&f.ty))?;
                    let at = align_up(cur, s.align());
                    self.require(at, s.size())?;
                    cur = at + s.size();
                }
                Ok(cur)
            }
        }
    }

    fn layout_cursor(&mut self, ty: &'t SeamType, base: u64) -> Result<u64, Fault> {
        let end = match ty {
            SeamType::Struct(_) => self.struct_cursor(ty, base)?,
            SeamType::FixedArray { .. } => self.array_cursor(ty, base)?,
            SeamType::Enum(_) => self.enum_cursor(ty, base)?,
            _ => return Err(mismatch(ty)),
        };
        self.push_region_work(ty, base)?;
        while let Some((pos, node_ty)) = self.work.pop() {
            self.node_and_cascade(node_ty, pos)?;
        }
        Ok(end)
    }

    fn push_region_work(&mut self, ty: &'t SeamType, base: u64) -> Result<(), Fault> {
        match ty {
            SeamType::Struct(fields) => {
                let mut cur = base;
                for f in fields {
                    let fty = &f.ty;
                    match fty.scalar() {
                        Some(s) => cur = align_up(cur, s.align()) + s.size(),
                        None => match fty {
                            SeamType::Struct(_) => {
                                let child = align_up(cur, fty.align()?.max(1));
                                cur = self.field_cursor(fty, cur)?;
                                self.push_region_work(fty, child)?;
                            }
                            SeamType::FixedArray { elem, len } => {
                                let stride = elem.fixed_size().ok_or_else(|| mismatch(elem))?;
                                let child = align_up(cur, fty.align()?.max(1));
                                cur = self.array_cursor(fty, cur)?;
                                if elem.is_variable_node() || matches!(&**elem, SeamType::Struct(_))
                                {
                                    for k in 0..*len as u64 {
                                        let at = child + k * stride;
                                        if elem.is_variable_node() {
                                            self.work.push((align_up(at, NODE_SLOT_ALIGN), elem));
                                        } else {
                                            self.push_region_work(elem, at)?;
                                        }
                                    }
                                }
                            }
                            SeamType::Enum(_) => {
                                cur = self.enum_cursor(fty, align_up(cur, ENUM_ALIGN))?
                            }
                            _ if fty.is_variable_node() => {
                                cur = self.field_cursor(fty, cur)?;
                                self.work
                                    .push((align_up(cur - NODE_SIZE, NODE_SLOT_ALIGN), fty));
                            }
                            _ => return Err(mismatch(fty)),
                        },
                    }
                }
                Ok(())
            }
            SeamType::FixedArray { elem, len } => {
                let stride = elem.fixed_size().ok_or_else(|| mismatch(elem))?;
                for k in 0..*len as u64 {
                    let at = base + k * stride;
                    if elem.is_variable_node() {
                        self.work.push((align_up(at, NODE_SLOT_ALIGN), elem));
                    } else if matches!(&**elem, SeamType::Struct(_)) {
                        self.push_region_work(elem, at)?;
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn node_and_cascade(&mut self, ty: &'t SeamType, pos: u64) -> Result<u64, Fault> {
        let end = self.node(ty, pos)?;
        while let Some((at, node_ty)) = self.work.pop() {
            self.node(node_ty, at)?;
        }
        Ok(end)
    }

    fn node(&mut self, ty: &'t SeamType, pos: u64) -> Result<u64, Fault> {
        self.spend()?;
        self.require(pos, NODE_SIZE)?;
        self.check_align(pos, NODE_SLOT_ALIGN)?;
        if !self.visited.insert(pos) {
            return Err(Fault::Verify(VerifyRefusal::NonCanonical {
                at: pos,
                why: NonCanonical::Cyclic,
            }));
        }
        self.check_zero(pos + 1, pos + NODE_HEADER)?;
        let raw = self.buf[pos as usize];
        let tag = self
            .schema
            .layout_of(raw)
            .ok_or_else(|| {
                Fault::Verify(VerifyRefusal::BadTag {
                    at: pos,
                    tag: raw as u64,
                    expected: self.schema.readable(),
                })
            })?
            .code();
        match ty {
            SeamType::Str => self.expect_tag(pos, tag, TAG_STR)?,
            SeamType::Bytes => self.expect_tag(pos, tag, TAG_BYTES)?,
            SeamType::Keyword => self.expect_tag(pos, tag, TAG_KEYWORD)?,
            SeamType::Symbol => self.expect_tag(pos, tag, TAG_SYMBOL)?,
            SeamType::List(_) => self.expect_tag(pos, tag, TAG_LIST)?,
            SeamType::Value => {
                if tag > TAG_MAP {
                    return Err(Fault::Verify(VerifyRefusal::BadTag {
                        at: pos,
                        tag: tag as u64,
                        expected: format!("0..={TAG_MAP}"),
                    }));
                }
            }
            _ => return Err(mismatch(ty)),
        }
        let slot_rel_at = pos + NODE_HEADER;
        match tag {
            TAG_NIL | TAG_BOOL | TAG_INT | TAG_FLOAT => {
                if tag == TAG_BOOL && self.buf[slot_rel_at as usize] > 1 {
                    return Err(Fault::Verify(VerifyRefusal::BadTag {
                        at: slot_rel_at,
                        tag: self.buf[slot_rel_at as usize] as u64,
                        expected: "0..=1".to_string(),
                    }));
                }
                match tag {
                    TAG_NIL => self.check_zero(slot_rel_at, pos + NODE_SIZE)?,
                    TAG_BOOL => self.check_zero(slot_rel_at + 1, pos + NODE_SIZE)?,
                    _ => {}
                }
                self.nodes.push(NodeOut {
                    slot_pos: pos,
                    tag,
                    width: 4,
                    rel: 0,
                    target: 0,
                    len: 0,
                });
                return Ok(pos + NODE_SIZE);
            }
            _ => {}
        }
        let rel = self.read_rel(pos)?;
        let len = self.read_len(pos)?;
        let node = self.nodes.len();
        self.nodes.push(NodeOut {
            slot_pos: pos,
            tag,
            width: reach_width(rel).unwrap_or(4),
            rel,
            target: 0,
            len,
        });
        if rel == 0 {
            return Err(Fault::Verify(VerifyRefusal::NonCanonical {
                at: pos,
                why: NonCanonical::ZeroOffset,
            }));
        }
        if rel < 0 {
            return Err(Fault::Verify(VerifyRefusal::OobOffset {
                at: slot_rel_at,
                rel,
                end: self.buf.len() as u64,
            }));
        }
        let target = match slot_rel_at.checked_add(rel as u64) {
            Some(t) if t <= self.buf.len() as u64 => t,
            _ => {
                return Err(Fault::Verify(VerifyRefusal::OobOffset {
                    at: slot_rel_at,
                    rel,
                    end: self.buf.len() as u64,
                }))
            }
        };
        match tag {
            TAG_STR | TAG_BYTES | TAG_KEYWORD | TAG_SYMBOL => {
                let end = target.saturating_add(len as u64);
                if end > self.buf.len() as u64 {
                    return Err(Fault::Verify(VerifyRefusal::OobOffset {
                        at: slot_rel_at,
                        rel,
                        end: self.buf.len() as u64,
                    }));
                }
                if tag != TAG_BYTES {
                    let slice = &self.buf[target as usize..end as usize];
                    if std::str::from_utf8(slice).is_err() {
                        return Err(Fault::Verify(VerifyRefusal::BadUtf8 { at: target }));
                    }
                }
                self.nodes[node].target = target;
                self.intervals.push((Interval { start: target, end }, node));
                Ok(pos + NODE_SIZE)
            }
            TAG_LIST => {
                let elem: &'t SeamType = match ty {
                    SeamType::List(e) => e,
                    _ => &VALUE_TY,
                };
                let stride = if let Some(s) = elem.scalar() {
                    s.size()
                } else if elem.is_variable_node() {
                    NODE_SIZE
                } else if matches!(elem, SeamType::Struct(_)) {
                    elem.fixed_size().ok_or_else(|| mismatch(elem))?
                } else {
                    return Err(mismatch(elem));
                };
                self.check_align(target, NODE_SLOT_ALIGN)?;
                let region = target.saturating_add(stride.saturating_mul(len as u64));
                if region > self.buf.len() as u64 {
                    return Err(Fault::Verify(VerifyRefusal::OobOffset {
                        at: slot_rel_at,
                        rel,
                        end: self.buf.len() as u64,
                    }));
                }
                self.nodes[node].target = target;
                self.intervals.push((
                    Interval {
                        start: target,
                        end: region,
                    },
                    node,
                ));
                for k in 0..len as u64 {
                    let at = target + k * stride;
                    if elem.is_variable_node() {
                        self.work.push((align_up(at, NODE_SLOT_ALIGN), elem));
                    } else if matches!(elem, SeamType::Struct(_)) {
                        let _ = self.struct_cursor(elem, at)?;
                        self.push_region_work(elem, at)?;
                    } else if let Some(s) = elem.scalar() {
                        self.check_align(at, s.align())?;
                    }
                }
                Ok(pos + NODE_SIZE)
            }
            TAG_MAP => {
                self.check_align(target, NODE_SLOT_ALIGN)?;
                let region = target.saturating_add((2 * NODE_SIZE).saturating_mul(len as u64));
                if region > self.buf.len() as u64 {
                    return Err(Fault::Verify(VerifyRefusal::OobOffset {
                        at: slot_rel_at,
                        rel,
                        end: self.buf.len() as u64,
                    }));
                }
                self.nodes[node].target = target;
                self.intervals.push((
                    Interval {
                        start: target,
                        end: region,
                    },
                    node,
                ));
                for k in 0..len as u64 {
                    let at = target + k * 2 * NODE_SIZE;
                    self.work.push((align_up(at, NODE_SLOT_ALIGN), &VALUE_TY));
                    self.work
                        .push((align_up(at + NODE_SIZE, NODE_SLOT_ALIGN), &VALUE_TY));
                }
                Ok(pos + NODE_SIZE)
            }
            _ => Err(Fault::Verify(VerifyRefusal::BadTag {
                at: pos,
                tag: tag as u64,
                expected: format!("0..={TAG_MAP}"),
            })),
        }
    }

    fn expect_tag(&self, pos: u64, tag: u8, expected: u8) -> Result<(), Fault> {
        if tag != expected {
            return Err(Fault::Verify(VerifyRefusal::BadTag {
                at: pos,
                tag: tag as u64,
                expected: format!("{expected}"),
            }));
        }
        Ok(())
    }

    fn sweep(&self) -> Result<(), Fault> {
        let mut sorted: Vec<&(Interval, usize)> = self
            .intervals
            .iter()
            .filter(|(i, _)| i.end > i.start)
            .collect();
        sorted.sort_by_key(|(i, _)| (i.start, i.end));
        for pair in sorted.windows(2) {
            let (a, _) = pair[0];
            let (b, _) = pair[1];
            if b.start < a.end {
                return Err(Fault::Verify(VerifyRefusal::Overlap {
                    a: a.clone(),
                    b: b.clone(),
                }));
            }
        }
        Ok(())
    }
}

fn mismatch(ty: &SeamType) -> Fault {
    Fault::Marshal(crate::fault::MarshalRefusal::TypeMismatch {
        expected: ty.to_string(),
        found: "buffer".to_string(),
    })
}
