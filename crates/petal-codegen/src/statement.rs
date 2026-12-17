use cranelift::codegen::ir::{InstBuilder, Value};
use petal_ast::{
    Expression, ExpressionKind, IfStatement, Statement, StatementKind, VariableDeclarationStatement, WhileStatement,
};

use crate::{Codegen, function::FunctionCodegen};

impl FunctionCodegen<'_> {
    pub(crate) fn visit_statement(&mut self, statement: &Statement) {
        match &statement.kind {
            StatementKind::Assignment(assignment) => {
                let value = self.visit_expression(&assignment.value);
                let local_id = self.check_result.identifier_locals[&assignment.target.id];
                self.builder.def_var(self.locals[&local_id], value);
            }

            StatementKind::Expression(expression) => match &expression.kind {
                ExpressionKind::FunctionCall(function_call) => {
                    self.visit_function_call(expression, function_call);
                }

                _ => {
                    self.visit_expression(expression);
                }
            },

            StatementKind::If(r#if) => self.visit_if(r#if),

            StatementKind::Return(value) => self.visit_return(value.as_ref()),

            StatementKind::VariableDeclaration(variable_declaration) => {
                self.visit_variable_declaration(variable_declaration);
            }

            StatementKind::While(r#while) => self.visit_while(r#while),
        }
    }

    fn visit_if(&mut self, r#if: &IfStatement) {
        let condition = self.visit_expression(&r#if.condition);

        let block_then = self.builder.create_block();
        let block_else = self.builder.create_block();
        let block_fallthrough = self.builder.create_block();

        self.builder.ins().brif(condition, block_then, &[], block_else, &[]);

        {
            self.builder.switch_to_block(block_then);

            for statement in &r#if.then_block.statements {
                if self.is_terminated() {
                    break;
                }

                self.visit_statement(statement);
            }

            if !self.is_terminated() {
                self.builder.ins().jump(block_fallthrough, &[]);
            }

            self.builder.seal_block(block_then);
        }

        // fixme: the else block is redundant if there is not one explicitly in the code, it should just be the
        //        fallthrough block in this case!
        self.builder.switch_to_block(block_else);

        if let Some(else_block) = &r#if.else_block {
            for statement in &else_block.statements {
                if self.is_terminated() {
                    break;
                }

                self.visit_statement(statement);
            }
        }

        if !self.is_terminated() {
            self.builder.ins().jump(block_fallthrough, &[]);
        }

        self.builder.seal_block(block_else);

        self.builder.switch_to_block(block_fallthrough);
    }

    fn visit_return(&mut self, value: Option<&Expression>) {
        let value: &[Value] = match value {
            Some(expr) => &[self.visit_expression(expr)],
            None => &[],
        };

        self.builder.ins().return_(value);
    }

    fn visit_variable_declaration(&mut self, variable_declaration: &VariableDeclarationStatement) {
        let type_id = self.check_result.local_types[&variable_declaration.local_id];
        let r#type = Codegen::type_of(self.module, self.check_result, type_id);

        let value = self.visit_expression(&variable_declaration.value);
        let variable = self.builder.declare_var(r#type);
        self.builder.def_var(variable, value);

        self.locals.insert(variable_declaration.local_id, variable);
    }

    fn visit_while(&mut self, r#while: &WhileStatement) {
        let block_condition = self.builder.create_block();
        let block_then = self.builder.create_block();
        let block_fallthrough = self.builder.create_block();

        self.builder.ins().jump(block_condition, &[]);

        {
            self.builder.switch_to_block(block_condition);

            let condition = self.visit_expression(&r#while.condition);
            self.builder
                .ins()
                .brif(condition, block_then, &[], block_fallthrough, &[]);
        }

        {
            self.builder.switch_to_block(block_then);

            for statement in &r#while.block.statements {
                if self.is_terminated() {
                    break;
                }

                self.visit_statement(statement);
            }

            if !self.is_terminated() {
                self.builder.ins().jump(block_condition, &[]);
            }

            self.builder.seal_block(block_then);
        }

        self.builder.seal_block(block_condition);
        self.builder.switch_to_block(block_fallthrough);
    }
}
