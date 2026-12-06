use petal_lexer::{KeywordKind, TokenKind};

use crate::{
    AssignmentStatement, Block, IfStatement, Statement, StatementKind, VariableDeclarationStatement, WhileStatement,
    parser::Parser,
};

impl Parser<'_, '_> {
    pub(super) fn parse_statement(&mut self) -> Option<Statement> {
        let token = self.tokens.get(self.cursor).copied()?;

        let statement = match token.kind {
            TokenKind::Keyword(KeywordKind::If) => self.parse_if()?,

            TokenKind::Keyword(KeywordKind::Return) => self.parse_return()?,

            TokenKind::Keyword(KeywordKind::While) => self.parse_while()?,

            TokenKind::Identifier if self.nth(1) == Some(TokenKind::Colon) => self.parse_variable_declaration()?,

            _ => {
                let expression = self.parse_expression()?;

                if self.eat(TokenKind::Equals).is_some() {
                    let value = self.parse_expression()?;
                    let span = expression.span.until(value.span);
                    self.make_stmt(
                        StatementKind::Assignment(AssignmentStatement {
                            target: expression,
                            value,
                        }),
                        span,
                    )
                } else {
                    let span = expression.span;
                    self.make_stmt(StatementKind::Expression(expression), span)
                }
            }
        };

        if statement.kind.requires_semicolon() {
            self.expect(TokenKind::Semicolon)?;
        }

        Some(statement)
    }

    fn parse_if(&mut self) -> Option<Statement> {
        let if_token = self.expect(TokenKind::Keyword(KeywordKind::If))?;

        let condition = self.parse_expression()?;

        let then_block = {
            let (statements, statements_span) =
                self.parse_delimited(TokenKind::OpenBrace, TokenKind::CloseBrace, None, Self::parse_statement)?;

            Block {
                statements,
                span: statements_span,
            }
        };

        let else_block = if self.eat(TokenKind::Keyword(KeywordKind::Else)).is_some() {
            let (statements, statements_span) =
                self.parse_delimited(TokenKind::OpenBrace, TokenKind::CloseBrace, None, Self::parse_statement)?;

            Some(Block {
                statements,
                span: statements_span,
            })
        } else {
            None
        };

        // fixme: ugly
        let previous_token = self.tokens.get(self.cursor - 1).unwrap();

        Some(self.make_stmt(
            StatementKind::If(IfStatement {
                condition,
                then_block,
                else_block,
            }),
            if_token.span.until(previous_token.span),
        ))
    }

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

    fn parse_variable_declaration(&mut self) -> Option<Statement> {
        let identifier_token = self.expect(TokenKind::Identifier)?;
        let name = identifier_token.span.slice(self.source);

        self.expect(TokenKind::Colon)?;

        let r#type = self.parse_type_expression()?;

        self.expect(TokenKind::Equals)?;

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

    fn parse_while(&mut self) -> Option<Statement> {
        let while_token = self.expect(TokenKind::Keyword(KeywordKind::While))?;

        let condition = self.parse_expression()?;

        let (statements, statements_span) =
            self.parse_delimited(TokenKind::OpenBrace, TokenKind::CloseBrace, None, Self::parse_statement)?;

        let span = while_token.span.until(statements_span);

        Some(self.make_stmt(
            StatementKind::While(WhileStatement {
                block: Block {
                    statements,
                    span: statements_span,
                },
                condition,
            }),
            span,
        ))
    }
}
