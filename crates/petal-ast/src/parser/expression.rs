use petal_lexer::{Token, TokenKind};

use crate::{Expression, FunctionCall, parser::Parser};

impl Parser<'_, '_> {
    /// Parse an expression at the parser's current position.
    pub(super) fn parse_expression(&mut self) -> Option<Expression> {
        let token = self.tokens.get(self.cursor).copied()?;

        match token.kind {
            TokenKind::Number => self.parse_number(),

            TokenKind::Identifier => {
                self.next();

                if self.is(TokenKind::OpenParen) {
                    self.parse_function_call(token)
                } else {
                    let identifier = token.span.slice(self.source);
                    Some(Expression::IdentifierReference {
                        id: self.create_expr_id(),
                        value: identifier.to_string(),
                        span: token.span,
                    })
                }
            }

            _ => {
                self.next();
                self.error(
                    token.span,
                    format!("unable to parse expression from token: '{token:?}'"),
                )
            }
        }
    }

    /// Parse a number expression at the parser's current position.
    fn parse_number(&mut self) -> Option<Expression> {
        let token = self.expect(TokenKind::Number)?;
        let string = token.span.slice(self.source);

        let is_float = string.contains('.');
        if is_float {
            return self.error(token.span, "floating point number literals are not supported yet");
        }

        let Ok(int) = string.parse::<i64>() else {
            return self.error(token.span, "number literal '{string}' could not be parsed into an i64");
        };

        Some(Expression::IntegerLiteral {
            id: self.create_expr_id(),
            value: int,
            span: token.span,
        })
    }

    /// Parse a function call expression at the parser's current position.
    fn parse_function_call(&mut self, identifier_token: Token) -> Option<Expression> {
        let identifier = identifier_token.span.slice(self.source);

        self.expect(TokenKind::OpenParen)?;

        let mut arguments: Vec<Expression> = Vec::new();

        let close_paren_token = loop {
            if let Some(token) = self.eat(TokenKind::CloseParen) {
                break token;
            }

            arguments.push(self.parse_expression()?);

            // If there's no comma after an argument, then the argument list must end here.
            if self.eat(TokenKind::Comma).is_none() {
                break self.expect(TokenKind::CloseParen)?;
            }
        };

        let span = identifier_token.span.until(close_paren_token.span);

        Some(Expression::FunctionCall(FunctionCall {
            id: self.create_expr_id(),
            name: identifier.to_string(),
            arguments,
            span,
        }))
    }
}
