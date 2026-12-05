mod definition;
mod expression;
mod statement;
mod type_expression;

pub use definition::*;
pub use expression::*;
use petal_diagnostic::{Diagnostic, DiagnosticSeverity};
use petal_lexer::{Cursor, Token, TokenCursor, TokenKind};
use petal_span::Span;
pub use statement::*;
pub use type_expression::*;

struct Parser<'a, 'd> {
    source: &'a str,

    /// The iterator to consume tokens from.
    cursor: TokenCursor<'a>,

    /// The [`Vec`] of [`Diagnostic`]s to push to.
    diagnostics: &'d mut Vec<Diagnostic>,

    /// The ID of the next expression that is going to be allocated by the parser.
    expression_id: u32,

    /// The ID of the next function that is going to be allocated by the parser.
    function_id: u32,
}

impl<'a, 'd> Parser<'a, 'd> {
    /// Create a new [`Parser`] consuming the provided [`Iterator`] of [`Token`]s.
    pub fn new(
        source: &'a str,
        tokens: impl Iterator<Item = Token> + 'a,
        diagnostics: &'d mut Vec<Diagnostic>,
    ) -> Self {
        Self {
            source,
            cursor: TokenCursor::new(tokens, /* skip_comments */ true),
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
    /// Expects a token of a certain kind to be at the parser's current position. If the token matches the expected
    /// kind, it will be consumed.
    ///
    /// If the token at the parser's current position does not match the expected kind, an error diagnostic will be
    /// produced, and [`None`] will be returned.
    fn expect(&mut self, kind: TokenKind) -> Option<Token> {
        let Some(token) = self.cursor.peek() else {
            // TODO: use the last span that we visited
            self.diagnostics.push(Diagnostic::error(
                Span::default(),
                format!("expected token '{kind:?}' but reached the end of the file"),
            ));

            return None;
        };

        if token.kind != kind {
            self.diagnostics.push(Diagnostic::error(
                token.span,
                format!("expected token '{kind:?}' but got '{:?}'", token.kind),
            ));

            return None;
        }

        self.cursor.consume()
    }

    /// Consumes the token at the parser's current position if it is of the provided kind, returning [`None`] (without
    /// producing a diagnostic) otherwise.
    fn consume_if(&mut self, kind: TokenKind) -> Option<Token> {
        if self.cursor.peek()?.kind != kind {
            return None;
        }

        self.cursor.consume()
    }
}

impl Parser<'_, '_> {
    /// Return the definition at the parser's current position, advancing its cursor.
    pub fn next_definition(&mut self) -> Option<Definition> {
        // If we have reached the end of the stream, then there is nothing else to parse.
        self.cursor.peek()?;

        // TODO: If `None` is returned from this, we should consume tokens until we reach a token that is valid for a
        //       definition (i.e. in this case, another `func` keyword).
        self.next_function_definition().map(Definition::Function)
    }

    /// Parse a function definition at the parser's current position.
    fn next_function_definition(&mut self) -> Option<FunctionDefinition> {
        // The first token must be an identifier of `func`.
        let identifier_token = self.expect(TokenKind::Identifier)?;
        let identifier_str = identifier_token.span.slice(self.source);

        if identifier_str != "func" {
            self.diagnostics.push(Diagnostic::error(
                identifier_token.span,
                format!("expected 'func' keyword, but got '{identifier_str}'"),
            ));

            return None;
        }

        // Then, there must be the name of the function.
        let name_token = self.expect(TokenKind::Identifier)?;

        // Then, there must be an opening parenthesis, followed by a closing parenthesis
        self.expect(TokenKind::OpenParen)?;

        let mut parameters: Vec<FunctionParameter> = Vec::new();

        loop {
            if self.consume_if(TokenKind::CloseParen).is_some() {
                break;
            }

            let parameter_name_token = self.expect(TokenKind::Identifier)?;
            let parameter_name = parameter_name_token.span.slice(self.source);

            self.expect(TokenKind::Colon)?;

            let type_name_token = self.expect(TokenKind::Identifier)?;
            let r#type = TypeExpression {
                name: type_name_token.span.slice(self.source).to_string(),
                span: type_name_token.span,
            };

            parameters.push(FunctionParameter {
                name: parameter_name.to_string(),
                r#type,
            });

            // If there's no comma after an argument, then the argument list must end here.
            if self.consume_if(TokenKind::Comma).is_none() {
                self.expect(TokenKind::CloseParen)?;
                break;
            }
        }

        // There may be an arrow, which indicates that a return type is being specified.
        let return_type = if self.cursor.consume_if(|it| it.kind == TokenKind::Arrow).is_some() {
            let return_type_name_token = self.expect(TokenKind::Identifier)?;

            Some(TypeExpression {
                name: return_type_name_token.span.slice(self.source).to_string(),
                span: return_type_name_token.span,
            })
        } else {
            None
        };

        // Then, there must be a block.
        let body = self.next_block()?;
        let span = identifier_token.span.until(body.span);

        Some(FunctionDefinition {
            id: self.create_func_id(),
            name: name_token.span.slice(self.source).to_string(),
            parameters,
            return_type,
            body,
            span,
        })
    }

    /// Parse a block at the parser's current position.
    fn next_block(&mut self) -> Option<Block> {
        // The block must start with an opening brace.
        let open_brace = self.expect(TokenKind::OpenBrace)?;

        let mut statements: Vec<Statement> = Vec::new();

        while self.cursor.peek().map_or_default(|it| it.kind != TokenKind::CloseBrace) {
            statements.push(self.next_statement()?);
        }

        // And end with a closing brace.
        let close_brace = self.expect(TokenKind::CloseBrace)?;

        Some(Block {
            statements,
            span: open_brace.span.until(close_brace.span),
        })
    }
}

impl Parser<'_, '_> {
    /// Parse a statement at the parser's current position.
    fn next_statement(&mut self) -> Option<Statement> {
        let token = self.cursor.peek()?;

        let statement = if token.kind == TokenKind::Identifier {
            match token.span.slice(self.source) {
                "return" => self.next_return_statement().map(Statement::Return)?,
                _ => self.next_variable_declaration().map(Statement::VariableDeclaration)?,
            }
        } else {
            self.diagnostics.push(Diagnostic::error(
                token.span,
                format!("expected a statement, but got '{token:?}'"),
            ));

            return None;
        };

        self.expect(TokenKind::Semicolon)?;

        Some(statement)
    }

