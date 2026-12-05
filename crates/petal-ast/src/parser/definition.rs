use petal_lexer::{KeywordKind, TokenKind};

use crate::{Block, Definition, FunctionDefinition, FunctionParameter, Statement, TypeExpression, parser::Parser};

impl Parser<'_, '_> {
    /// Return the definition at the parser's current position, advancing its cursor.
    pub(super) fn parse_definition(&mut self) -> Option<Definition> {
        // we peek at the current token to see if there's anything left to parse. if we've reached the end of the file,
        // then we can just return up.
        let _ = self.nth(0)?;

        // TODO: If `None` is returned from this, we should consume tokens until we reach a token that is valid for a
        //       definition (i.e. in this case, another `func` keyword).
        self.parse_function().map(Definition::Function)
    }

    /// Parse a function definition at the parser's current position.
    fn parse_function(&mut self) -> Option<FunctionDefinition> {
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

            // todo(parser): parse_type_expression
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
        let body = self.parse_block()?;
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
    fn parse_block(&mut self) -> Option<Block> {
        // The block must start with an opening brace.
        let open_brace = self.expect(TokenKind::OpenBrace)?;

        let mut statements: Vec<Statement> = Vec::new();

        while !self.is(TokenKind::CloseBrace) {
            statements.push(self.parse_statement()?);
        }

        // And end with a closing brace.
        let close_brace = self.expect(TokenKind::CloseBrace)?;

        Some(Block {
            statements,
            span: open_brace.span.until(close_brace.span),
        })
    }
}
