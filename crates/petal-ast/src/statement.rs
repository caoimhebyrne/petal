use petal_span::Span;

use crate::{Expression, TypeExpression};

/// A statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Statement {
    Return(ReturnStatement),
    VariableDeclaration(VariableDeclarationStatement),
}

impl Statement {
    /// Return the [`Span`] that this statement covers.
    pub fn span(&self) -> Span {
        match self {
            Statement::Return(return_statement) => return_statement.span,
            Statement::VariableDeclaration(variable_declaration_statement) => variable_declaration_statement.span,
        }
    }
}

/// Returns a value from a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReturnStatement {
    /// The value being returned.
    pub value: Option<Expression>,

    /// The [`Span`] within the source code that this [`ReturnStatement`] was at.
    pub span: Span,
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

    /// The [`Span`] that the variable declaration covers.
    pub span: Span,
}

/// A block of [`Statement`]s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// The [`Statement`]s in this block.
    pub statements: Vec<Statement>,

    /// The [`Span`] that the block covers.
    pub span: Span,
}
