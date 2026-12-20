use petal_ast::{FunctionId, LocalId};

use crate::{TypeId, Types};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Signature {
    /// The ID of the function.
    pub function_id: FunctionId,

    /// The name of the function.
    pub name: String,

    /// The parameters of the function.
    pub parameters: Vec<Parameter>,

    /// The type that the function returns.
    pub return_type: TypeId,

    pub generic_type_parameter_count: usize,
}

impl Signature {
    /// Returns the signature with its generic types replaced by the provided type arguments.
    #[must_use]
    pub fn with_type_arguments(mut self, types: &mut Types, type_arguments: &[TypeId]) -> Self {
        self.return_type = types.substitute_generic_type(self.return_type, type_arguments);

        for parameter in &mut self.parameters {
            parameter.r#type = types.substitute_generic_type(parameter.r#type, type_arguments);
        }

        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Parameter {
    /// The ID of the local being declared.
    pub local_id: LocalId,

    /// The name of the parameter.
    pub name: String,

    /// The type of the parameter's value.
    pub r#type: TypeId,
}
