use std::collections::HashMap;

use petal_ast::{Block, ExpressionId, FunctionId, LocalId, ParseResult, Statement, StatementKind, TypeExpression};
use petal_diagnostic::{Diagnostic, DiagnosticSeverity};
use petal_span::Span;

pub use self::{signature::*, r#type::*};

mod definition;
mod expression;
mod signature;
mod statement;
mod r#type;

#[derive(Default)]
struct Scope {
    /// The variables defined in this scope (by name).
    variables: HashMap<String, LocalId>,
}

impl Scope {
    /// Declares a variable.
    /// This function will return `false` if the variable is already declared.
    pub fn declare_variable(&mut self, name: String, local_id: LocalId) -> bool {
        if self.variables.contains_key(&name) {
            return false;
        }

        self.variables.insert(name, local_id);
        true
    }

    /// Returns the [`TypeId`] for the variable with the provided name.
    pub fn get_variable_local_id(&self, name: &str) -> Option<&LocalId> {
        self.variables.get(name)
    }
}

#[derive(Default)]
struct Typechecker {
    pub result: TypecheckerResult,
    return_type: Option<TypeId>,
    scope: Option<Scope>,
}

impl Typechecker {
    fn always_returns(statement: &Statement) -> bool {
        match statement.kind {
            StatementKind::Return(_) => true,
            StatementKind::VariableDeclaration(_) | StatementKind::Expression(_) => false,
        }
    }

    fn check_block(&mut self, block: &Block, signature: &Signature) {
        let mut scope = Scope::default();

        for parameter in &signature.parameters {
            scope.declare_variable(parameter.name.clone(), parameter.local_id);
        }

        self.scope = Some(scope);

        for statement in &block.statements {
            self.check_statement(statement);
        }

        self.scope = None;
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

            "void" => TypeKind::Void,

            _ => {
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

#[derive(Default)]
pub struct TypecheckerResult {
    pub types: Types,
    // todo: hashmap overwrites on insert, we should have a thin layer around it so that we can assert an error to
    //       catch bugs, because an insert should only happen for a given key once.
    pub expression_types: HashMap<ExpressionId, TypeId>,
    pub function_signatures: HashMap<FunctionId, Signature>,
    // todo: resolution or something? an expression either has a function call, or an identifier binding, and it cannot
    //       be both, so two maps is wasteful.
    pub function_calls: HashMap<ExpressionId, FunctionId>,
    pub identifier_locals: HashMap<ExpressionId, LocalId>,
    pub local_types: HashMap<LocalId, TypeId>,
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
