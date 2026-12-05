use petal_lexer::{KeywordKind, TokenKind};

use crate::{ReturnStatement, Statement, TypeExpression, VariableDeclarationStatement, parser::Parser};

impl Parser<'_, '_> {
    /// Parse a statement at the parser's current position.
    pub(super) fn parse_statement(&mut self) -> Option<Statement> {
        let token = self.tokens.get(self.cursor).copied()?;

        let statement = match token.kind {
            TokenKind::Keyword(KeywordKind::Return) => self.parse_return().map(Statement::Return)?,
            TokenKind::Identifier => self.parse_variable_declaration().map(Statement::VariableDeclaration)?,

            _ => return self.error(token.span, format!("expected a statement, but got {}", token.kind)),
        };

        self.expect(TokenKind::Semicolon)?;
        Some(statement)
    }

    /// Parse a return statement at the parser's current position.
    fn parse_return(&mut self) -> Option<ReturnStatement> {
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
    fn parse_variable_declaration(&mut self) -> Option<VariableDeclarationStatement> {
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
