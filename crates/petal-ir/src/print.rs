use std::fmt::Display;

use petal_typecheck::{TypeId, TypeKind, Types};

use crate::Program;

pub struct ProgramPrinter<'a> {
    pub program: &'a Program,
    pub types: &'a Types,
}

impl ProgramPrinter<'_> {
    fn type_name(&self, type_id: TypeId) -> String {
        match *self.types.get(type_id) {
            TypeKind::Pointer(inner) => format!("ptr.{}", self.type_name(inner)),
            TypeKind::Structure(id) => self.types.get_structure(id).name.clone(),
            kind => kind.to_string(),
        }
    }
}

impl Display for ProgramPrinter<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (id, function) in self.program.functions.iter() {
            writeln!(f, "# {}", function.name)?;
            writeln!(f, "{id} -> {} {{", self.type_name(function.return_type_id))?;

            for (id, r#type) in function.stack_variables.iter() {
                writeln!(f, "    {id}: {}", self.type_name(*r#type))?;
            }

            for (id, block) in function.blocks.iter() {
                write!(f, "{id}(")?;
                for (index, input) in block.inputs.iter().enumerate() {
                    if index > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{input}: {}", self.type_name(function.values[*input]))?;
                }
                writeln!(f, "):")?;

                for instruction in &block.instructions {
                    write!(f, "    ")?;
                    if let Some(result) = instruction.result {
                        write!(f, "{result}: {} = ", self.type_name(function.values[result]))?;
                    }
                    writeln!(f, "{}", instruction.kind)?;
                }

                match &block.terminator {
                    Some(terminator) => writeln!(f, "    {terminator}")?,
                    None => writeln!(f, "    <missing terminator>")?,
                }
            }

            writeln!(f, "}}")?;
        }

        Ok(())
    }
}
