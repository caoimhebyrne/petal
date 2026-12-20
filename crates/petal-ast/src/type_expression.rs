use petal_core::Span;

/// A reference to a named type in the source code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeExpression {
    pub name: String,
    pub generic_type_arguments: Vec<TypeExpression>,
    pub span: Span,
}
