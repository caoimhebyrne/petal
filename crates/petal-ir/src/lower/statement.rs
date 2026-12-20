use petal_ast::{
    AssignmentStatement, Expression, ExpressionKind, IfStatement, Statement, StatementKind,
    VariableDeclarationStatement, WhileStatement,
};

use crate::{Block, IrFunctionBuilder, Terminator, lower::IrLocal};

impl IrFunctionBuilder<'_> {
    pub(super) fn visit_statement(&mut self, statement: &Statement) {
        match &statement.kind {
            StatementKind::Assignment(assignment) => {
                self.visit_assignment_statement(assignment);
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
                self.visit_if_statement(r#if);
            }

            StatementKind::Return(value) => {
                self.visit_return_statement(value.into());
            }

            StatementKind::VariableDeclaration(variable_declaration) => {
                self.visit_variable_declaration_statement(variable_declaration);
            }

            StatementKind::While(r#while) => {
                self.visit_while_statement(r#while);
            }
        }
    }

    fn visit_assignment_statement(&mut self, assignment: &AssignmentStatement) {
        let receiver = self.visit_expression_for_assignment_receiver(&assignment.target);
        let value_type = self.expression_type(&assignment.value);
        let value_id = self.visit_expression(&assignment.value);

        self.emit_store(receiver, value_id, value_type);
    }

    fn visit_if_statement(&mut self, r#if: &IfStatement) {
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

    fn visit_return_statement(&mut self, value: Option<&Expression>) {
        let value_id = value.as_ref().map(|it| self.visit_expression(it));

        let terminator = if let Some((sret_address, structure_type_id)) = self.sret {
            self.emit_store(sret_address, value_id.expect("sret without value?"), structure_type_id);
            Terminator::Return(None)
        } else {
            Terminator::Return(value_id)
        };

        self.terminate_current_block(terminator);
    }

    fn visit_variable_declaration_statement(&mut self, variable_declaration: &VariableDeclarationStatement) {
        let value_type_id =
            self.substitute_generic_type(self.typechecker_result.locals[&variable_declaration.local_id].type_id);

        let (stack_variable_id, stack_address) = self.emit_stack_variable(value_type_id);

        // The local for the variable can be referenced by its ID anywhere in the function.
        self.locals
            .insert(variable_declaration.local_id, IrLocal::StackVariable(stack_variable_id));

        // Then, we can insert the initial value for the declaration into the stack slot.
        let value_id = self.visit_expression(&variable_declaration.value);
        self.emit_store(stack_address, value_id, value_type_id);
    }

    fn visit_while_statement(&mut self, r#while: &WhileStatement) {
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
