use cranelift::{
    codegen::{
        entity::EntityRef,
        ir::{InstBuilder, Value, types},
    },
    frontend::Variable,
    module::Module,
};
use petal_ast::{Expression, ExpressionKind};

use crate::function::FunctionCodegen;

impl FunctionCodegen<'_> {
    pub(crate) fn visit_expression(&mut self, expression: &Expression) -> Value {
        match &expression.kind {
            ExpressionKind::IntegerLiteral(value) => self.builder.ins().iconst(types::I32, *value),

            // fixme
            ExpressionKind::IdentifierReference(_) => self.builder.use_var(Variable::new(0)),

            ExpressionKind::FunctionCall(function_call) => {
                let function_id = self.check_result.function_id_of(expression.id);
                let codegen_func_id = self.func_ids[&function_id];

                let function_reference = self.module.declare_func_in_func(codegen_func_id, self.builder.func);

                let arguments: Vec<Value> = function_call
                    .arguments
                    .iter()
                    .map(|it| self.visit_expression(it))
                    .collect();

                let instruction = self.builder.ins().call(function_reference, &arguments);
                self.builder.inst_results(instruction)[0]
            }
        }
    }
}
