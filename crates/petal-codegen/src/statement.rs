use cranelift::codegen::ir::{InstBuilder, Value};
use petal_ast::{Expression, Statement, StatementKind, VariableDeclarationStatement};

use crate::{Codegen, function::FunctionCodegen};

impl FunctionCodegen<'_> {
    pub(crate) fn visit_statement(&mut self, statement: &Statement) {
        match &statement.kind {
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
        // todo(codegen): we should be getting the type of the variable declaration, not of its value. at the moment,
        // they match, but in the future i can see that becoming problemetic.
        let expression_id = self.check_result.type_of(variable_declaration.value.id);
        let r#type = Codegen::type_of(self.check_result, expression_id);

        let variable = self.builder.declare_var(r#type);
        let value = self.visit_expression(&variable_declaration.value);

        self.builder.def_var(variable, value);
    }
}
