use cranelift::{
    codegen::ir::{InstBuilder, Value, condcodes::IntCC},
    module::Module,
};
use petal_ast::{Expression, ExpressionKind, FunctionCall, Operator};

use crate::{Codegen, function::FunctionCodegen};

impl FunctionCodegen<'_> {
    pub(super) fn visit_expression(&mut self, expression: &Expression) -> Value {
        match &expression.kind {
            ExpressionKind::IntegerLiteral(value) => {
                let type_id = self.check_result.expression_types[&expression.id];
                let r#type = Codegen::type_of(self.module, self.check_result, type_id);
                self.builder.ins().iconst(r#type, *value)
            }

            ExpressionKind::BooleanLiteral(value) => {
                let type_id = self.check_result.expression_types[&expression.id];
                let r#type = Codegen::type_of(self.module, self.check_result, type_id);
                self.builder.ins().iconst(r#type, i64::from(*value))
            }

            ExpressionKind::IdentifierReference(_) => {
                let local_id = self.check_result.identifier_locals[&expression.id];
                self.builder.use_var(self.locals[&local_id])
            }

            ExpressionKind::FunctionCall(function_call) => *self
                .visit_function_call(expression, function_call)
                .expect("void function call cannot be used as a value"),

            ExpressionKind::BinaryOperation(binary_operation) => {
                let left = self.visit_expression(&binary_operation.left);
                let right = self.visit_expression(&binary_operation.right);

                // fixme(codegen): this assumes that all values are integers, which is correct at the moment, but is
                //                 obviously not a good long-term solution
                match binary_operation.operator {
                    Operator::Add => self.builder.ins().iadd(left, right),
                    Operator::Subtract => self.builder.ins().isub(left, right),
                    Operator::Multiply => self.builder.ins().imul(left, right),
                    Operator::Divide => self.builder.ins().sdiv(left, right),
                    Operator::Equals => self.builder.ins().icmp(IntCC::Equal, left, right),
                    Operator::NotEquals => self.builder.ins().icmp(IntCC::NotEqual, left, right),
                    Operator::LessThan => self.builder.ins().icmp(IntCC::SignedLessThan, left, right),
                    Operator::LessThanOrEqualTo => self.builder.ins().icmp(IntCC::SignedLessThanOrEqual, left, right),
                    Operator::GreaterThan => self.builder.ins().icmp(IntCC::SignedGreaterThan, left, right),
                    Operator::GreaterThanOrEqualTo => {
                        self.builder.ins().icmp(IntCC::SignedGreaterThanOrEqual, left, right)
                    }
                }
            }

            ExpressionKind::StructureInitialization(_) => todo!(),
        }
    }

    pub(super) fn visit_function_call(
        &mut self,
        expression: &Expression,
        function_call: &FunctionCall,
    ) -> Option<&Value> {
        let function_id = self.check_result.function_calls[&expression.id];
        let codegen_func_id = self.func_ids[&function_id];

        let function_reference = self.module.declare_func_in_func(codegen_func_id, self.builder.func);

        let arguments: Vec<Value> = function_call
            .arguments
            .iter()
            .map(|it| self.visit_expression(it))
            .collect();

        let instruction = self.builder.ins().call(function_reference, &arguments);
        self.builder.inst_results(instruction).first()
    }
}
