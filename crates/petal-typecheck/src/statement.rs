use petal_ast::{Statement, StatementKind};

use crate::{Typechecker, expression::Context};

impl Typechecker {
    /// Checks the types involved in the provided statement.
    pub(super) fn check_statement(&mut self, statement: &Statement) {
        match &statement.kind {
            StatementKind::Return(value) => {
                let signature = self
                    .signature
                    .clone() // fixme(clone): hate this
                    .expect("return statement outside of function definition");

                let Some(value) = value else {
                    if !self.types_match(signature.return_type, self.result.types.void()) {
                        self.error(
                            statement.span,
                            format!(
                                "cannot return void from function returning '{}'",
                                self.ty(signature.return_type),
                            ),
                        );
                    }

                    return;
                };

                self.check_expression(value, signature.return_type, Context::ReturnValue);
            }

            StatementKind::VariableDeclaration(variable_declaration) => {
                // the type of the value must match the variable's type
                let variable_type = self.resolve(&variable_declaration.r#type);
                self.check_expression(&variable_declaration.value, variable_type, Context::VariableValue);

                let scope = self.scope.as_mut().expect("variable declaration outside of a scope?");
                scope.declare_variable(variable_declaration.name.clone(), variable_declaration.local_id);

                self.result
                    .set_local_type_id(variable_declaration.local_id, variable_type);
            }
        }
    }
}
