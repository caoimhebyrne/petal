use std::collections::HashMap;

use petal_ast::{
    Expression, ExpressionKind, FunctionCall, FunctionDefinition, LocalId, Operator, Statement, StatementKind,
};
use petal_typecheck::{TypeId, TypeKind, TypecheckerResult};

use crate::{
    ArithmethicOperation, Block, BlockId, Comparison, Function, FunctionId, Instruction, InstructionKind,
    StackVariableId, Terminator, ValueId,
};

pub(super) struct IrFunctionBuilder<'a> {
    /// The ID of the block that is currently being built.
    current_block_id: Option<BlockId>,

    /// The function being built.
    function: Function,

    /// A map of AST function ID to its IR ID.
    function_ids: &'a HashMap<petal_ast::FunctionId, FunctionId>,

    /// The AST function definition that the function is being built from.
    function_definition: &'a FunctionDefinition,

    /// A map of AST local ID to its representation in IR.
    locals: HashMap<LocalId, IrLocal>,

    /// Set when the current function returns a structrure.
    /// The value ID should be a pointer to the structure, and the type ID is the structure's types.
    sret: Option<(ValueId, TypeId)>,

    /// The result of the typechecker that ran before the IR lowering process.
    typechecker_result: &'a mut TypecheckerResult,
}

enum IrLocal {
    Value(ValueId),
    StackVariable(StackVariableId),
}

impl<'a> IrFunctionBuilder<'a> {
    pub fn new(
        function_definition: &'a FunctionDefinition,
        function_ids: &'a HashMap<petal_ast::FunctionId, FunctionId>,
        typechecker_result: &'a mut TypecheckerResult,
    ) -> Self {
        let signature = &typechecker_result.function_signatures[&function_definition.id];

        Self {
            current_block_id: None,
            function: Function::new(signature.name.clone(), signature.return_type),
            function_definition,
            function_ids,
            locals: HashMap::default(),
            sret: None,
            typechecker_result,
        }
    }
}

impl IrFunctionBuilder<'_> {
    /// Returns a mutable reference to the current block.
    ///
    /// # Panics
    ///
    /// This function will panic if [`Self::current_block_id`] is [`None`].
    fn current_block_mut(&mut self) -> &mut Block {
        let current_block_id = self.current_block_id.expect("expected a block");
        &mut self.function.blocks[current_block_id]
    }

    fn emit_instruction(&mut self, r#type: TypeId, kind: InstructionKind) -> ValueId {
        let result_value_id = self.function.values.push(r#type);
        self.current_block_mut().instructions.push(Instruction {
            kind,
            result: Some(result_value_id),
        });
        result_value_id
    }

    fn emit_arithmethic_instruction(
        &mut self,
        r#type: TypeId,
        operation: ArithmethicOperation,
        left: ValueId,
        right: ValueId,
    ) -> ValueId {
        self.emit_instruction(r#type, InstructionKind::Arithmetic { operation, left, right })
    }

    fn emit_compare_instruction(
        &mut self,
        r#type: TypeId,
        comparison: Comparison,
        left: ValueId,
        right: ValueId,
    ) -> ValueId {
        self.emit_instruction(r#type, InstructionKind::Compare {
            comparison,
            left,
            right,
        })
    }

    fn emit_void_instruction(&mut self, kind: InstructionKind) {
        self.current_block_mut()
            .instructions
            .push(Instruction { kind, result: None });
    }

    /// Allocates a new stack variable, returning its ID and its address.
    fn emit_stack_variable(&mut self, type_id: TypeId) -> (StackVariableId, ValueId) {
        let stack_variable_id = self.function.stack_variables.push(type_id);
        let pointer_type = self.typechecker_result.types.intern(TypeKind::Pointer(type_id));
        let address = self.emit_instruction(pointer_type, InstructionKind::StackAddress(stack_variable_id));
        (stack_variable_id, address)
    }

    /// Returns the address of a field within the structure at the `base` address.
    /// `type_id` is the type of the field itself, the returned value is a pointer to it.
    fn emit_field_address(&mut self, base: ValueId, index: usize, type_id: TypeId) -> ValueId {
        let pointer_type = self.typechecker_result.types.intern(TypeKind::Pointer(type_id));
        self.emit_instruction(pointer_type, InstructionKind::FieldAddress { base, index })
    }

    fn terminate_current_block(&mut self, terminator: Terminator) {
        let block = self.current_block_mut();
        if block.terminator.is_some() {
            return;
        }

        block.terminator = Some(terminator);
    }
}

