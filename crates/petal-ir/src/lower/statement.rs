use petal_ast::{ExpressionKind, Statement, StatementKind};

use crate::{Block, IrFunctionBuilder, Terminator, lower::IrLocal};

impl IrFunctionBuilder<'_> {
    pub(super) fn visit_statement(&mut self, statement: &Statement) {
        match &statement.kind {
            StatementKind::Return(value) => {
                let value_id = value.as_ref().map(|it| self.visit_expression(it));

                let terminator = if let Some((sret_address, structure_type_id)) = self.sret {
                    self.emit_store(sret_address, value_id.expect("sret without value?"), structure_type_id);
                    Terminator::Return(None)
                } else {
                    Terminator::Return(value_id)
                };

                self.terminate_current_block(terminator);
            }

            StatementKind::VariableDeclaration(variable_declaration) => {
                let value_type_id = self.typechecker_result.locals[&variable_declaration.local_id].type_id;
                let (stack_variable_id, stack_address) = self.emit_stack_variable(value_type_id);

                // The local for the variable can be referenced by its ID anywhere in the function.
                self.locals
                    .insert(variable_declaration.local_id, IrLocal::StackVariable(stack_variable_id));

                // Then, we can insert the initial value for the declaration into the stack slot.
                let value_id = self.visit_expression(&variable_declaration.value);
                self.emit_store(stack_address, value_id, value_type_id);
            }

            StatementKind::Assignment(assignment) => {
                let receiver = self.visit_expression_for_assignment(&assignment.target);
                let value_type = self.typechecker_result.expression_types[&assignment.value.id];
                let value_id = self.visit_expression(&assignment.value);

                self.emit_store(receiver, value_id, value_type);
            }

            StatementKind::Expression(expression) => match &expression.kind {
                ExpressionKind::FunctionCall(function_call) => {
                    self.visit_function_call(expression, function_call);
                }

                _ => {
                    self.visit_expression(expression);
                }
            },

            StatementKind::If(r#if) => {
                let condition = self.visit_expression(&r#if.condition);

                let then_block = self.function.blocks.push(Block::default());
                let end_block = self.function.blocks.push(Block::default());

                // for if statements with an else clause, we'll jump to a dedicated block. otherwise, we'll
                // fallthrough to the end
                let else_block = if r#if.else_block.is_some() {
                    self.function.blocks.push(Block::default())
                } else {
                    end_block
                };

                // the current block ends with a terminator saying that it must either go to the then block,
                // or the else block.
                self.terminate_current_block(Terminator::Branch {
                    condition,
                    then_block,
                    else_block,
                });

                // then, we can do the codegen for the then and else blocks.
                {
                    self.current_block_id = Some(then_block);
                    self.visit_block(&r#if.then_block.statements);
                    self.terminate_current_block(Terminator::Jump(end_block));
                }

                if let Some(ast_else_block) = &r#if.else_block {
                    self.current_block_id = Some(else_block);
                    self.visit_block(&ast_else_block.statements);
                    self.terminate_current_block(Terminator::Jump(end_block));
                }

                self.current_block_id = Some(end_block);
            }

            StatementKind::While(r#while) => {
                let condition_block = self.function.blocks.push(Block::default());
                let then_block = self.function.blocks.push(Block::default());
                let end_block = self.function.blocks.push(Block::default());

                self.terminate_current_block(Terminator::Jump(condition_block));

                {
                    self.current_block_id = Some(condition_block);
                    let condition = self.visit_expression(&r#while.condition);
                    self.terminate_current_block(Terminator::Branch {
                        condition,
                        then_block,
                        else_block: end_block,
                    });
                }

                {
                    self.current_block_id = Some(then_block);
                    self.visit_block(&r#while.block.statements);
                    self.terminate_current_block(Terminator::Jump(condition_block));
                }

                self.current_block_id = Some(end_block);
            }
        }
    }
}
