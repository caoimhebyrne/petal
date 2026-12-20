use std::collections::HashMap;

use petal_ast::{Expression, FunctionDefinition, LocalId, Statement};
use petal_typecheck::{Signature, TypeId, TypeKind, TypecheckerResult};

use crate::{
    ArithmethicOperation, Block, BlockId, Comparison, Function, Instances, Instruction, InstructionKind,
    StackVariableId, Terminator, ValueId,
};

mod expression;
mod statement;

pub(super) struct IrFunctionBuilder<'a> {
    /// The ID of the block that is currently being built.
    current_block_id: Option<BlockId>,

    /// The function being built.
    function: Function,

    instances: &'a mut Instances,

    signature: Signature,

    type_arguments: Vec<TypeId>,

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
        type_arguments: Vec<TypeId>,
        instances: &'a mut Instances,
        typechecker_result: &'a mut TypecheckerResult,
    ) -> Self {
        let signature = typechecker_result.function_signatures[&function_definition.id]
            .clone()
            .with_type_arguments(&mut typechecker_result.types, &type_arguments);

        Self {
            current_block_id: None,
            function: Function::new(
                signature.name.clone(),
                signature.return_type,
                function_definition.is_external,
            ),
            signature,
            function_definition,
            type_arguments,
            instances,
            locals: HashMap::default(),
            sret: None,
            typechecker_result,
        }
    }

    fn substitute_generic_type(&mut self, type_id: TypeId) -> TypeId {
        self.typechecker_result
            .types
            .substitute_generic_type(type_id, &self.type_arguments)
    }

    fn expression_type(&mut self, expression: &Expression) -> TypeId {
        self.substitute_generic_type(self.typechecker_result.expression_types[&expression.id])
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
        // Before we enter the block of the function, we need to collect the parameters as values.
        let mut inputs: Vec<ValueId> = Vec::with_capacity(self.signature.parameters.len());

        // Functions that return a structure have an additional first parameter, the sret.
        let return_type_kind = self.typechecker_result.types.get(self.signature.return_type);
        if matches!(return_type_kind, TypeKind::Structure(_)) {
            let pointer_type_id = self
                .typechecker_result
                .types
                .intern(TypeKind::Pointer(self.signature.return_type));

            let value_id = self.function.values.push(pointer_type_id);
            inputs.push(value_id);
            self.sret = Some((value_id, self.signature.return_type));

            // the return type is now void
            self.function.return_type_id = self.typechecker_result.types.void();
        }

        for parameter in &self.signature.parameters {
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

        // todo(ir): external functions shouldn't have blocks at all, but function parameters are currently defined as
        //           inputs to blocks. perhaps we should remove the block input concept altogether, and just make
        //           parameters a part of the function instead?
        if !self.function.is_external {
            self.terminate_current_block(Terminator::Return(None));
        }

        self.current_block_id = None;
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
            self.visit_statement(statement);
        }
    }
}