impl IrFunctionBuilder<'_> {
    pub fn finish(self) -> Function {
        self.function
    }

    pub fn visit(&mut self) {
        let signature = &self.typechecker_result.function_signatures[&self.function_definition.id];

        // Before we enter the block of the function, we need to collect the parameters as values.
        let mut inputs: Vec<ValueId> = Vec::with_capacity(signature.parameters.len());

        // Functions that return a structure have an additional first parameter, the sret.
        let return_type_kind = self.typechecker_result.types.get(signature.return_type);
        if matches!(return_type_kind, TypeKind::Structure(_)) {
            let pointer_type_id = self
                .typechecker_result
                .types
                .intern(TypeKind::Pointer(signature.return_type));

            let value_id = self.function.values.push(pointer_type_id);
            inputs.push(value_id);
            self.sret = Some((value_id, signature.return_type));

            // the return type is now void
            self.function.return_type_id = self.typechecker_result.types.void();
        }

        for parameter in &signature.parameters {
            // The AST contains value types of structures, but we don't deal with that in the IR. Any structures
            // now become pointers to the structure type.
            let type_id = if matches!(
                self.typechecker_result.types.get(parameter.r#type),
                TypeKind::Structure(_)
            ) {
                self.typechecker_result
                    .types
                    .intern(TypeKind::Pointer(parameter.r#type))
            } else {
                parameter.r#type
            };

            let value_id = self.function.values.push(type_id);
            inputs.push(value_id);

            // The local for the parameter can be referenced by its ID anywhere in the function.
            self.locals.insert(parameter.local_id, IrLocal::Value(value_id));
        }

        self.current_block_id = Some(self.function.blocks.push(Block::new(inputs)));
        self.visit_block(&self.function_definition.body.statements);
        self.terminate_current_block(Terminator::Return(None));
    }
}

impl IrFunctionBuilder<'_> {
    fn emit_store(&mut self, address: ValueId, value: ValueId, type_id: TypeId) {
        let TypeKind::Structure(structure_id) = self.typechecker_result.types.get(type_id) else {
            self.emit_void_instruction(InstructionKind::Store(address, value));
            return;
        };

        let structure = self.typechecker_result.types.get_structure(*structure_id).clone();
        for (index, field) in structure.fields.iter().enumerate() {
            let destination = self.emit_field_address(address, index, field.r#type);
            let source = self.emit_field_address(value, index, field.r#type);

            let field_value = if matches!(self.typechecker_result.types.get(field.r#type), TypeKind::Structure(_)) {
                source
            } else {
                self.emit_instruction(field.r#type, InstructionKind::Load(source))
            };

            self.emit_store(destination, field_value, field.r#type);
        }
    }

    fn visit_block(&mut self, statements: &Vec<Statement>) {
        for statement in statements {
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

                    return;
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

    #[allow(clippy::too_many_lines)]
    fn visit_expression(&mut self, expression: &Expression) -> ValueId {
        let expression_type = self.typechecker_result.expression_types[&expression.id];

        match &expression.kind {
            ExpressionKind::IntegerLiteral(value) => {
                self.emit_instruction(expression_type, InstructionKind::IntegerConstant(*value))
            }

            ExpressionKind::IdentifierReference(_) => {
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

            ExpressionKind::BinaryOperation(binary_operation) => {
                let left = self.visit_expression(&binary_operation.left);
                let right = self.visit_expression(&binary_operation.right);

                match binary_operation.operator {
                    Operator::Add => {
                        self.emit_arithmethic_instruction(expression_type, ArithmethicOperation::Add, left, right)
                    }
                    Operator::Subtract => {
                        self.emit_arithmethic_instruction(expression_type, ArithmethicOperation::Subtract, left, right)
                    }
                    Operator::Multiply => {
                        self.emit_arithmethic_instruction(expression_type, ArithmethicOperation::Multiply, left, right)
                    }
                    Operator::Divide => {
                        self.emit_arithmethic_instruction(expression_type, ArithmethicOperation::Divide, left, right)
                    }

                    Operator::Equals => {
                        self.emit_compare_instruction(expression_type, Comparison::EqualTo, left, right)
                    }
                    Operator::NotEquals => {
                        self.emit_compare_instruction(expression_type, Comparison::NotEqualTo, left, right)
                    }
                    Operator::LessThan => {
                        self.emit_compare_instruction(expression_type, Comparison::LessThan, left, right)
                    }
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

            ExpressionKind::FunctionCall(function_call) => self
                .visit_function_call(expression, function_call)
                .expect("expression function calls should always yield a value"),

            ExpressionKind::BooleanLiteral(value) => {
                self.emit_instruction(expression_type, InstructionKind::IntegerConstant(i64::from(*value)))
            }

            ExpressionKind::StructureInitialization(initialization) => {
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
        }
    }

    // todo: this duplicates a lot of visit_expression
    fn visit_expression_for_assignment(&mut self, expression: &Expression) -> ValueId {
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

    fn visit_function_call(&mut self, expression: &Expression, function_call: &FunctionCall) -> Option<ValueId> {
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
}
