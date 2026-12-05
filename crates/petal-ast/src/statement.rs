use petal_span::Span;

use crate::{Expression, TypeExpression};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    pub kind: StatementKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatementKind {
    Return(Option<Expression>),
    VariableDeclaration(VariableDeclarationStatement),
}

/// Declares a variable with an initial value within a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableDeclarationStatement {
    /// The name of the variable being declared.
    pub name: String,

    /// The type of the variable's value.
    pub r#type: TypeExpression,

    /// The initial value being assigned to the variable.
    pub value: Expression,
}

/// A block of [`Statement`]s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// The [`Statement`]s in this block.
    pub statements: Vec<Statement>,

    /// The [`Span`] that the block covers.
    pub span: Span,
}
