use petal_lexer::TokenKind;
use petal_span::Span;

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
    IdentifierReference(String),
    FunctionCall(FunctionCall),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionCall {
    pub callee: Box<Expression>,
    pub arguments: Vec<Expression>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinaryOperation {
    pub left: Box<Expression>,
    pub operator: Operator,
    pub right: Box<Expression>,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl Operator {
    pub fn from_token(kind: TokenKind) -> Option<Self> {
        Some(match kind {
            TokenKind::Plus => Operator::Add,
            TokenKind::Hyphen => Operator::Subtract,
            TokenKind::Asterisk => Operator::Multiply,
            TokenKind::Slash => Operator::Divide,
            _ => return None,
        })
    }

    pub fn binding_power(self) -> (u8, u8) {
        match self {
            Self::Add | Self::Subtract => (1, 2),
            Self::Multiply | Self::Divide => (3, 4),
        }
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
