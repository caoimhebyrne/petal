use std::collections::HashMap;

use cranelift::{
    codegen::ir::{self, InstBuilder, MemFlagsData, StackSlot, StackSlotData, StackSlotKind, Value, condcodes::IntCC},
    frontend::FunctionBuilder,
    module::{DataDescription, Module},
};
use petal_ir::{
    ArithmethicOperation, Block, BlockId, Comparison, Function, Instruction, InstructionKind, StackVariableId,
    Terminator, ValueId,
};
use petal_typecheck::TypeKind;

use crate::{
    Codegen,
    layout::{Layout, StructureLayout},
};

pub(super) struct FunctionCodegen<'c, 't> {
    /// A map of IR block ID to the codegen block reference.
    blocks: HashMap<BlockId, ir::Block>,

    /// The [`Codegen`] that this function codegen belongs to.
    codegen: &'c mut Codegen<'t>,

    /// The [`FunctionBuilder`] to build with.
    builder: FunctionBuilder<'c>,

    /// The [`Function`] being built.
    function: &'c Function,

    /// A map of IR value ID to the codegen value reference.
    values: HashMap<ValueId, Value>,

    /// A map of IR stack variable ID to a reference to its stack slot.
    variables: HashMap<StackVariableId, StackSlot>,
}

impl<'c, 't> FunctionCodegen<'c, 't> {
    pub fn new(codegen: &'c mut Codegen<'t>, builder: FunctionBuilder<'c>, function: &'c Function) -> Self {
        Self {
            blocks: HashMap::default(),
            codegen,
            builder,
            function,
            values: HashMap::default(),
            variables: HashMap::default(),
        }
    }
}

impl FunctionCodegen<'_, '_> {
    pub fn build(mut self) {
        for (stack_variable_id, stack_variable_type_id) in self.function.stack_variables.iter() {
            let stack_variable_type_layout = Layout::new(self.codegen.types, *stack_variable_type_id);

            let stack_slot_data = StackSlotData::new(
                StackSlotKind::ExplicitSlot,
                stack_variable_type_layout.size,
                u8::try_from(stack_variable_type_layout.alignment.trailing_zeros()).expect("alignment is too large"),
            );

            let stack_slot = self.builder.create_sized_stack_slot(stack_slot_data);
            self.variables.insert(stack_variable_id, stack_slot);
        }

        for (block_id, block) in self.function.blocks.iter() {
            self.declare_block(block_id, block);
        }

        for (block_id, block) in self.function.blocks.iter() {
            self.define_block(block_id, block);
        }

        self.builder.seal_all_blocks();
        self.builder.finalize(self.codegen.module.target_config());
    }
}

impl FunctionCodegen<'_, '_> {
    fn declare_block(&mut self, block_id: BlockId, block: &Block) {
        let codegen_block = self.builder.create_block();

        for input_value_id in &block.inputs {
            let input_type_id = self.function.values[*input_value_id];
            let input_type = self.codegen.type_of(input_type_id);

            let value = self.builder.append_block_param(codegen_block, input_type);
            self.values.insert(*input_value_id, value);
        }

        self.blocks.insert(block_id, codegen_block);
    }

    fn define_block(&mut self, block_id: BlockId, block: &Block) {
        let codegen_block = self.blocks[&block_id];

        self.builder.switch_to_block(codegen_block);

        for instruction in &block.instructions {
            self.visit_instruction(instruction);
        }

        self.visit_terminator(block.terminator.as_ref().expect("block must have a terminator!"));
    }

