use cranelift::codegen::ir::{InstBuilder, Value};
use petal_ast::{Expression, ExpressionKind, Statement, StatementKind, VariableDeclarationStatement};

use crate::{Codegen, function::FunctionCodegen};

impl FunctionCodegen<'_> {
    pub(crate) fn visit_statement(&mut self, statement: &Statement) {
        match &statement.kind {
            StatementKind::Expression(expression) => match &expression.kind {
                ExpressionKind::FunctionCall(function_call) => {
                    self.visit_function_call(expression, function_call);
                }

                _ => {
                    self.visit_expression(expression);
                }
            },

            StatementKind::Return(value) => self.visit_return(value.as_ref()),

            StatementKind::VariableDeclaration(variable_declaration) => {
                self.visit_variable_declaration(variable_declaration);
            }
        }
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
        let r#type = Codegen::type_of(self.check_result, type_id);

        let value = self.visit_expression(&variable_declaration.value);
        let variable = self.builder.declare_var(r#type);
        self.builder.def_var(variable, value);

        self.locals.insert(variable_declaration.local_id, variable);
    }
}
