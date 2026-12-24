use std::fmt::Display;

use petal_typecheck::Types;

use crate::Program;

pub struct ProgramPrinter<'a> {
    pub program: &'a Program,
    pub types: &'a Types,
}

impl Display for ProgramPrinter<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (id, function) in self.program.functions.iter() {
            writeln!(f, "# {}", function.name)?;
            writeln!(f, "{id} -> {} {{", self.types.display(function.return_type_id))?;

            for (id, r#type) in function.stack_variables.iter() {
                writeln!(f, "    {id}: {}", self.types.display(*r#type))?;
            }

            for (id, block) in function.blocks.iter() {
                write!(f, "{id}(")?;
                for (index, input) in block.inputs.iter().enumerate() {
                    if index > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{input}: {}", self.types.display(function.values[*input]))?;
                }
                writeln!(f, "):")?;

                for instruction in &block.instructions {
                    write!(f, "    ")?;
                    if let Some(result) = instruction.result {
                        write!(f, "{result}: {} = ", self.types.display(function.values[result]))?;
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