    #[allow(clippy::too_many_lines)]
    fn visit_instruction(&mut self, instruction: &Instruction) {
        let maybe_value_type = instruction
            .result
            .map(|it| &self.function.values[it])
            .map(|it| self.codegen.type_of(*it));

        let value = match &instruction.kind {
            InstructionKind::IntegerConstant(value) => {
                let value_type = maybe_value_type.expect("integer constants must have a value type");
                self.builder.ins().iconst(value_type, *value)
            }

            InstructionKind::DataConstant(bytes) => {
                let data_id = self
                    .codegen
                    .module
                    .declare_anonymous_data(false, false)
                    .expect("failed to declare data object");

                let mut data_description = DataDescription::new();
                data_description.define(bytes.clone().into_boxed_slice());

                self.codegen
                    .module
                    .define_data(data_id, &data_description)
                    .expect("failed to define data object");

                let global_value = self.codegen.module.declare_data_in_func(data_id, self.builder.func);
                let pointer_type = self.codegen.module.target_config().pointer_type();
                self.builder.ins().symbol_value(pointer_type, global_value)
            }

            InstructionKind::Load(pointer_value_id) => {
                let value_type = maybe_value_type.expect("load must have a value type");
                let pointer_value = self.values[pointer_value_id];

                self.builder
                    .ins()
                    .load(value_type, MemFlagsData::new(), pointer_value, 0)
            }

            InstructionKind::Store(pointer_value_id, value_id) => {
                let pointer_value = self.values[pointer_value_id];
                let value = self.values[value_id];

                self.builder.ins().store(MemFlagsData::new(), value, pointer_value, 0);

                return;
            }

            InstructionKind::Arithmetic { operation, left, right } => {
                let left_value_type_kind = self.codegen.types.get(self.function.values[*left]);

                let left = self.values[left];
                let right = self.values[right];

                match operation {
                    ArithmethicOperation::Add => self.builder.ins().iadd(left, right),
                    ArithmethicOperation::Subtract => self.builder.ins().isub(left, right),
                    ArithmethicOperation::Multiply => self.builder.ins().imul(left, right),
                    ArithmethicOperation::Divide => {
                        if matches!(left_value_type_kind, TypeKind::SignedInteger(_)) {
                            self.builder.ins().sdiv(left, right)
                        } else {
                            self.builder.ins().udiv(left, right)
                        }
                    }
                }
            }

            InstructionKind::Compare {
                comparison,
                left,
                right,
            } => {
                let left_value_type_kind = self.codegen.types.get(self.function.values[*left]);

                let condition = match comparison {
                    Comparison::EqualTo => IntCC::Equal,
                    Comparison::NotEqualTo => IntCC::NotEqual,
                    Comparison::GreaterThan => {
                        if left_value_type_kind.is_signed_integer() {
                            IntCC::SignedGreaterThan
                        } else {
                            IntCC::UnsignedGreaterThan
                        }
                    }
                    Comparison::LessThan => {
                        if left_value_type_kind.is_signed_integer() {
                            IntCC::SignedLessThan
                        } else {
                            IntCC::UnsignedLessThan
                        }
                    }
                    Comparison::GreaterThanOrEqualTo => {
                        if left_value_type_kind.is_signed_integer() {
                            IntCC::SignedGreaterThanOrEqual
                        } else {
                            IntCC::UnsignedGreaterThanOrEqual
                        }
                    }
                    Comparison::LessThanOrEqualTo => {
                        if left_value_type_kind.is_signed_integer() {
                            IntCC::SignedLessThanOrEqual
                        } else {
                            IntCC::UnsignedLessThanOrEqual
                        }
                    }
                };

                let left = self.values[left];
                let right = self.values[right];
                self.builder.ins().icmp(condition, left, right)
            }

            InstructionKind::Call { function_id, arguments } => {
                let cranelift_function_id = self.codegen.cranelift_function_ids[function_id];
                let function = self
                    .codegen
                    .module
                    .declare_func_in_func(cranelift_function_id, self.builder.func);

                let values = arguments.iter().map(|it| self.values[it]).collect::<Vec<_>>();

                let inst = self.builder.ins().call(function, &values);
                let results = self.builder.inst_results(inst);

                // if the instruction yields a value, then the function call must yield a result
                if instruction.result.is_some() {
                    *results.first().unwrap()
                } else {
                    return;
                }
            }

            InstructionKind::StackAddress(stack_variable_id) => {
                let stack_slot = self.variables[stack_variable_id];

                self.builder.ins().stack_addr(self.codegen.pointer_type, stack_slot, 0)
            }

            InstructionKind::FieldAddress { base, index } => {
                let base_pointer_type_id = self.function.values[*base];

                let TypeKind::Pointer(inner_type_id) = *self.codegen.types.get(base_pointer_type_id) else {
                    unreachable!("the base of a field address must be a pointer")
                };

                let TypeKind::Structure(structure_id) = *self.codegen.types.get(inner_type_id) else {
                    unreachable!("the base of a field address must point to a structure")
                };

                let structure = self.codegen.types.get_structure(structure_id);

                let layout = StructureLayout::new(self.codegen.types, structure);
                let offset = i64::from(layout.offsets[*index]);
                let base_pointer = self.values[base];

                self.builder.ins().iadd_imm_u(base_pointer, offset)
            }
        };

        if let Some(value_id) = instruction.result {
            self.values.insert(value_id, value);
        }
    }

    fn visit_terminator(&mut self, terminator: &Terminator) {
        match terminator {
            Terminator::Return(maybe_value_id) => {
                let mut return_values: Vec<Value> = Vec::new();

                if let Some(value_id) = maybe_value_id {
                    let value = self.values[value_id];
                    return_values.push(value);
                }

                self.builder.ins().return_(&return_values);
            }

            Terminator::Branch {
                condition,
                then_block,
                else_block,
            } => {
                let condition = self.values[condition];

                let then_block = self.blocks[then_block];
                let else_block = self.blocks[else_block];

                self.builder.ins().brif(condition, then_block, &[], else_block, &[]);
            }

            Terminator::Jump(block_id) => {
                let block = self.blocks[block_id];
                self.builder.ins().jump(block, &[]);
            }
        }
    }
}
