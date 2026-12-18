pub mod id_vec;
pub mod instruction;
mod lower;
pub mod print;
pub mod program;

use std::collections::HashMap;

use petal_ast::{Definition, DefinitionKind, FunctionDefinition};
use petal_typecheck::TypecheckerResult;

use crate::{id_vec::Id, lower::IrFunctionBuilder};
pub use crate::{instruction::*, print::*, program::*};

pub fn lower(typechecker_result: &mut TypecheckerResult, definitions: &[Definition]) -> Program {
    let mut program = Program::default();

    let functions: Vec<&FunctionDefinition> = definitions
        .iter()
        .filter_map(|it| match &it.kind {
            DefinitionKind::Function(function) => Some(function),
            DefinitionKind::Type(_) => None,
        })
        .collect();

    let function_ids: HashMap<petal_ast::FunctionId, FunctionId> = functions
        .iter()
        .enumerate()
        .map(|(i, function)| (function.id, FunctionId::from_index(i)))
        .collect();

    for definition in definitions {
        match &definition.kind {
            DefinitionKind::Function(function_definition) => {
                let mut builder = IrFunctionBuilder::new(function_definition, &function_ids, typechecker_result);
                builder.visit();
                program.functions.push(builder.finish());
            }

            // Type definitions are not lowered into IR directly. The types that they define will be handled when
            // they are used.
            DefinitionKind::Type(_) => {}
        }
    }

    program
}
