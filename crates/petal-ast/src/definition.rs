use petal_core::Span;

use crate::{LocalId, TypeExpression, statement::Block};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Definition {
    pub kind: DefinitionKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefinitionKind {
    Function(FunctionDefinition),
    Type(TypeDefinition),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionDefinition {
    /// A unique ID for the function definition.
    pub id: FunctionId,

    /// The name of the function.
    pub name: String,

    pub generic_type_parameters: Vec<GenericTypeParameter>,

    /// The parameters of the function.
    pub parameters: Vec<FunctionParameter>,

    /// The return type of the function.
    pub return_type: Option<TypeExpression>,

    /// The body of the function.
    pub body: Block,

    pub is_external: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenericTypeParameter {
    pub name: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionParameter {
    /// The ID of the local being declared.
    pub local_id: LocalId,

    /// The name of the parameter.
    pub name: String,

    /// The type of the parameter.
    pub r#type: TypeExpression,
}

/// A unique identifier assigned to a function.
///
/// IDs are allocated by the parser, starting from zero for each parse, so they can be used to index into a table
/// sized by [`crate::ParseResult::function_count`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FunctionId(pub(crate) u32);

impl FunctionId {
    /// Return the index of this ID, for use in tables indexed by [`FunctionId`].
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeDefinition {
    pub id: TypeDefinitionId,
    pub name: String,
    pub generic_type_parameters: Vec<GenericTypeParameter>,
    pub kind: TypeDefinitionKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TypeDefinitionId(pub(crate) u32);

impl TypeDefinitionId {
    /// Return the index of this ID, for use in tables indexed by [`TypeDefinitionId`].
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeDefinitionKind {
    Structure(StructureTypeDefinition),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructureTypeDefinition {
    pub fields: Vec<StructureTypeField>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructureTypeField {
    pub name: String,
    pub r#type: TypeExpression,
    pub span: Span,
}
