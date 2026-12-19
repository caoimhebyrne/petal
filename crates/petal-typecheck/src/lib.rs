use std::collections::HashMap;

use petal_ast::{
    Block, ExpressionId, FunctionId, LocalId, ParseResult, Statement, StatementKind, TypeDefinitionId, TypeExpression,
};
use petal_diagnostic::{Diagnostic, DiagnosticSeverity};
use petal_span::Span;

pub use self::{signature::*, r#type::*};

mod definition;
mod expression;
mod scope;
mod signature;
mod statement;
mod r#type;

#[derive(Default)]
struct Typechecker {
    pub result: TypecheckerResult,
    return_type: Option<TypeId>,
    scopes: Vec<scope::Scope>,
}

impl Typechecker {
    fn always_returns(statement: &Statement) -> bool {
        match statement.kind {
            StatementKind::Return(_) => true,
            StatementKind::If(_)
            | StatementKind::VariableDeclaration(_)
            | StatementKind::Expression(_)
            | StatementKind::Assignment(_)
            | StatementKind::While(_) => false,
        }
    }

    fn check_block(&mut self, block: &Block, parameters: Option<&Vec<Parameter>>) {
        self.push_scope();

        if let Some(parameters) = parameters {
            for parameter in parameters {
                self.declare_local(parameter.name.clone(), parameter.local_id);
            }
        }

        for statement in &block.statements {
            self.check_statement(statement);
        }

        self.pop_scope();
    }

    fn resolve(&mut self, expression: &TypeExpression) -> TypeId {
        let kind = match expression.name.as_str() {
            "i8" => TypeKind::SignedInteger(8),
            "i16" => TypeKind::SignedInteger(16),
            "i32" => TypeKind::SignedInteger(32),
            "i64" => TypeKind::SignedInteger(64),

            "u8" => TypeKind::UnsignedInteger(8),
            "u16" => TypeKind::UnsignedInteger(16),
            "u32" => TypeKind::UnsignedInteger(32),
            "u64" => TypeKind::UnsignedInteger(64),

            "boolean" => TypeKind::Boolean,
            "void" => TypeKind::Void,

            name => {
                if let Some(id) = self.result.types.get_by_name(name) {
                    return id;
                }

                self.error(expression.span, format!("unknown type: '{}'", expression.name));
                TypeKind::Invalid
            }
        };

        self.result.types.intern(kind)
    }

    fn types_match(&self, a: TypeId, b: TypeId) -> bool {
        let invalid = self.result.types.invalid();
        a == b || a == invalid || b == invalid
    }

    fn error(&mut self, span: Span, message: impl Into<String>) {
        self.result.diagnostics.push(Diagnostic::error(span, message));
    }

    fn ty(&self, id: TypeId) -> TypeKind {
        *self.result.types.get(id)
    }
}

#[derive(Clone, Copy)]
pub struct Local {
    pub type_id: TypeId,
    pub is_mutable: bool,
}

#[derive(Default)]
pub struct TypecheckerResult {
    pub types: Types,
    // todo: hashmap overwrites on insert, we should have a thin layer around it so that we can assert an error to
    //       catch bugs, because an insert should only happen for a given key once.
    pub expression_types: HashMap<ExpressionId, TypeId>,
    pub type_definitions: HashMap<TypeDefinitionId, TypeId>,
    pub function_signatures: HashMap<FunctionId, Signature>,
    // todo: resolution or something? an expression either has a function call, or an identifier binding, and it cannot
    //       be both, so two maps is wasteful.
    pub function_calls: HashMap<ExpressionId, FunctionId>,
    pub identifier_locals: HashMap<ExpressionId, LocalId>,
    pub locals: HashMap<LocalId, Local>,
    pub diagnostics: Vec<Diagnostic>,
}

impl TypecheckerResult {
    pub fn can_continue(&self) -> bool {
        self.diagnostics
            .iter()
            .all(|it| it.severity != DiagnosticSeverity::Error)
    }
}

pub fn check(parse_result: &ParseResult) -> TypecheckerResult {
    let mut typechecker = Typechecker::default();

    for definition in &parse_result.definitions {
        typechecker.declare_definition(definition);
    }

    for definition in &parse_result.definitions {
        typechecker.check_definition(definition);
    }

    typechecker.result
}
