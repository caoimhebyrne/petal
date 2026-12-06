use petal_lexer::{KeywordKind, Token, TokenKind};
use petal_span::Span;

use crate::{BinaryOperation, Expression, ExpressionKind, FunctionCall, Operator, parser::Parser};

impl Parser<'_, '_> {
    pub(super) fn parse_expression(&mut self) -> Option<Expression> {
        self.parse_expression_bp(0)
    }

    fn parse_expression_bp(&mut self, min_bp: u8) -> Option<Expression> {
        let mut left = self.parse_primary()?;

        while let Some(kind) = self.nth(0) {
            // a function call is a post-fix operator, but doesn't fit into the whole "binary operation" concept.
            if kind == TokenKind::OpenParen {
                let (function_call, span) = self.parse_function_call(left)?;
                left = self.make_expr(ExpressionKind::FunctionCall(function_call), span);
                continue;
            }

            let Some(operator) = self.parse_binary_operator() else {
                break;
            };

            let (left_bp, right_bp) = operator.binding_power();
            if left_bp < min_bp {
                break;
            }

            let right = self.parse_expression_bp(right_bp)?;
            let span = left.span.until(right.span);

            left = self.make_expr(
                ExpressionKind::BinaryOperation(BinaryOperation {
                    left: Box::new(left),
                    operator,
                    right: Box::new(right),
                }),
                span,
            );
        }

        Some(left)
    }

    fn parse_binary_operator(&mut self) -> Option<Operator> {
        let operator = match self.nth(0)? {
            TokenKind::Plus => Operator::Add,
            TokenKind::Hyphen => Operator::Subtract,
            TokenKind::Asterisk => Operator::Multiply,
            TokenKind::Slash => Operator::Divide,

            // fixme: TokenKind::DoubleEquals?
            TokenKind::Equals if self.nth(1) == Some(TokenKind::Equals) => {
                self.next();
                Operator::Equals
            }

            // fixme: TokenKind::NotEquals
            TokenKind::ExclamationMark if self.nth(1) == Some(TokenKind::Equals) => {
                self.next();
                Operator::NotEquals
            }

            _ => return None,
        };

        self.next();

        Some(operator)
    }

    fn parse_primary(&mut self) -> Option<Expression> {
        let token = self.tokens.get(self.cursor).copied()?;
        self.next();

        match token.kind {
            TokenKind::Number => self.parse_number(token),

            TokenKind::Identifier => {
                let identifier = token.span.slice(self.source);
                Some(self.make_expr(ExpressionKind::IdentifierReference(identifier.to_string()), token.span))
            }

            TokenKind::Keyword(KeywordKind::True) => {
                Some(self.make_expr(ExpressionKind::BooleanLiteral(true), token.span))
            }

            TokenKind::Keyword(KeywordKind::False) => {
                Some(self.make_expr(ExpressionKind::BooleanLiteral(false), token.span))
            }

            TokenKind::OpenParen => {
                let inner = self.parse_expression()?;
                self.expect(TokenKind::CloseParen)?;
                Some(inner)
            }

            _ => self.error(
                token.span,
                format!("unable to parse expression from token: '{token:?}'"),
            ),
        }
    }

    /// Parse a number expression at the parser's current position.
    fn parse_number(&mut self, token: Token) -> Option<Expression> {
        let string = token.span.slice(self.source);

        let is_float = string.contains('.');
        if is_float {
            return self.error(token.span, "floating point number literals are not supported yet");
        }

        let Ok(int) = string.parse::<i64>() else {
            return self.error(token.span, "number literal '{string}' could not be parsed into an i64");
        };

        Some(self.make_expr(ExpressionKind::IntegerLiteral(int), token.span))
    }

    /// Parse a function call expression at the parser's current position.
    pub(super) fn parse_function_call(&mut self, callee: Expression) -> Option<(FunctionCall, Span)> {
        let (arguments, span) = self.parse_delimited(
            TokenKind::OpenParen,
            TokenKind::CloseParen,
            Some(TokenKind::Comma),
            Self::parse_expression,
        )?;

        let span = callee.span.until(span);

        Some((
            FunctionCall {
                callee: Box::new(callee),
                arguments,
            },
            span,
        ))
    }
}
