mod definition;
mod expression;
mod statement;
mod type_expression;

pub use definition::*;
pub use expression::*;
use petal_diagnostic::{Diagnostic, DiagnosticSeverity};
use petal_lexer::{KeywordKind, Token, TokenKind};
use petal_span::Span;
pub use statement::*;
pub use type_expression::*;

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

impl Parser<'_, '_> {
    /// Return the definition at the parser's current position, advancing its cursor.
    pub fn next_definition(&mut self) -> Option<Definition> {
        // we peek at the current token to see if there's anything left to parse. if we've reached the end of the file,
        // then we can just return up.
        let _ = self.nth(0)?;

        // TODO: If `None` is returned from this, we should consume tokens until we reach a token that is valid for a
        //       definition (i.e. in this case, another `func` keyword).
        self.next_function_definition().map(Definition::Function)
    }

    /// Parse a function definition at the parser's current position.
    fn next_function_definition(&mut self) -> Option<FunctionDefinition> {
        // The first token must be a the func keyword.
        let keyword_token = self.expect(TokenKind::Keyword(KeywordKind::Func))?;

        // Then, there must be the name of the function.
        let name_token = self.expect(TokenKind::Identifier)?;

        // Then, there must be an opening parenthesis, followed by a closing parenthesis
        self.expect(TokenKind::OpenParen)?;

        let mut parameters: Vec<FunctionParameter> = Vec::new();

        loop {
            if self.eat(TokenKind::CloseParen).is_some() {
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
            if self.eat(TokenKind::Comma).is_none() {
                self.expect(TokenKind::CloseParen)?;
                break;
            }
        }

        // There may be an arrow, which indicates that a return type is being specified.
        let return_type = if self.eat(TokenKind::Arrow).is_some() {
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
        let span = keyword_token.span.until(body.span);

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

        while !self.is(TokenKind::CloseBrace) {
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
        let token = self.tokens.get(self.cursor).copied()?;

        let statement = match token.kind {
            TokenKind::Keyword(KeywordKind::Return) => self.next_return_statement().map(Statement::Return)?,
            TokenKind::Identifier => self.next_variable_declaration().map(Statement::VariableDeclaration)?,

            _ => {
                self.diagnostics.push(Diagnostic::error(
                    token.span,
                    format!("expected a statement, but got '{token:?}'"),
                ));

                return None;
            }
        };

        self.expect(TokenKind::Semicolon)?;
        Some(statement)
    }

    /// Parse a return statement at the parser's current position.
    fn next_return_statement(&mut self) -> Option<ReturnStatement> {
        let keyword_token = self.expect(TokenKind::Keyword(KeywordKind::Return))?;

        // If the next token is a semicolon, then there is no value being returned.
        if self.is(TokenKind::Semicolon) {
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
        let token = self.tokens.get(self.cursor).copied()?;

        match token.kind {
            TokenKind::Number => self.parse_number_expression(),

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
    while let Some(definition) = parser.next_definition() {
        result.definitions.push(definition);
    }

    result.expression_count = parser.expression_id;
    result.function_count = parser.function_id;
    result
}