    /// Parse a return statement at the parser's current position.
    fn next_return_statement(&mut self) -> Option<ReturnStatement> {
        let keyword_token = self.expect(TokenKind::Identifier)?;
        let keyword_str = keyword_token.span.slice(self.source);

        if keyword_str != "return" {
            self.diagnostics.push(Diagnostic::error(
                keyword_token.span,
                format!("expected 'return' keyword, but got '{keyword_str}'"),
            ));

            return None;
        }

        // If the next token is a semicolon, then there is no value being returned.
        if self.cursor.peek().map_or_default(|it| it.kind == TokenKind::Semicolon) {
            return Some(ReturnStatement {
                value: None,
                span: keyword_token.span,
            });
        }

        let value = self.parse_expression()?;
        let span = keyword_token.span.until(value.span());

        Some(ReturnStatement {
            value: Some(value),
            span,
        })
    }

    /// Parse a variable declaration statement at the parser's current position.
    fn next_variable_declaration(&mut self) -> Option<VariableDeclarationStatement> {
        let identifier_token = self.expect(TokenKind::Identifier)?;
        let name = identifier_token.span.slice(self.source);

        self.expect(TokenKind::Colon)?;

        // todo(parser): parse_type_expression
        let type_name_token = self.expect(TokenKind::Identifier)?;
        let r#type = TypeExpression {
            name: type_name_token.span.slice(self.source).to_string(),
            span: type_name_token.span,
        };

        self.expect(TokenKind::Equals);

        let value = self.parse_expression()?;
        let span = identifier_token.span.until(value.span());

        Some(VariableDeclarationStatement {
            name: name.to_string(),
            r#type,
            value,
            span,
        })
    }
}

impl Parser<'_, '_> {
    /// Parse an expression at the parser's current position.
    fn parse_expression(&mut self) -> Option<Expression> {
        let token = self.cursor.peek()?;
        match token.kind {
            TokenKind::Identifier => {
                self.cursor.consume();

                if self.cursor.peek().map_or_default(|it| it.kind == TokenKind::OpenParen) {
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

            TokenKind::Number => self.parse_number_expression(),

            _ => {
                self.cursor.consume();

                self.diagnostics.push(Diagnostic::error(
                    token.span,
                    format!("unable to parse expression from token: '{token:?}'"),
                ));

                None
            }
        }
    }

    /// Parse a number expression at the parser's current position.
    fn parse_number_expression(&mut self) -> Option<Expression> {
        let token = self.expect(TokenKind::Number)?;
        let string = token.span.slice(self.source);

        let is_float = string.contains('.');
        if is_float {
            self.diagnostics.push(Diagnostic::error(
                token.span,
                "floating point number literals are not supported yet",
            ));

            return None;
        }

        let Ok(int) = string.parse::<i64>() else {
            self.diagnostics.push(Diagnostic::error(
                token.span,
                format!("number literal '{string}' could not be parsed as an i64"),
            ));

            return None;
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
            if let Some(token) = self.consume_if(TokenKind::CloseParen) {
                break token;
            }

            arguments.push(self.parse_expression()?);

            // If there's no comma after an argument, then the argument list must end here.
            if self.consume_if(TokenKind::Comma).is_none() {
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
pub fn parse<'a>(source: &'a str, tokens: impl Iterator<Item = Token> + 'a) -> ParseResult {
    let mut result = ParseResult::default();

    let mut parser = Parser::new(source, tokens, &mut result.diagnostics);
    while let Some(definition) = parser.next_definition() {
        result.definitions.push(definition);
    }

    result.expression_count = parser.expression_id;
    result.function_count = parser.function_id;
    result
}
