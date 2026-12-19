use petal_ast::{ExpressionKind, Statement, StatementKind};

use crate::{Local, Typechecker, expression::Context};

impl Typechecker {
    /// Checks the types involved in the provided statement.
    pub(super) fn check_statement(&mut self, statement: &Statement) {
        match &statement.kind {
            StatementKind::Assignment(assignment) => {
                self.infer_expression(&assignment.target, None);

                let type_id = match &assignment.target.kind {
                    ExpressionKind::IdentifierReference(value) => {
                        let Some(local) = self
                            .resolve_local_from_identifier_reference(&assignment.target, value)
                            .copied()
                        else {
                            self.infer_expression(&assignment.value, None);
                            return;
                        };

                        if !local.is_mutable {
                            self.error(assignment.target.span, format!("variable '{value}' is not mutable"));
                            self.infer_expression(&assignment.value, Some(local.type_id));
                            return;
                        }

                        local.type_id
                    }

                    ExpressionKind::FieldAccess(field_access) => {
                        let Some(field) = self.resolve_field_access(&assignment.target, field_access) else {
                            self.infer_expression(&assignment.value, None);
                            return;
                        };

                        // todo(typecheck): the receiver of the field access may not be mutable. if it is not mutable,
                        // then neither should the entire field access expression!
                        field.r#type
                    }

                    _ => {
                        self.error(assignment.target.span, "cannot assign to this expression");
                        self.infer_expression(&assignment.value, None);
                        return;
                    }
                };

                self.check_expression(&assignment.value, type_id, Context::VariableValue);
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
