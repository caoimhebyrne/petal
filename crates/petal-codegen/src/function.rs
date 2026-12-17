use std::collections::HashMap;

use cranelift::{
    codegen::ir::InstBuilder,
    frontend::{self, Variable},
    module::{FuncId, Module},
    object,
};
use petal_ast::{FunctionDefinition, FunctionId, LocalId};
use petal_typecheck::TypecheckerResult;

use crate::Codegen;

pub(crate) struct FunctionCodegen<'a> {
    pub(crate) builder: frontend::FunctionBuilder<'a>,
    pub(crate) check_result: &'a TypecheckerResult,
    pub(crate) func_ids: &'a HashMap<FunctionId, FuncId>,
    pub(crate) locals: HashMap<LocalId, Variable>,
    pub(crate) module: &'a mut object::ObjectModule,
}

impl FunctionCodegen<'_> {
    pub(crate) fn build(mut self, function: &FunctionDefinition) {
        let entry_block = self.builder.create_block();
        self.builder.append_block_params_for_function_params(entry_block);
        self.builder.switch_to_block(entry_block);

        let check_result = self.check_result;
        let signature = &check_result.function_signatures[&function.id];

        for (index, parameter) in signature.parameters.iter().enumerate() {
            let r#type = Codegen::type_of(self.module, check_result, parameter.r#type);
            let variable = self.builder.declare_var(r#type);
            let value = self.builder.block_params(entry_block)[index];
            self.builder.def_var(variable, value);
            self.locals.insert(parameter.local_id, variable);
        }

        for statement in &function.body.statements {
            // Anything after a terminator (e.g. `return`) is unreachable, and cranelift does not allow instructions to
            // be added to a block that has already been terminated.
            if self.is_terminated() {
                break;
            }

            self.visit_statement(statement);
        }

        // Void functions are allowed to omit a trailing `return`. The typechecker ensures that non-void functions
        // always return a value, so this will never be reached for them.
        if !self.is_terminated() {
            self.builder.ins().return_(&[]);
        }

        // fixme: each block should be sealed before we get here, whenever we switch to a new block, it should seal the
        //        last?
        self.builder.seal_all_blocks();
        self.builder.finalize(self.module.target_config());
    }

    /// Return whether the current block ends in a terminator (e.g. `return`).
    pub(crate) fn is_terminated(&self) -> bool {
        let Some(block) = self.builder.current_block() else {
            return false;
        };

        self.builder
            .func
            .layout
            .last_inst(block)
            .is_some_and(|inst| self.builder.func.dfg.insts[inst].opcode().is_terminator())
    }
}
