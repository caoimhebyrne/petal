use petal_ast::{FunctionId, LocalId};

use crate::TypeId;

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
