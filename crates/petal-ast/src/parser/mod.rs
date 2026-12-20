use petal_core::{Diagnostic, Span};
use petal_lexer::{Token, TokenKind};

use crate::{
    Expression, ExpressionId, ExpressionKind, FunctionId, LocalId, Statement, StatementKind, TypeDefinitionId,
    TypeExpression, TypeExpressionKind,
};

mod definition;
mod expression;
mod statement;

pub(super) struct Parser<'a, 'd> {
    source: &'a str,
    tokens: Vec<Token>,
    cursor: usize,

    /// The [`Vec`] of [`Diagnostic`]s to push to.
    diagnostics: &'d mut Vec<Diagnostic>,

    /// The ID of the next expression that is going to be allocated by the parser.
    pub expression_id: u32,

    /// The ID of the next function that is going to be allocated by the parser.
    pub function_id: u32,

    /// The ID of the next type definition that is going to be allocated by the parser.
    pub type_definition_id: u32,

    /// The ID of the next local that is going to be allocated by the parser.
    pub local_id: u32,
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
            type_definition_id: 0,
            local_id: 0,
        }
    }

    fn create_expr_id(&mut self) -> ExpressionId {
        let id = ExpressionId(self.expression_id);
        self.expression_id += 1;
        id
    }

    fn make_expr(&mut self, kind: ExpressionKind, span: Span) -> Expression {
        Expression {
            id: self.create_expr_id(),
            kind,
            span,
        }
    }

    // doesn't do much else, unlike the expression variant, but maybe we will have stmt ids in the future?
    #[allow(clippy::unused_self)]
    fn make_stmt(&mut self, kind: StatementKind, span: Span) -> Statement {
        Statement { kind, span }
    }

    fn create_local_id(&mut self) -> LocalId {
        let id = LocalId(self.local_id);
        self.local_id += 1;
        id
    }

    fn create_func_id(&mut self) -> FunctionId {
        let id = FunctionId(self.function_id);
        self.function_id += 1;
        id
    }

    fn create_type_definition_id(&mut self) -> TypeDefinitionId {
        let id = TypeDefinitionId(self.type_definition_id);
        self.type_definition_id += 1;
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

impl Parser<'_, '_> {
    fn parse_type_expression(&mut self) -> Option<TypeExpression> {
        if let Some(asterisk) = self.eat(TokenKind::Asterisk) {
            let inner = self.parse_type_expression()?;
            let span = asterisk.span.until(inner.span);

            return Some(TypeExpression {
                kind: TypeExpressionKind::Pointer(Box::new(inner)),
                span,
            });
        }

        let name_token = self.expect(TokenKind::Identifier)?;
        let name = name_token.span.slice(self.source).to_string();

        let generic_type_arguments = if self.is(TokenKind::LessThan) {
            self.parse_delimited(
                TokenKind::LessThan,
                TokenKind::GreaterThan,
                Some(TokenKind::Comma),
                Self::parse_type_expression,
            )?
            .0
        } else {
            Vec::new()
        };

        Some(TypeExpression {
            kind: TypeExpressionKind::Named {
                name,
                generic_type_arguments,
            },
            span: name_token.span,
        })
    }

    fn parse_delimited<T>(
        &mut self,
        open: TokenKind,
        close: TokenKind,
        separator: Option<TokenKind>,
        mut item_fn: impl FnMut(&mut Self) -> Option<T>,
    ) -> Option<(Vec<T>, Span)> {
        let open_token = self.expect(open)?;

        let mut items = Vec::new();
        while !self.is(close) {
            items.push(item_fn(self)?);

            if let Some(separator) = separator
                && self.eat(separator).is_none()
            {
                break;
            }
        }

        let close_token = self.expect(close)?;

        Some((items, open_token.span.until(close_token.span)))
    }
}
