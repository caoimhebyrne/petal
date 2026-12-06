use petal_lexer::{KeywordKind, TokenKind};

use crate::{Statement, StatementKind, VariableDeclarationStatement, parser::Parser};

impl Parser<'_, '_> {
    /// Parse a statement at the parser's current position.
    pub(super) fn parse_statement(&mut self) -> Option<Statement> {
        let token = self.tokens.get(self.cursor).copied()?;

        let statement = match token.kind {
            TokenKind::Keyword(KeywordKind::Return) => self.parse_return()?,
            TokenKind::Identifier if self.nth(1) == Some(TokenKind::Colon) => self.parse_variable_declaration()?,

            _ => {
                let expression = self.parse_expression()?;
                let span = expression.span;
                self.make_stmt(StatementKind::Expression(expression), span)
            }
        };

        self.expect(TokenKind::Semicolon)?;
        Some(statement)
    }

    /// Parse a return statement at the parser's current position.
    fn parse_return(&mut self) -> Option<Statement> {
        let keyword_token = self.expect(TokenKind::Keyword(KeywordKind::Return))?;

        // If the next token is a semicolon, then there is no value being returned.
        if self.is(TokenKind::Semicolon) {
            return Some(self.make_stmt(StatementKind::Return(None), keyword_token.span));
        }

        let value = self.parse_expression()?;
        let span = keyword_token.span.until(value.span);

        Some(self.make_stmt(StatementKind::Return(Some(value)), span))
    }

    /// Parse a variable declaration statement at the parser's current position.
    fn parse_variable_declaration(&mut self) -> Option<Statement> {
        let identifier_token = self.expect(TokenKind::Identifier)?;
        let name = identifier_token.span.slice(self.source);

        self.expect(TokenKind::Colon)?;

        let r#type = self.parse_type_expression()?;

        self.expect(TokenKind::Equals);

        let value = self.parse_expression()?;
        let span = identifier_token.span.until(value.span);
        let local_id = self.create_local_id();

        Some(self.make_stmt(
            StatementKind::VariableDeclaration(VariableDeclarationStatement {
                local_id,
                name: name.to_string(),
                r#type,
                value,
            }),
            span,
        ))
    }
}
