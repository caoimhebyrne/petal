use petal_span::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expression {
    IntegerLiteral {
        id: ExpressionId,
        value: i64,
        span: Span,
    },
    IdentifierReference {
        id: ExpressionId,
        value: String,
        span: Span,
    },
    FunctionCall(FunctionCall),
}

impl Expression {
    /// Return the [`Span`] that corresponds to the expresion.
    pub fn span(&self) -> Span {
        match self {
            Self::IntegerLiteral { span, .. } | Self::IdentifierReference { span, .. } => *span,
            Self::FunctionCall(function_call) => function_call.span,
        }
    }

    /// Return the [`ExpressionId`] for this expression.
    pub fn id(&self) -> ExpressionId {
        match self {
            Self::IntegerLiteral { id, .. } | Self::IdentifierReference { id, .. } => *id,
            Self::FunctionCall(function_call) => function_call.id,
        }
    }
}

/// A function call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionCall {
    /// A unique ID for the expression.
    pub id: ExpressionId,

    /// The name of the function being called.
    pub name: String,

    /// The values being passed as arguments to the function.
    pub arguments: Vec<Expression>,

    /// The [`Span`] that the function call covers.
    pub span: Span,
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
