use std::collections::HashMap;

use petal_core::Span;

use crate::TypeExpression;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expression {
    pub id: ExpressionId,
    pub kind: ExpressionKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpressionKind {
    BinaryOperation(BinaryOperation),
    BooleanLiteral(bool),
    IntegerLiteral(i64),
    StringLiteral(String),
    IdentifierReference(String),
    FunctionCall(FunctionCall),
    StructureInitialization(StructureInitialization),
    FieldAccess(FieldAccess),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionCall {
    pub callee: Box<Expression>,
    pub arguments: Vec<Expression>,
    pub generic_type_arguments: Vec<TypeExpression>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinaryOperation {
    pub left: Box<Expression>,
    pub operator: Operator,
    pub right: Box<Expression>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructureInitialization {
    pub fields: HashMap<String, Expression>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldAccess {
    pub receiver: Box<Expression>,
    pub name: String,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,

    Equals,
    NotEquals,
    LessThan,
    LessThanOrEqualTo,
    GreaterThan,
    GreaterThanOrEqualTo,
}

impl Operator {
    pub fn binding_power(self) -> (u8, u8) {
        match self {
            Self::Add | Self::Subtract => (3, 4),
            Self::Multiply | Self::Divide => (5, 6),

            Self::Equals
            | Self::NotEquals
            | Self::LessThan
            | Self::LessThanOrEqualTo
            | Self::GreaterThan
            | Self::GreaterThanOrEqualTo => (1, 2),
        }
    }

    pub fn is_comparison(self) -> bool {
        matches!(
            self,
            Self::Equals
                | Self::NotEquals
                | Self::LessThan
                | Self::LessThanOrEqualTo
                | Self::GreaterThan
                | Self::GreaterThanOrEqualTo
        )
    }
}

/// A unique identifier assigned to an expression.
///
/// IDs are allocated by the parser, starting from zero for each parse, so they can be used to index into a table
/// sized by [`crate::ParseResult::expression_count`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExpressionId(pub(crate) u32);

impl ExpressionId {
    /// Return the index of this ID, for use in tables indexed by [`ExpressionId`].
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}
