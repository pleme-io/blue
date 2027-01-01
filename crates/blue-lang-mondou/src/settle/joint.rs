//! The proof of several faults together: each hides the tests from the
//! others, so no fix of one alone can show that it is right.

use std::collections::BTreeSet;

use blue_lang_check::{fixes, Diagnostic, Fix};
use blue_lang_runtime::pipeline::Checked;

use super::{choice_id, hides, refused, Applied, Before, Copy, Proof, Ran, Site, Trial};

/// The combinations one pass tries at most. With more of them nothing is
/// proved, since a proof has to rule out every one.
const COMBINED: usize = 64;

/// A finding that refuses the file, and the fixes of it that check on a copy.
pub(super) struct Open<'a> {
    id: &'a str,
    finding: &'a Diagnostic,
    ways: Vec<(Fix, bool)>,
}

impl<'a> Open<'a> {
    /// `None` when the finding hides no test.
    pub(super) fn of(
        id: &'a str,
        finding: &'a Diagnostic,
        trials: &[Trial],
        allowed: &dyn Fn(usize) -> bool,
    ) -> Option<Self> {
        hides(finding.code).then(|| Open {
            id,
            finding,
            ways: trials
                .iter()
                .enumerate()
                .filter(|(_, t)| t.copy.is_ok())
                .map(|(n, t)| (t.fix.clone(), allowed(n)))
                .collect(),
        })
    }

    /// Two places with one fault, such as a name misspelled twice, take one
    /// choice.
    fn asks_as(&self, other: &Open<'_>) -> bool {
        let say = |o: &Open<'_>| -> Vec<String> {
            o.ways.iter().map(|(f, _)| f.message.clone()).collect()
        };
        self.finding.code == other.finding.code
            && self.finding.message == other.finding.message
            && say(self) == say(other)
    }
}

/// What the tests say of one combination that checks.
struct Tried {
    picks: Vec<usize>,
    text: String,
    ran: Ran,
}

impl Site<'_> {
    /// The one combination of fixes the tests pass with, when every other one
    /// fails and each fix in it is needed: some test fails with any other fix
    /// in its place, and with none. The text with them, and the copies tried.
    pub(super) fn jointly(
        &self,
        before: &Before<'_>,
        open: &[Open<'_>],
        spare: usize,
    ) -> (Option<(String, Vec<Applied>)>, usize) {
        let mut tried = 0;
        let found = self.combined(before, open, spare, &mut tried);
        (found, tried)
    }

    fn combined(
        &self,
        before: &Before<'_>,
        open: &[Open<'_>],
        spare: usize,
        tried: &mut usize,
    ) -> Option<(String, Vec<Applied>)> {
        let tests = self.tests?;
        before.checked.filter(|c| refused(c))?;
        if open.len() < 2 || open.iter().any(|o| o.ways.is_empty()) {
            return None;
        }
        let mut groups: Vec<Vec<&Open<'_>>> = Vec::new();
        for o in open {
            match groups.iter_mut().find(|g| g[0].asks_as(o)) {
                Some(g) => g.push(o),
                None => groups.push(vec![o]),
            }
        }
        let all = groups
            .iter()
            .try_fold(1usize, |n, g| n.checked_mul(g[0].ways.len()))?;
        if all > COMBINED || all + groups.len() > spare {
            return None;
        }
        let mut ran: Vec<Tried> = Vec::new();
        for nth in 0..all {
            let mut rest = nth;
            let picks: Vec<usize> = groups
                .iter()
                .map(|g| {
                    let n = rest % g[0].ways.len();
                    rest /= g[0].ways.len();
                    n
                })
                .collect();
            *tried += 1;
            let Some(copy) = self.joined(before, &groups, &picks, None) else {
                continue;
            };
            if refused(&copy.checked) {
                continue;
            }
            ran.push(Tried {
                picks,
                text: copy.text,
                ran: tests(&copy.checked, self.limits.steps),
            });
        }
        let mut green = ran.iter().filter(|t| t.ran.failed.is_empty());
        let (Some(one), None) = (green.next(), green.next()) else {
            return None;
        };
        let mut applied = Vec::new();
        for (at, group) in groups.iter().enumerate() {
            *tried += 1;
            let without = self.joined(before, &groups, &one.picks, Some(at))?;
            let without = tests(&without.checked, self.limits.steps);
            let others = ran.iter().filter(|t| {
                let apart = |i: usize| t.picks[i] != one.picks[i];
                apart(at) && (0..groups.len()).all(|i| i == at || !apart(i))
            });
            let needed = told_by(&one.ran, others.map(|t| &t.ran).chain([&without]));
            if needed.is_empty() {
                return None;
            }
            for o in group {
                let (fix, allowed) = &o.ways[one.picks[at]];
                if !allowed {
                    return None;
                }
                applied.push(Applied {
                    id: choice_id(o.id, o.finding, fix),
                    code: o.finding.code,
                    span: o.finding.span,
                    message: fix.message.clone(),
                    proof: Proof::Told(needed.iter().cloned().collect()),
                    why: None,
                });
            }
        }
        applied.sort_by_key(|a| (a.span.start, a.span.end, a.code));
        Some((one.text.clone(), applied))
    }

    /// The copy with the fix picked for every group but `without`, when no
    /// finding is new in it.
    fn joined(
        &self,
        before: &Before<'_>,
        groups: &[Vec<&Open<'_>>],
        picks: &[usize],
        without: Option<usize>,
    ) -> Option<Copy> {
        let taken: Vec<&Fix> = groups
            .iter()
            .zip(picks)
            .enumerate()
            .filter(|(i, _)| Some(*i) != without)
            .flat_map(|(_, (g, n))| g.iter().map(|o| &o.ways[*n].0))
            .collect();
        let text = fixes::apply_each(before.text, &taken).ok()?;
        let copy = self.copy(&text).ok()?;
        let was = |k| before.counts.get(k).copied().unwrap_or(0);
        let clean = copy.counts.iter().all(|(k, n)| *n <= was(k));
        (clean && self.rules_hold(before, &copy.checked)).then_some(copy)
    }

    fn rules_hold(&self, before: &Before<'_>, checked: &Checked) -> bool {
        (self.rules)(checked) <= before.rules
    }
}

/// The tests that pass in `one` and fail in each of `others`.
fn told_by<'r>(one: &Ran, others: impl Iterator<Item = &'r Ran>) -> BTreeSet<String> {
    others.fold(one.passed.clone(), |kept, o| {
        kept.into_iter().filter(|t| o.failed.contains(t)).collect()
    })
}
