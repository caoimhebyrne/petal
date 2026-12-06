use petal_ast::{ExpressionKind, Statement, StatementKind};

use crate::{Typechecker, expression::Context};

impl Typechecker {
    /// Checks the types involved in the provided statement.
    pub(super) fn check_statement(&mut self, statement: &Statement) {
        match &statement.kind {
            StatementKind::Assignment(assignment) => {
                if !matches!(assignment.target.kind, ExpressionKind::IdentifierReference(_)) {
                    self.error(assignment.target.span, "cannot assign to this expression");
                    self.infer_expression(&assignment.value, None);
                    return;
                }

                let target_type = self.infer_expression(&assignment.target, None);
                self.check_expression(&assignment.value, target_type, Context::VariableValue);
            }

            StatementKind::Return(value) => {
                let return_type = self.return_type.expect("return outside of function body?");
                match value {
                    Some(value) => {
                        self.check_expression(value, return_type, Context::ReturnValue);
                    }

                    None => {
                        if !self.types_match(return_type, self.result.types.void()) {
                            self.error(
                                statement.span,
                                format!("cannot return void from function returning '{}'", self.ty(return_type)),
                            );
                        }
                    }
                }
            }

            StatementKind::VariableDeclaration(variable_declaration) => {
                // the type of the value must match the variable's type
                let variable_type = self.resolve(&variable_declaration.r#type);
                self.check_expression(&variable_declaration.value, variable_type, Context::VariableValue);
                self.declare_local(variable_declaration.name.clone(), variable_declaration.local_id);

                self.result
                    .local_types
                    .insert(variable_declaration.local_id, variable_type);
            }

            StatementKind::Expression(expression) => {
                self.infer_expression(expression, None);
            }

            StatementKind::If(r#if) => {
                self.check_expression(&r#if.condition, self.result.types.boolean(), Context::Condition);

                self.check_block(&r#if.then_block, None);

                if let Some(else_block) = &r#if.else_block {
                    self.check_block(else_block, None);
                }
            }

            StatementKind::While(r#while) => {
                self.check_expression(&r#while.condition, self.result.types.boolean(), Context::Condition);
                self.check_block(&r#while.block, None);
            }
        }
    }
}
