use petal_ast::{
    BinaryOperation, Expression, ExpressionKind, FieldAccess, FunctionCall, Operator, StructureInitialization,
};
use petal_typecheck::{TypeId, TypeKind};

use crate::{ArithmethicOperation, Comparison, InstructionKind, IrFunctionBuilder, ValueId, lower::IrLocal};

impl IrFunctionBuilder<'_> {
    pub(super) fn visit_expression(&mut self, expression: &Expression) -> ValueId {
        let expression_type = self.typechecker_result.expression_types[&expression.id];

        match &expression.kind {
            ExpressionKind::BinaryOperation(binary_operation) => {
                self.visit_binary_operation_expression(binary_operation, expression_type)
            }

            ExpressionKind::BooleanLiteral(value) => {
                self.emit_instruction(expression_type, InstructionKind::IntegerConstant(i64::from(*value)))
            }

            ExpressionKind::FieldAccess(field_access) => {
                self.visit_field_access_expression(field_access, expression_type)
            }

            ExpressionKind::FunctionCall(function_call) => self
                .visit_function_call(expression, function_call)
                .expect("expression function calls should always yield a value"),

            ExpressionKind::IdentifierReference(_) => self.visit_identifier_reference_expression(expression),

            ExpressionKind::IntegerLiteral(value) => {
                self.emit_instruction(expression_type, InstructionKind::IntegerConstant(*value))
            }

            ExpressionKind::StructureInitialization(initialization) => {
                self.visit_structure_initialization_expression(initialization, expression_type)
            }
        }
    }

    fn visit_binary_operation_expression(
        &mut self,
        binary_operation: &BinaryOperation,
        expression_type: TypeId,
    ) -> ValueId {
        let left = self.visit_expression(&binary_operation.left);
        let right = self.visit_expression(&binary_operation.right);

        match binary_operation.operator {
            Operator::Add => self.emit_arithmethic_instruction(expression_type, ArithmethicOperation::Add, left, right),

            Operator::Subtract => {
                self.emit_arithmethic_instruction(expression_type, ArithmethicOperation::Subtract, left, right)
            }

            Operator::Multiply => {
                self.emit_arithmethic_instruction(expression_type, ArithmethicOperation::Multiply, left, right)
            }

            Operator::Divide => {
                self.emit_arithmethic_instruction(expression_type, ArithmethicOperation::Divide, left, right)
            }

            Operator::Equals => self.emit_compare_instruction(expression_type, Comparison::EqualTo, left, right),

            Operator::NotEquals => self.emit_compare_instruction(expression_type, Comparison::NotEqualTo, left, right),

            Operator::LessThan => self.emit_compare_instruction(expression_type, Comparison::LessThan, left, right),

            Operator::LessThanOrEqualTo => {
                self.emit_compare_instruction(expression_type, Comparison::LessThanOrEqualTo, left, right)
            }

            Operator::GreaterThan => {
                self.emit_compare_instruction(expression_type, Comparison::GreaterThan, left, right)
            }

            Operator::GreaterThanOrEqualTo => {
                self.emit_compare_instruction(expression_type, Comparison::GreaterThanOrEqualTo, left, right)
            }
        }
    }

    fn visit_identifier_reference_expression(&mut self, expression: &Expression) -> ValueId {
        let local_id = self.typechecker_result.identifier_locals[&expression.id];

        match self.locals[&local_id] {
            IrLocal::StackVariable(stack_variable_id) => {
                let stack_variable_type_id = self.function.stack_variables[stack_variable_id];

                let pointer_type_id = self
                    .typechecker_result
                    .types
                    .intern(TypeKind::Pointer(stack_variable_type_id));

                let stack_address =
                    self.emit_instruction(pointer_type_id, InstructionKind::StackAddress(stack_variable_id));

                let stack_variable_type_kind = self.typechecker_result.types.get(stack_variable_type_id);
                if matches!(stack_variable_type_kind, TypeKind::Structure(_)) {
                    stack_address
                } else {
                    self.emit_instruction(stack_variable_type_id, InstructionKind::Load(stack_address))
                }
            }

            IrLocal::Value(value_id) => value_id,
        }
    }

    fn visit_field_access_expression(&mut self, field_access: &FieldAccess, expression_type: TypeId) -> ValueId {
        let receiver_type_id = self.typechecker_result.expression_types[&field_access.receiver.id];

        // The receiver will yield the address of a structure, we can then emit the field address for whichever
        // index it is at.
        let TypeKind::Structure(structure_id) = self.typechecker_result.types.get(receiver_type_id) else {
            unreachable!("field access receiver should be a structure type");
        };

        let structure = self.typechecker_result.types.get_structure(*structure_id);
        let Some(field_index) = structure.fields.iter().position(|it| it.name == field_access.name) else {
            unreachable!("field access receiver does not have field with the expected name?");
        };

        let field_is_structure = matches!(
            self.typechecker_result.types.get(structure.fields[field_index].r#type),
            TypeKind::Structure(_)
        );

        let stack_address = self.visit_expression(&field_access.receiver);
        let field_address = self.emit_field_address(stack_address, field_index, expression_type);

        if field_is_structure {
            field_address
        } else {
            self.emit_instruction(expression_type, InstructionKind::Load(field_address))
        }
    }

    pub(super) fn visit_function_call(
        &mut self,
        expression: &Expression,
        function_call: &FunctionCall,
    ) -> Option<ValueId> {
        let expression_type = self.typechecker_result.expression_types[&expression.id];

        let ast_function_id = self.typechecker_result.function_calls[&expression.id];
        let function_id = self.function_ids[&ast_function_id];

        let mut arguments: Vec<ValueId> = function_call
            .arguments
            .iter()
            .map(|it| self.visit_expression(it))
            .collect();

        let sret = if matches!(
            self.typechecker_result.types.get(expression_type),
            TypeKind::Structure(_)
        ) {
            let (_, stack_address) = self.emit_stack_variable(expression_type);
            arguments.insert(0, stack_address);
            Some(stack_address)
        } else {
            None
        };

        let instruction = InstructionKind::Call { function_id, arguments };

        if let Some(sret) = sret {
            self.emit_void_instruction(instruction);
            Some(sret)
        } else if expression_type == self.typechecker_result.types.void() {
            self.emit_void_instruction(instruction);
            None
        } else {
            Some(self.emit_instruction(expression_type, instruction))
        }
    }

    fn visit_structure_initialization_expression(
        &mut self,
        initialization: &StructureInitialization,
        expression_type: TypeId,
    ) -> ValueId {
        let TypeKind::Structure(structure_id) = &self.typechecker_result.types.get(expression_type) else {
            unreachable!("structure initialization must have a structure type!")
        };

        let structure = self.typechecker_result.types.get_structure(*structure_id).clone();

        let (_, stack_address) = self.emit_stack_variable(expression_type);

        for (index, field) in structure.fields.iter().enumerate() {
            let value = self.visit_expression(&initialization.fields[&field.name]);
            let field_address = self.emit_field_address(stack_address, index, field.r#type);
            self.emit_store(field_address, value, field.r#type);
        }

        stack_address
    }

    // todo: this duplicates a lot of code
    pub(super) fn visit_expression_for_assignment(&mut self, expression: &Expression) -> ValueId {
        let expression_type = self.typechecker_result.expression_types[&expression.id];

        match &expression.kind {
            ExpressionKind::IdentifierReference(_) => {
                let local_id = self.typechecker_result.identifier_locals[&expression.id];

                match self.locals[&local_id] {
                    IrLocal::StackVariable(stack_variable_id) => {
                        let stack_variable_type_id = self.function.stack_variables[stack_variable_id];

                        let pointer_type_id = self
                            .typechecker_result
                            .types
                            .intern(TypeKind::Pointer(stack_variable_type_id));

                        self.emit_instruction(pointer_type_id, InstructionKind::StackAddress(stack_variable_id))
                    }

                    IrLocal::Value(value_id) => value_id,
                }
            }

            ExpressionKind::FieldAccess(field_access) => {
                let receiver_type_id = self.typechecker_result.expression_types[&field_access.receiver.id];

                // The receiver will yield the address of a structure, we can then emit the field address for whichever
                // index it is at.
                let TypeKind::Structure(structure_id) = self.typechecker_result.types.get(receiver_type_id) else {
                    unreachable!("field access receiver should be a structure type");
                };

                let structure = self.typechecker_result.types.get_structure(*structure_id);
                let Some(field_index) = structure.fields.iter().position(|it| it.name == field_access.name) else {
                    unreachable!("field access receiver does not have field with the expected name?");
                };

                let stack_address = self.visit_expression(&field_access.receiver);
                self.emit_field_address(stack_address, field_index, expression_type)
            }

            _ => unreachable!("cannot assign to this expression kind"),
        }
    }
}
