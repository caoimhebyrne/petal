use petal_diagnostic::{Diagnostic, DiagnosticSeverity};
use petal_lexer::{Token, TokenKind};
use petal_span::Span;

use crate::{Definition, ExpressionId, FunctionId};

mod definition;
mod expression;
mod statement;

struct Parser<'a, 'd> {
    source: &'a str,
    tokens: Vec<Token>,
    cursor: usize,

    /// The [`Vec`] of [`Diagnostic`]s to push to.
    diagnostics: &'d mut Vec<Diagnostic>,

    /// The ID of the next expression that is going to be allocated by the parser.
    expression_id: u32,

    /// The ID of the next function that is going to be allocated by the parser.
    function_id: u32,
}

impl<'a, 'd> Parser<'a, 'd> {
    /// Create a new [`Parser`] consuming the provided [`Iterator`] of [`Token`]s.
    pub fn new(source: &'a str, tokens: Vec<Token>, diagnostics: &'d mut Vec<Diagnostic>) -> Self {
        Self {
            source,
            tokens,
            cursor: 0,
            diagnostics,
            expression_id: 0,
            function_id: 0,
        }
    }

    /// Allocates a new expression ID.
    fn create_expr_id(&mut self) -> ExpressionId {
        let id = ExpressionId(self.expression_id);
        self.expression_id += 1;
        id
    }

    /// Allocates a new function ID.
    fn create_func_id(&mut self) -> FunctionId {
        let id = FunctionId(self.function_id);
        self.function_id += 1;
        id
    }
}

impl Parser<'_, '_> {
    /// Returns the [`TokenKind`] which is `n` tokens from the current position.
    fn nth(&self, n: usize) -> Option<TokenKind> {
        self.tokens.get(self.cursor + n).map(|it| it.kind)
    }

    /// Returns whether the token at the current position is equal to `kind`.
    fn is(&self, kind: TokenKind) -> bool {
        self.nth(0) == Some(kind)
    }

    /// Returns the [`Token`] at the lexer's current position, if it is of the provided `kind`.
    /// If the token does not have a matching kind, no diagnostic will be emitted.
    fn eat(&mut self, kind: TokenKind) -> Option<Token> {
        self.tokens
            .get(self.cursor)
            .take_if(|it| it.kind == kind)
            .inspect(|_| self.cursor += 1)
            .copied()
    }

    /// Returns the [`Token`] at the lexer's current position, if it is of the provided `kind`.
    /// If the token does not have a matching kind, a diagnostic will be emitted.
    fn expect(&mut self, kind: TokenKind) -> Option<Token> {
        let Some(token) = self.tokens.get(self.cursor) else {
            return self.error(
                // we don't have a token, so we've reached the end of the file. we must use the position of the last
                // token that we parsed, or just the start of the file (it's empty).
                self.tokens.last().map_or_default(|it| it.span),
                format!("expected {kind} but reached the end of the file"),
            );
        };

        self.cursor += 1;

        if token.kind != kind {
            return self.error(token.span, format!("expected {} but got {}", kind, token.kind));
        }

        Some(*token)
    }

    /// Advances the cursor by one.
    fn next(&mut self) {
        self.cursor += 1;
    }

    /// Emits an error diagnostic at the provided `span` with the `msg`.
    fn error<T>(&mut self, span: Span, message: impl Into<String>) -> Option<T> {
        self.diagnostics.push(Diagnostic::error(span, message));
        None
    }
}

/// The result of calling [`parse`].
#[derive(Default)]
pub struct ParseResult {
    /// The definitions parsed from the source.
    pub definitions: Vec<Definition>,

    /// The diagnostics produced while parsing the source.
    pub diagnostics: Vec<Diagnostic>,

    /// The number of expressions that the parser allocated.
    pub expression_count: u32,

    /// The number of functions that the parser created.
    pub function_count: u32,
}

impl ParseResult {
    /// Return whether the parsing can continue (i.e. whether there are any error diagnostics in the result).
    pub fn can_continue(&self) -> bool {
        self.diagnostics
            .iter()
            .all(|it| it.severity != DiagnosticSeverity::Error)
    }
}

/// Parse definitions from the provided [`Iterator`] of [`Token`]s.
pub fn parse(source: &str, tokens: Vec<Token>) -> ParseResult {
    let mut result = ParseResult::default();

    let mut parser = Parser::new(source, tokens, &mut result.diagnostics);
    while let Some(definition) = parser.parse_definition() {
        result.definitions.push(definition);
    }

    result.expression_count = parser.expression_id;
    result.function_count = parser.function_id;
    result
}
