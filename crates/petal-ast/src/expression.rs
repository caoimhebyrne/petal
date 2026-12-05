use petal_span::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expression {
    pub id: ExpressionId,
    pub kind: ExpressionKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpressionKind {
    IntegerLiteral(i64),
    IdentifierReference(String),
    FunctionCall(FunctionCall),
}

/// A function call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionCall {
    /// The name of the function being called.
    pub name: String,

    /// The values being passed as arguments to the function.
    pub arguments: Vec<Expression>,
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
