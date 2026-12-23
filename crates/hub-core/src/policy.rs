use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Decision {
    Allow,
    Deny,
    NeedsApproval,
}

/// Per-action rules. An action without a rule needs approval.
#[derive(Debug, Clone, Default)]
pub struct PolicyGate {
    rules: HashMap<String, Decision>,
}

impl PolicyGate {
    pub fn new() -> Self {
        Self::default()
    }

    /// A `Deny` rule is final: later calls cannot loosen it.
    pub fn set(&mut self, action: &str, decision: Decision) {
        if self.rules.get(action) != Some(&Decision::Deny) {
            self.rules.insert(action.into(), decision);
        }
    }

    pub fn check(&self, action: &str) -> Decision {
        self.rules
            .get(action)
            .copied()
            .unwrap_or(Decision::NeedsApproval)
    }
}
