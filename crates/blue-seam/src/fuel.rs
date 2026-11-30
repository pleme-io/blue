//! The seam's re-entrancy and budget primitives (`BLUE-SEAM.md` §3): the
//! seam-depth tracker and the explicit fuel counter. A runaway callee
//! cannot starve the host: every node planned, verified or marshaled
//! spends fuel, every re-entrant crossing spends depth, and both refusals
//! are typed (`too_deep`, `out_of_fuel`).

use std::cell::Cell;

use crate::fault::{BudgetRefusal, Fault};

pub const DEFAULT_MAX_DEPTH: u32 = 64;

pub const DEFAULT_FUEL: u64 = 1 << 20;

#[derive(Debug)]
pub struct SeamBudget {
    max_depth: u32,
    fuel_budget: u64,
    depth: Cell<u32>,
    fuel: Cell<u64>,
}

impl SeamBudget {
    pub fn new() -> Self {
        Self::bounded(DEFAULT_MAX_DEPTH, DEFAULT_FUEL)
    }

    pub fn bounded(max_depth: u32, fuel_budget: u64) -> Self {
        Self {
            max_depth,
            fuel_budget,
            depth: Cell::new(0),
            fuel: Cell::new(0),
        }
    }

    pub fn enter(&self) -> Result<(), Fault> {
        let depth = self.depth.get() + 1;
        if depth > self.max_depth {
            return Err(Fault::Budget(BudgetRefusal::TooDeep {
                depth,
                max_depth: self.max_depth,
            }));
        }
        self.depth.set(depth);
        Ok(())
    }

    pub fn exit(&self) {
        let depth = self.depth.get();
        self.depth.set(depth.saturating_sub(1));
    }

    pub fn depth(&self) -> u32 {
        self.depth.get()
    }

    pub fn spend(&self, units: u64) -> Result<(), Fault> {
        let spent = self.fuel.get().saturating_add(units);
        if spent > self.fuel_budget {
            return Err(Fault::Budget(BudgetRefusal::OutOfFuel {
                spent,
                budget: self.fuel_budget,
            }));
        }
        self.fuel.set(spent);
        Ok(())
    }

    pub fn spent(&self) -> u64 {
        self.fuel.get()
    }

    pub fn remaining(&self) -> u64 {
        self.fuel_budget - self.fuel.get().min(self.fuel_budget)
    }
}

impl Default for SeamBudget {
    fn default() -> Self {
        Self::new()
    }
}
