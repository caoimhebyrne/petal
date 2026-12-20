use petal_ast::{
    BinaryOperation, Expression, ExpressionKind, FieldAccess, FunctionCall, Operator, StructureInitialization,
};
use petal_typecheck::{StructureField, TypeId, TypeKind};

use crate::{ArithmethicOperation, Comparison, InstructionKind, IrFunctionBuilder, ValueId, lower::IrLocal};

impl IrFunctionBuilder<'_> {
    pub(super) fn visit_expression(&mut self, expression: &Expression) -> ValueId {
        let expression_type = self.expression_type(expression);

        match &expression.kind {
            ExpressionKind::BinaryOperation(binary_operation) => {
                self.visit_binary_operation_expression(binary_operation, expression_type)
            }

            ExpressionKind::BooleanLiteral(value) => {
                self.emit_instruction(expression_type, InstructionKind::IntegerConstant(i64::from(*value)))
            }

            ExpressionKind::FieldAccess(field_access) => self.visit_field_access_expression(field_access),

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

            ExpressionKind::StringLiteral(value) => self.visit_string_literal_expression(value, expression_type),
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
        let (value, value_type_id, is_stack) = self.emit_identifier_reference_value_or_address(expression);

        // todo(ir): i hate this
        if !is_stack || matches!(self.typechecker_result.types.get(value_type_id), TypeKind::Structure(_)) {
            value
        } else {
            self.emit_instruction(value_type_id, InstructionKind::Load(value))
        }
    }

    // todo(ir): this function and the semantics around it are too confusing
    fn emit_identifier_reference_value_or_address(&mut self, expression: &Expression) -> (ValueId, TypeId, bool) {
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
                (stack_address, stack_variable_type_id, true)
            }

            IrLocal::Value(value_id) => (value_id, self.expression_type(expression), false),
        }
    }

    fn visit_field_access_expression(&mut self, field_access: &FieldAccess) -> ValueId {
        let (field_address, field_type_id) = self.emit_field_access_address(field_access);

        // todo(ir): self.type_is_structure(expression_type)
        if matches!(self.typechecker_result.types.get(field_type_id), TypeKind::Structure(_)) {
            field_address
        } else {
            self.emit_instruction(field_type_id, InstructionKind::Load(field_address))
        }
    }

    fn emit_field_access_address(&mut self, field_access: &FieldAccess) -> (ValueId, TypeId) {
        let receiver_type_id = self.expression_type(&field_access.receiver);

        // The receiver will yield the address of a structure, we can then emit the field address for whichever
        // index it is at.
        let TypeKind::Structure(structure_id) = self.typechecker_result.types.get(receiver_type_id) else {
            unreachable!("field access receiver should be a structure type");
        };

        let structure = self.typechecker_result.types.get_structure(*structure_id);
        let Some(field_index) = structure.fields.iter().position(|it| it.name == field_access.name) else {
            unreachable!("field access receiver does not have field with the expected name?");
        };

        let field_type_id = structure.fields[field_index].r#type;
        let receiver_address = self.visit_expression(&field_access.receiver);
        let field_address = self.emit_field_address(receiver_address, field_index, field_type_id);

        (field_address, field_type_id)
    }

    pub(super) fn visit_function_call(
        &mut self,
        expression: &Expression,
        function_call: &FunctionCall,
    ) -> Option<ValueId> {
        let expression_type = self.expression_type(expression);

        let call = self.typechecker_result.function_calls[&expression.id].clone();

        let type_arguments = call
            .type_arguments
            .iter()
            .map(|it| self.substitute_generic_type(*it))
            .collect();

        let function_id = self.instances.get_or_queue((call.function_id, type_arguments));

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

    fn visit_string_literal_expression(&mut self, value: &str, expression_type: TypeId) -> ValueId {
        self.emit_structure(expression_type, |this, field| {
            let kind = match field.name.as_str() {
                "pointer" => InstructionKind::DataConstant(value.as_bytes().to_vec()),
                "length" => InstructionKind::IntegerConstant(value.len().try_into().expect("string is too long")),
                name => unreachable!("string has an unknown field '{name}'"),
            };

            this.emit_instruction(field.r#type, kind)
        })
    }

    fn visit_structure_initialization_expression(
        &mut self,
        initialization: &StructureInitialization,
        expression_type: TypeId,
    ) -> ValueId {
        self.emit_structure(expression_type, |this, field| {
            this.visit_expression(&initialization.fields[&field.name])
        })
    }

    /// Builds a structure on the stack, using `emit_field` to get the value of each field, and returns its address.
    fn emit_structure(
        &mut self,
        type_id: TypeId,
        mut emit_field: impl FnMut(&mut Self, &StructureField) -> ValueId,
    ) -> ValueId {
        let TypeKind::Structure(structure_id) = self.typechecker_result.types.get(type_id) else {
            unreachable!("cannot build a structure from a type that isn't one");
        };

        let structure = self.typechecker_result.types.get_structure(*structure_id).clone();

        // todo(ir): this is quite wasteful.
        // in certain situations (like variable declarations), we already have a place on the stack that we want
        // to use. this creates an extra stack variable (and a copy later on) that we don't need to do.
        let (_, stack_address) = self.emit_stack_variable(type_id);

        for (index, field) in structure.fields.iter().enumerate() {
            let value = emit_field(self, field);
            let field_address = self.emit_field_address(stack_address, index, field.r#type);
            self.emit_store(field_address, value, field.r#type);
        }

        stack_address
    }

    pub(super) fn visit_expression_for_assignment_receiver(&mut self, expression: &Expression) -> ValueId {
        match &expression.kind {
            ExpressionKind::IdentifierReference(_) => {
                let (stack_address, ..) = self.emit_identifier_reference_value_or_address(expression);
                stack_address
            }

            ExpressionKind::FieldAccess(field_access) => {
                let (field_address, _) = self.emit_field_access_address(field_access);
                field_address
            }

            _ => unreachable!("cannot assign to this expression kind"),
        }
    }
}
