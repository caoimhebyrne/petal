use petal_diagnostic::{Diagnostic, DiagnosticSeverity};
use petal_lexer::Token;

use crate::parser::Parser;

mod definition;
mod expression;
mod parser;
mod statement;
mod type_expression;

pub use definition::*;
pub use expression::*;
pub use statement::*;
pub use type_expression::*;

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

    /// The number of type definitions that the parser allocated.
    pub type_definition_count: u32,

    /// The number of locals that the parser allocated.
    pub locals_count: u32,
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
    while let Some(definition) = parser.parse_definition() {
        result.definitions.push(definition);
    }

    result.expression_count = parser.expression_id;
    result.function_count = parser.function_id;
    result.type_definition_count = parser.type_definition_id;
    result.locals_count = parser.local_id;
    result
}
