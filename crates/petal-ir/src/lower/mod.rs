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

    /// The result of the typechecker that ran before the IR lowering process.
    typechecker_result: &'a mut TypecheckerResult,
}

#[allow(dead_code)] // todo: remove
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
        for parameter in &signature.parameters {
            let value_id = self.function.values.push(parameter.r#type);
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
    fn visit_block(&mut self, statements: &Vec<Statement>) {
        for statement in statements {
            match &statement.kind {
                StatementKind::Return(value) => {
                    let value_id = value.as_ref().map(|it| self.visit_expression(it));

                    // Returning from the current block sets its terminator, and then we do not need to visit any more
                    // statements.
                    self.terminate_current_block(Terminator::Return(value_id));

                    return;
                }

                StatementKind::VariableDeclaration(variable_declaration) => {
                    let value_type_id = self.typechecker_result.local_types[&variable_declaration.local_id];
                    let stack_variable_id = self.function.stack_variables.push(value_type_id);

                    let stack_pointer_type = self.typechecker_result.types.intern(TypeKind::Pointer(value_type_id));
                    let stack_address =
                        self.emit_instruction(stack_pointer_type, InstructionKind::StackAddress(stack_variable_id));

                    // The local for the variable can be referenced by its ID anywhere in the function.
                    self.locals
                        .insert(variable_declaration.local_id, IrLocal::StackVariable(stack_variable_id));

                    // Then, we can insert the initial value for the declaration into the stack slot.
                    self.visit_expression_and_store_into(stack_address, &variable_declaration.value);
                }

                StatementKind::Assignment(assignment) => {
                    // todo(ir): it will not always be a local, but this is the case right now at least.
                    let local_id = self.typechecker_result.identifier_locals[&assignment.target.id];
                    let IrLocal::StackVariable(stack_variable_id) = self.locals[&local_id] else {
                        unreachable!("cannot assign to a parameter")
                    };

                    let stack_variable_type = self.function.stack_variables[stack_variable_id];
                    let stack_pointer_type = self
                        .typechecker_result
                        .types
                        .intern(TypeKind::Pointer(stack_variable_type));

                    let stack_address =
                        self.emit_instruction(stack_pointer_type, InstructionKind::StackAddress(stack_variable_id));

                    let value_id = self.visit_expression(&assignment.value);

                    self.emit_void_instruction(InstructionKind::Store(stack_address, value_id));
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

                        self.emit_instruction(stack_variable_type_id, InstructionKind::Load(stack_address))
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

            ExpressionKind::StructureInitialization(_) => {
                unreachable!("structure initialization can only be reached from visit_expression_and_store_into")
            }
        }
    }

    fn visit_expression_and_store_into(&mut self, address: ValueId, expression: &Expression) {
        if let ExpressionKind::StructureInitialization(initialization) = &expression.kind {
            let type_id = self.typechecker_result.expression_types[&expression.id];

            let TypeKind::Structure(structure_id) = *self.typechecker_result.types.get(type_id) else {
                unreachable!("structure initialization must have a structure type")
            };

            let structure = self.typechecker_result.types.get_structure(structure_id).clone();

            for (index, field) in structure.fields.iter().enumerate() {
                let pointer_type = self.typechecker_result.types.intern(TypeKind::Pointer(field.r#type));

                let field_address =
                    self.emit_instruction(pointer_type, InstructionKind::FieldAddress { base: address, index });

                self.visit_expression_and_store_into(field_address, &initialization.fields[&field.name]);
            }
        } else {
            let value = self.visit_expression(expression);
            self.emit_void_instruction(InstructionKind::Store(address, value));
        }
    }

    fn visit_function_call(&mut self, expression: &Expression, function_call: &FunctionCall) -> Option<ValueId> {
        let expression_type = self.typechecker_result.expression_types[&expression.id];

        let ast_function_id = self.typechecker_result.function_calls[&expression.id];
        let function_id = self.function_ids[&ast_function_id];

        let arguments = function_call
            .arguments
            .iter()
            .map(|it| self.visit_expression(it))
            .collect();

        let instruction = InstructionKind::Call { function_id, arguments };

        if expression_type == self.typechecker_result.types.void() {
            self.emit_void_instruction(instruction);
            None
        } else {
            Some(self.emit_instruction(expression_type, instruction))
        }
    }
}
