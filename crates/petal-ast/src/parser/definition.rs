use petal_lexer::{KeywordKind, TokenKind};

use crate::{
    Block, Definition, DefinitionKind, FunctionDefinition, FunctionParameter, GenericTypeParameter,
    StructureTypeDefinition, StructureTypeField, TypeDefinition, TypeDefinitionKind, parser::Parser,
};

impl Parser<'_, '_> {
    /// Return the definition at the parser's current position, advancing its cursor.
    pub fn parse_definition(&mut self) -> Option<Definition> {
        let token = self.tokens.get(self.cursor).copied()?;
        match &token.kind {
            TokenKind::Keyword(KeywordKind::Func | KeywordKind::Extern) => self.parse_function(),
            TokenKind::Keyword(KeywordKind::Type) => self.parse_type(),

            _ => self.error(token.span, format!("unable to parse definition from token: {token:?}")),
        }
    }

    /// Parse a function definition at the parser's current position.
    fn parse_function(&mut self) -> Option<Definition> {
        let is_external = self.eat(TokenKind::Keyword(KeywordKind::Extern)).is_some();

        // The first token must be a the func keyword.
        let keyword_token = self.expect(TokenKind::Keyword(KeywordKind::Func))?;

        // Then, there must be the name of the function.
        let name_token = self.expect(TokenKind::Identifier)?;

        let generic_type_parameters = if self.is(TokenKind::LessThan) {
            self.parse_delimited(
                TokenKind::LessThan,
                TokenKind::GreaterThan,
                Some(TokenKind::Comma),
                |it| {
                    let name_token = it.expect(TokenKind::Identifier)?;
                    let name = name_token.span.slice(it.source).to_string();
                    Some(GenericTypeParameter {
                        name,
                        span: name_token.span,
                    })
                },
            )?
            .0
        } else {
            Vec::new()
        };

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
            self.parse_type_expression()
        } else {
            None
        };

        // Then, there must be a block.
        let (body, span) = if is_external {
            let semicolon = self.expect(TokenKind::Semicolon)?;
            (
                Block {
                    statements: Vec::new(),
                    span: semicolon.span,
                },
                semicolon.span,
            )
        } else {
            let body = self.parse_block()?;
            let span = keyword_token.span.until(body.span);
            (body, span)
        };

        Some(Definition {
            kind: DefinitionKind::Function(FunctionDefinition {
                id: self.create_func_id(),
                name: name_token.span.slice(self.source).to_string(),
                generic_type_parameters,
                parameters,
                return_type,
                body,
                is_external,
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

    fn parse_type(&mut self) -> Option<Definition> {
        let type_token = self.expect(TokenKind::Keyword(KeywordKind::Type))?;

        let name = self.expect(TokenKind::Identifier)?.span.slice(self.source).to_string();

        let generic_type_parameters = if self.is(TokenKind::LessThan) {
            self.parse_delimited(
                TokenKind::LessThan,
                TokenKind::GreaterThan,
                Some(TokenKind::Comma),
                |it| {
                    let name_token = it.expect(TokenKind::Identifier)?;
                    let name = name_token.span.slice(it.source).to_string();
                    Some(GenericTypeParameter {
                        name,
                        span: name_token.span,
                    })
                },
            )?
            .0
        } else {
            Vec::new()
        };

        self.expect(TokenKind::Equals)?;

        let kind = self.parse_structure_type()?;

        let semicolon_token = self.expect(TokenKind::Semicolon)?;

        Some(Definition {
            kind: DefinitionKind::Type(TypeDefinition {
                id: self.create_type_definition_id(),
                name,
                generic_type_parameters,
                kind,
            }),
            span: type_token.span.until(semicolon_token.span),
        })
    }

    fn parse_structure_type(&mut self) -> Option<TypeDefinitionKind> {
        self.expect(TokenKind::Keyword(KeywordKind::Struct))?;

        let (fields, _) = self.parse_delimited(
            TokenKind::OpenBrace,
            TokenKind::CloseBrace,
            Some(TokenKind::Comma),
            Self::parse_structure_type_field,
        )?;

        Some(TypeDefinitionKind::Structure(StructureTypeDefinition { fields }))
    }

    fn parse_structure_type_field(&mut self) -> Option<StructureTypeField> {
        let name_token = self.expect(TokenKind::Identifier)?;
        let name = name_token.span.slice(self.source).to_string();

        self.expect(TokenKind::Colon)?;

        let r#type = self.parse_type_expression()?;

        let span = name_token.span.until(r#type.span);

        Some(StructureTypeField { name, r#type, span })
    }
}
