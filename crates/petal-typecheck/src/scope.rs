use std::collections::HashMap;

use petal_ast::LocalId;

use crate::Typechecker;

#[derive(Default)]
pub(super) struct Scope {
    /// The variables defined in this scope (by name).
    variables: HashMap<String, LocalId>,
}

impl Typechecker {
    pub(super) fn push_scope(&mut self) {
        self.scopes.push(Scope::default());
    }

    pub(super) fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    pub(super) fn declare_local(&mut self, name: String, local_id: LocalId) -> bool {
        if self.find_local(&name).is_some() {
            return false;
        }

        self.unwrap_scope_mut().variables.insert(name, local_id);
        true
    }

    /// Returns the [`LocalId`] for the variable with the provided name, searching all parent scopes. If no scope
    /// defines the variable, [`None`] will be returned.
    pub(super) fn find_local(&self, name: &str) -> Option<LocalId> {
        self.scopes.iter().find_map(|it| it.variables.get(name)).copied()
    }

    fn unwrap_scope_mut(&mut self) -> &mut Scope {
        self.scopes.last_mut().expect("unwrap_scope_mut")
    }
}
