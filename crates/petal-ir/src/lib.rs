mod instances;
pub mod instruction;
mod lower;
pub mod print;
pub mod program;

use std::collections::HashMap;

use petal_ast::{Definition, DefinitionKind, FunctionDefinition};
use petal_typecheck::TypecheckerResult;

use crate::{instances::Instances, lower::IrFunctionBuilder};
pub use crate::{instruction::*, print::*, program::*};

pub fn lower(typechecker_result: &mut TypecheckerResult, definitions: &[Definition]) -> Program {
    let mut program = Program::default();
    let mut instances = Instances::default();
    let mut functions: HashMap<petal_ast::FunctionId, &FunctionDefinition> = HashMap::new();

    for definition in definitions {
        let DefinitionKind::Function(function) = &definition.kind else {
            continue;
        };

        functions.insert(function.id, function);
        if function.generic_type_parameters.is_empty() {
            instances.get_or_queue((function.id, Vec::new()));
        }
    }

    while let Some((function_id, type_arguments)) = instances.queue.pop_front() {
        let function = functions[&function_id];
        let mut builder = IrFunctionBuilder::new(function, type_arguments, &mut instances, typechecker_result);
        builder.visit();
        program.functions.push(builder.finish());
    }

    program
}
