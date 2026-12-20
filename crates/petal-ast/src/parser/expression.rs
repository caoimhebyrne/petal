use petal_lexer::{KeywordKind, Token, TokenKind};

use crate::{
    BinaryOperation, Expression, ExpressionKind, FieldAccess, FunctionCall, Operator, StructureInitialization,
    parser::Parser,
};

impl Parser<'_, '_> {
    pub(super) fn parse_expression(&mut self) -> Option<Expression> {
        self.parse_expression_bp(0)
    }

    fn parse_expression_bp(&mut self, min_bp: u8) -> Option<Expression> {
        let mut left = self.parse_primary()?;

        while let Some(kind) = self.nth(0) {
            // a function call is a post-fix operator, but doesn't fit into the whole "binary operation" concept.
            if kind == TokenKind::OpenParen || self.is_generic_call() {
                left = self.parse_function_call(left)?;
                continue;
            }

            if kind == TokenKind::Period {
                left = self.parse_field_access(left)?;
                continue;
            }

            let Some(operator) = self.peek_binary_operator() else {
                break;
            };

            let (left_bp, right_bp) = operator.binding_power();
            if left_bp < min_bp {
                break;
            }

            self.next();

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

    /// Returns whether the parser is at the type arguments of a function call, e.g. `<A, B>(`.
    fn is_generic_call(&self) -> bool {
        if !self.is(TokenKind::LessThan) {
            return false;
        }

        let mut n = 1;
        while self.nth(n) == Some(TokenKind::Identifier) {
            n += 1;

            if self.nth(n) != Some(TokenKind::Comma) {
                break;
            }

            n += 1;
        }

        self.nth(n) == Some(TokenKind::GreaterThan) && self.nth(n + 1) == Some(TokenKind::OpenParen)
    }

    fn peek_binary_operator(&self) -> Option<Operator> {
        let operator = match self.nth(0)? {
            TokenKind::Plus => Operator::Add,
            TokenKind::Hyphen => Operator::Subtract,
            TokenKind::Asterisk => Operator::Multiply,
            TokenKind::Slash => Operator::Divide,

            TokenKind::DoubleEquals => Operator::Equals,
            TokenKind::NotEquals => Operator::NotEquals,
            TokenKind::LessThan => Operator::LessThan,
            TokenKind::LessThanEqualTo => Operator::LessThanOrEqualTo,
            TokenKind::GreaterThan => Operator::GreaterThan,
            TokenKind::GreaterThanEqualTo => Operator::GreaterThanOrEqualTo,

            _ => return None,
        };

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

            TokenKind::String => self.parse_string(token),

            TokenKind::UnterminatedString => self.error(token.span, "unterminated string literal"),

            TokenKind::OpenBrace => self.parse_structure_initialization(),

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

    fn parse_string(&mut self, token: Token) -> Option<Expression> {
        // the token's span includes the surrounding quotes, but they aren't part of the value.
        let string = token.span.slice(self.source);
        let contents = &string[1..string.len() - 1];

        let mut value = String::with_capacity(contents.len());
        let mut chars = contents.chars();

        while let Some(char) = chars.next() {
            if char != '\\' {
                value.push(char);
                continue;
            }

            let escaped = chars.next().expect("lexer should not end a string after a backslash");
            value.push(match escaped {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                '0' => '\0',
                '\\' | '"' => escaped,
                _ => {
                    return self.error(
                        token.span,
                        format!("unknown escape sequence '\\{escaped}' in string literal"),
                    );
                }
            });
        }

        Some(self.make_expr(ExpressionKind::StringLiteral(value), token.span))
    }

    fn parse_structure_initialization(&mut self) -> Option<Expression> {
        self.cursor -= 1;

        let (fields, span) = self.parse_delimited(
            TokenKind::OpenBrace,
            TokenKind::CloseBrace,
            Some(TokenKind::Comma),
            Self::parse_structure_initialization_field,
        )?;

        Some(self.make_expr(
            ExpressionKind::StructureInitialization(StructureInitialization {
                // fixme: the intermediate vec is kinda wasteful
                fields: fields.into_iter().collect(),
            }),
            span,
        ))
    }

    fn parse_structure_initialization_field(&mut self) -> Option<(String, Expression)> {
        self.expect(TokenKind::Period)?;

        let name_token = self.expect(TokenKind::Identifier)?;
        let name = name_token.span.slice(self.source).to_string();

        self.expect(TokenKind::Equals)?;

        let value = self.parse_expression()?;

        Some((name, value))
    }

    fn parse_field_access(&mut self, receiver: Expression) -> Option<Expression> {
        self.expect(TokenKind::Period)?;

        let name_token = self.expect(TokenKind::Identifier)?;
        let name = name_token.span.slice(self.source).to_string();
        let span = receiver.span.until(name_token.span);

        Some(self.make_expr(
            ExpressionKind::FieldAccess(FieldAccess {
                receiver: receiver.into(),
                name,
            }),
            span,
        ))
    }

    /// Parse a function call expression at the parser's current position.
    pub(super) fn parse_function_call(&mut self, callee: Expression) -> Option<Expression> {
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

        let (arguments, span) = self.parse_delimited(
            TokenKind::OpenParen,
            TokenKind::CloseParen,
            Some(TokenKind::Comma),
            Self::parse_expression,
        )?;

        let span = callee.span.until(span);

        Some(self.make_expr(
            ExpressionKind::FunctionCall(FunctionCall {
                callee: Box::new(callee),
                generic_type_arguments,
                arguments,
            }),
            span,
        ))
    }
}
