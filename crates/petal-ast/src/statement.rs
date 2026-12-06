use petal_span::Span;

use crate::{Expression, TypeExpression};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    pub kind: StatementKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatementKind {
    Assignment(AssignmentStatement),
    Expression(Expression),
    If(IfStatement),
    While(WhileStatement),
    Return(Option<Expression>),
    VariableDeclaration(VariableDeclarationStatement),
}

impl StatementKind {
    pub fn requires_semicolon(&self) -> bool {
        !matches!(self, Self::If(_) | Self::While(_))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssignmentStatement {
    pub target: Expression,
    pub value: Expression,
}

/// Declares a variable with an initial value within a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableDeclarationStatement {
    /// The ID of the local being declared.
    pub local_id: LocalId,

    /// The name of the variable being declared.
    pub name: String,

    /// The type of the variable's value.
    pub r#type: TypeExpression,

    /// The initial value being assigned to the variable.
    pub value: Expression,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IfStatement {
    pub condition: Expression,
    pub then_block: Block,
    pub else_block: Option<Block>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WhileStatement {
    pub condition: Expression,
    pub block: Block,
}

/// A block of [`Statement`]s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// The [`Statement`]s in this block.
    pub statements: Vec<Statement>,

    /// The [`Span`] that the block covers.
    pub span: Span,
}

/// A unique identifier assigned to a statement which binds a local variable.
///
/// IDs are allocated by the parser, starting from zero for each parse, so they can be used to index into a table
/// sized by [`crate::ParseResult::locals_count`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LocalId(pub(crate) u32);

impl LocalId {
    /// Return the index of this ID, for use in tables indexed by [`LocalId`].
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}
