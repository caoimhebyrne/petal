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

struct Typechecker {
    result: TypecheckerResult,

    /// The signature of the function that is currently being checked.
    signature: Option<Signature>,

    /// The scope that is currently being checked.
    scope: Option<Scope>,
}

impl Typechecker {
    /// Create a new [`Typechecker`].
    fn new(expression_count: u32, function_count: u32, locals_count: u32) -> Self {
        Self {
            result: TypecheckerResult::new(expression_count, function_count, locals_count),
            signature: None,
            scope: None,
        }
    }
}

impl Typechecker {
    fn always_returns(statement: &Statement) -> bool {
        match statement.kind {
            StatementKind::Return(_) => true,
            StatementKind::VariableDeclaration(_) => false,
        }
    }

    fn check_block(&mut self, block: &Block) {
        let mut scope = Scope::default();

        // Whenever we create a scope, we must ensure that the function's parameters are available within it.
        for parameter in &self.signature.as_ref().unwrap().parameters {
            scope.declare_variable(parameter.name.clone(), parameter.local_id);
        }

        self.scope = Some(scope);

        for statement in &block.statements {
            self.check_statement(statement);
        }

        self.scope = None;
    }

    fn resolve(&mut self, expression: &TypeExpression) -> TypeId {
        let kind = if expression.name.as_str() == "i32" {
            TypeKind::Integer(32)
        } else if expression.name.as_str() == "i8" {
            TypeKind::Integer(8)
        } else {
            self.result.diagnostics.push(Diagnostic::error(
                expression.span,
                format!("unknown type: '{}'", expression.name),
            ));

            TypeKind::Invalid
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

/// The result of the typechecker.
pub struct TypecheckerResult {
    /// The types used in this program.
    pub types: Types,

    /// The type of each expression, indexed by [`ExpressionId`]. Use [`TypecheckerResult::type_of`] to read it.
    expression_types: Vec<Option<TypeId>>,

    /// The type of each function definition (i.e. it's signature), indexed by [`FunctionId`]. Use
    /// [`TypecheckerResult::signature_of`] to read it.
    function_signatures: Vec<Option<Signature>>,

    /// The ID of the function that an expression is calling, indexed by [`ExpressionId`].
    /// Use [`TypecheckerResult::function_id_of`] to read it.
    function_call_ids: Vec<Option<FunctionId>>,

    /// The ID of a local that an identifier reference is referencing, indexed by [`ExpressionId`].
    identifier_local_ids: Vec<Option<LocalId>>,

    /// The type of each local, indexed by [`LocalId`].
    local_type_ids: Vec<Option<TypeId>>,

    /// The diagnostics produced while checking the source.
    pub diagnostics: Vec<Diagnostic>,
}

impl TypecheckerResult {
    /// Create a new [`TypecheckerResult`] based on the provided expression count.
    fn new(expression_count: u32, function_count: u32, locasl_count: u32) -> Self {
        Self {
            types: Types::default(),
            expression_types: vec![None; expression_count as usize],
            function_signatures: vec![None; function_count as usize],
            function_call_ids: vec![None; expression_count as usize],
            identifier_local_ids: vec![None; expression_count as usize],
            local_type_ids: vec![None; locasl_count as usize],
            diagnostics: Vec::new(),
        }
    }

    /// Sets the type of an expression to the provided [`TypeId`].
    fn set_expression_type(&mut self, id: ExpressionId, type_id: TypeId) {
        let slot = &mut self.expression_types[id.index()];
        debug_assert!(slot.is_none(), "expression {id:?} was checked twice");
        *slot = Some(type_id);
    }

    /// Sets the signature of a function to the provided [`Signature`].
    fn set_function_signature(&mut self, id: FunctionId, signature: Signature) {
        let slot = &mut self.function_signatures[id.index()];
        debug_assert!(slot.is_none(), "function {id:?} was checked twice");
        *slot = Some(signature);
    }

    /// Sets the function ID of a call to a function.
    fn set_function_call_id(&mut self, id: ExpressionId, function_id: FunctionId) {
        let slot = &mut self.function_call_ids[id.index()];
        debug_assert!(slot.is_none(), "function call for expression {id:?} was checked twice");
        *slot = Some(function_id);
    }

    /// Sets the local that an identifier reference is referencing.
    fn set_identifier_local_id(&mut self, id: ExpressionId, local_id: LocalId) {
        let slot = &mut self.identifier_local_ids[id.index()];
        debug_assert!(slot.is_none(), "expression {id:?} was checked twice");
        *slot = Some(local_id);
    }

    /// Sets the type of a local.
    fn set_local_type_id(&mut self, id: LocalId, type_id: TypeId) {
        let slot = &mut self.local_type_ids[id.index()];
        debug_assert!(slot.is_none(), "local {id:?} was checked twice");
        *slot = Some(type_id);
    }
}

impl TypecheckerResult {
    /// Return the [`TypeId`] of the expression with the provided [`ExpressionId`].
    ///
    /// # Panics
    ///
    /// This function will panic if the expression was not type checked.
    pub fn type_of(&self, id: ExpressionId) -> TypeId {
        self.expression_types[id.index()].expect("expression was not type checked")
    }

    /// Return the [`Signature`] of the function with the provided [`FunctionId`].
    ///
    /// # Panics
    ///
    /// This function will panic if the function was not type checked.
    pub fn signature_of(&self, id: FunctionId) -> &Signature {
        self.function_signatures[id.index()]
            .as_ref()
            .expect("function was not type checked")
    }

    /// Return the [`FunctionId`] of the function being called by the provided [`ExpressionId`].
    ///
    /// # Panics
    ///
    /// This function will panic if the function call expression was not typechecked.
    pub fn function_id_of(&self, id: ExpressionId) -> FunctionId {
        self.function_call_ids[id.index()].expect("function call expression was not type checked")
    }

    /// Return the [`LocalId`] of the local associated with the provided [`ExpressionId`].
    ///
    /// # Panics
    ///
    /// This function will panic if the expression was not type checked.
    pub fn identifier_local_id_of(&self, id: ExpressionId) -> LocalId {
        self.identifier_local_ids[id.index()].expect("expression was not type checked")
    }

    /// Return the [`TypeId`] of the expression with the provided [`LocalId`].
    ///
    /// # Panics
    ///
    /// This function will panic if the expression was not type checked.
    pub fn local_type_of(&self, id: LocalId) -> TypeId {
        self.local_type_ids[id.index()].expect("local was not type checked")
    }

    /// Return whether compilation can continue (i.e. whether there are any error diagnostics in the result).
    pub fn can_continue(&self) -> bool {
        self.diagnostics
            .iter()
            .all(|it| it.severity != DiagnosticSeverity::Error)
    }
}

/// Check the types of the definitions in the provided [`ParseResult`].
pub fn check(parse_result: &ParseResult) -> TypecheckerResult {
    let mut typechecker = Typechecker::new(
        parse_result.expression_count,
        parse_result.function_count,
        parse_result.locals_count,
    );
    for definition in &parse_result.definitions {
        typechecker.check_definition(definition);
    }

    typechecker.result
}
