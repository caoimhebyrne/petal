use petal_core::Span;

/// A reference to a named type in the source code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeExpression {
    pub kind: TypeExpressionKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeExpressionKind {
    Named {
        name: String,
        generic_type_arguments: Vec<TypeExpression>,
    },
    Pointer(Box<TypeExpression>),
}
