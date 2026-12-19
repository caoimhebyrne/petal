use petal_ast::{ExpressionKind, Statement, StatementKind};

use crate::{Local, Typechecker, expression::Context};

impl Typechecker {
    /// Checks the types involved in the provided statement.
    pub(super) fn check_statement(&mut self, statement: &Statement) {
        match &statement.kind {
            StatementKind::Assignment(assignment) => {
                // fixme: this is soooooooooo messy
                //
                // once we add field access and assignment via that, we should have `get_expression_assignment_target`
                // which will return an error if the expression does not support being an assignment target
                let ExpressionKind::IdentifierReference(local_name) = &assignment.target.kind else {
                    self.error(assignment.target.span, "cannot assign to this expression");
                    self.infer_expression(&assignment.value, None);
                    return;
                };

                let Some(local_id) = self.find_local(local_name) else {
                    self.error(
                        assignment.target.span,
                        format!("variable '{local_name}' does not exist"),
                    );
                    self.infer_expression(&assignment.value, None);
                    return;
                };

                // the target of the expression needs to be assigned the local id
                self.result.identifier_locals.insert(assignment.target.id, local_id);

                let local = self.result.locals[&local_id];
                if !local.is_mutable {
                    self.error(
                        assignment.target.span,
                        format!("variable '{local_name}' is not mutable"),
                    );
                    self.infer_expression(&assignment.value, Some(local.type_id));
                    return;
                }

                self.check_expression(&assignment.value, local.type_id, Context::VariableValue);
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

                self.result.locals.insert(variable_declaration.local_id, Local {
                    type_id: variable_type,
                    is_mutable: true,
                });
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
