use petal_lexer::{KeywordKind, TokenKind};

use crate::{Block, Definition, DefinitionKind, FunctionDefinition, FunctionParameter, TypeExpression, parser::Parser};

impl Parser<'_, '_> {
    /// Return the definition at the parser's current position, advancing its cursor.
    pub fn parse_definition(&mut self) -> Option<Definition> {
        // we peek at the current token to see if there's anything left to parse. if we've reached the end of the file,
        // then we can just return up.
        let _ = self.nth(0)?;

        // TODO: If `None` is returned from this, we should consume tokens until we reach a token that is valid for a
        //       definition (i.e. in this case, another `func` keyword).
        self.parse_function()
    }

    /// Parse a function definition at the parser's current position.
    fn parse_function(&mut self) -> Option<Definition> {
        // The first token must be a the func keyword.
        let keyword_token = self.expect(TokenKind::Keyword(KeywordKind::Func))?;

        // Then, there must be the name of the function.
        let name_token = self.expect(TokenKind::Identifier)?;

        let (parameters, _) = self.parse_delimited(
            TokenKind::OpenParen,
            TokenKind::CloseParen,
            Some(TokenKind::Comma),
            |it| {
                let parameter_name_token = it.expect(TokenKind::Identifier)?;
                let parameter_name = parameter_name_token.span.slice(it.source);

                it.expect(TokenKind::Colon)?;

                let r#type = it.parse_type_expression()?;

                Some(FunctionParameter {
                    local_id: it.create_local_id(),
                    name: parameter_name.to_string(),
                    r#type,
                })
            },
        )?;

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

        Some(Definition {
            kind: DefinitionKind::Function(FunctionDefinition {
                id: self.create_func_id(),
                name: name_token.span.slice(self.source).to_string(),
                parameters,
                return_type,
                body,
            }),
            span,
        })
    }

    /// Parse a block at the parser's current position.
    fn parse_block(&mut self) -> Option<Block> {
        let (statements, span) =
            self.parse_delimited(TokenKind::OpenBrace, TokenKind::CloseBrace, None, Self::parse_statement)?;

        Some(Block { statements, span })
    }
}
