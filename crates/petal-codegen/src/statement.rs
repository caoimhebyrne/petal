use cranelift::codegen::ir::{InstBuilder, Value};
use petal_ast::{ReturnStatement, Statement, VariableDeclarationStatement};

use crate::{Codegen, function::FunctionCodegen};

impl FunctionCodegen<'_> {
    pub(crate) fn visit_statement(&mut self, statement: &Statement) {
        match statement {
            Statement::Return(statement) => self.visit_return(statement),
            Statement::VariableDeclaration(statement) => self.visit_variable_declaration(statement),
        }
    }

    fn visit_return(&mut self, statement: &ReturnStatement) {
        let value: &[Value] = match &statement.value {
            Some(expr) => &[self.visit_expression(expr)],
            None => &[],
        };

        self.builder.ins().return_(value);
    }

    fn visit_variable_declaration(&mut self, statement: &VariableDeclarationStatement) {
        // todo(codegen): we should be getting the type of the variable declaration, not of its value. at the moment,
        // they match, but in the future i can see that becoming problemetic.
        let expression_id = self.check_result.type_of(statement.value.id());
        let r#type = Codegen::type_of(self.check_result, expression_id);

        let variable = self.builder.declare_var(r#type);
        let value = self.visit_expression(&statement.value);

        self.builder.def_var(variable, value);
    }
}
