mod signature;
mod r#type;

use std::collections::HashMap;

use petal_ast::{
    Block, Definition, Expression, ExpressionId, ExpressionKind, FunctionId, LocalId, ParseResult, Statement,
    StatementKind, TypeExpression,
};
use petal_diagnostic::{Diagnostic, DiagnosticSeverity};
pub use signature::*;
pub use r#type::*;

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
    /// Checks the types involved in the provided definition.
    fn check_definition(&mut self, definition: &Definition) {
        match definition {
            Definition::Function(function) => {
                debug_assert!(
                    self.signature.is_none(),
                    "tried to check a function definition, but the last one did not clean up properly"
                );

                let return_type = match &function.return_type {
                    Some(expression) => self.resolve(expression),
                    None => self.result.types.void(),
                };

                let parameters: Vec<Parameter> = function
                    .parameters
                    .iter()
                    .map(|it| Parameter {
                        local_id: it.local_id,
                        name: it.name.clone(),
                        r#type: self.resolve(&it.r#type),
                    })
                    .collect();

                for parameter in &parameters {
                    self.result.set_local_type_id(parameter.local_id, parameter.r#type);
                }

                let signature = Signature {
                    function_id: function.id,
                    name: function.name.clone(),
                    parameters,
                    return_type,
                };

                self.result.set_function_signature(function.id, signature.clone());

                self.signature = Some(signature);
                self.check_block(&function.body);
                self.signature = None;

                let returns_value = !self.types_match(return_type, self.result.types.void());
                if returns_value && !function.body.statements.iter().any(Self::always_returns) {
                    let span = function.return_type.as_ref().map_or(function.span, |it| it.span);
                    self.result
                        .diagnostics
                        .push(Diagnostic::error(span, "function is missing a return statement"));
                }
            }
        }
    }

    /// Return whether the provided statement always returns from the function it is in.
    fn always_returns(statement: &Statement) -> bool {
        match statement.kind {
            StatementKind::Return(_) => true,
            StatementKind::VariableDeclaration(_) => false,
        }
    }

    /// Checks the types involved in the provided [`Block`] (recursively).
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

    /// Checks the types involved in the provided statement.
    fn check_statement(&mut self, statement: &Statement) {
        match &statement.kind {
            StatementKind::Return(value) => {
                let signature = self
                    .signature
                    .clone() // fixme(clone): hate this
                    .expect("return statement outside of function definition");

                let (value_type, span) = match value.as_ref() {
                    Some(value) => (self.check_expression(value, signature.return_type), statement.span),
                    None => (self.result.types.void(), statement.span),
                };

                if !self.types_match(value_type, signature.return_type) {
                    self.result.diagnostics.push(Diagnostic::error(
                        span,
                        format!(
                            "cannot return value of type '{}' from function with return type '{}'",
                            self.result.types.get(value_type),
                            self.result.types.get(signature.return_type)
                        ),
                    ));
                }
            }

            StatementKind::VariableDeclaration(variable_declaration) => {
                // the type of the value must match the variable's type
                let variable_type = self.resolve(&variable_declaration.r#type);
                let value_type = self.check_expression(&variable_declaration.value, variable_type);

                if variable_type != value_type {
                    self.result.diagnostics.push(Diagnostic::error(
                        statement.span,
                        format!(
                            "value type '{}' does not match variable's type of '{}'",
                            self.result.types.get(value_type),
                            self.result.types.get(variable_type),
                        ),
                    ));
                }

                let scope = self.scope.as_mut().expect("variable declaration outside of a scope?");

                scope.declare_variable(variable_declaration.name.clone(), variable_declaration.local_id);

                self.result
                    .set_local_type_id(variable_declaration.local_id, variable_type);
            }
        }
    }

    /// Checks the types involved in the provided expression.
    fn check_expression(&mut self, expression: &Expression, expected_type: TypeId) -> TypeId {
        let type_id = match &expression.kind {
            ExpressionKind::IntegerLiteral(_) => match self.result.types.get(expected_type) {
                // todo(type): make sure the literal value can actually fit within the expected type's bits
                TypeKind::Integer(_) => expected_type,
                // todo(type): infer the size of the integer based on its value.
                _ => self.result.types.intern(TypeKind::Integer(32)),
            },

            ExpressionKind::IdentifierReference(value) => {
                if let Some(local_id) = self.scope.as_ref().and_then(|it| it.get_variable_local_id(value)) {
                    self.result.set_identifier_local_id(expression.id, *local_id);
                    self.result.local_type_of(*local_id)
                } else {
                    self.result.diagnostics.push(Diagnostic::error(
                        expression.span,
                        format!("variable named '{value}' does not exist"),
                    ));

                    self.result.types.invalid()
                }
            }

            ExpressionKind::FunctionCall(function_call) => {
                // fixme(clone): this is ugly
                let maybe_signature = self
                    .result
                    .function_signatures
                    .iter()
                    .filter_map(Option::as_ref)
                    .find(|it| it.name == function_call.name)
                    .cloned();

                let Some(signature) = maybe_signature else {
                    self.result.diagnostics.push(Diagnostic::error(
                        expression.span,
                        format!("function named '{}' does not exist", function_call.name),
                    ));

                    return self.result.types.invalid();
                };

                self.result.set_function_call_id(expression.id, signature.function_id);

                // the function call's arguments must match the parameters of the function 1-1.
                if function_call.arguments.len() != signature.parameters.len() {
                    self.result.diagnostics.push(Diagnostic::error(
                        expression.span,
                        format!(
                            "function named '{}' has {} parameter(s), but {} argument(s) were passed",
                            signature.name,
                            signature.parameters.len(),
                            function_call.arguments.len()
                        ),
                    ));

                    // even though the function call is invalid, the return type is still valid, so we shouldn't stop
                    // ourselves from checking things that depend on it.
                    return signature.return_type;
                }

                // we now know that they at least have the same amount, so we just need to check that their types match
                for (index, parameter) in signature.parameters.iter().enumerate() {
                    let argument = &function_call.arguments[index];
                    let argument_type = self.check_expression(argument, parameter.r#type);

                    // todo: maybe types_match should be more like assert_types_match, and it'll emit the diagnostic
                    //       on its own? but then our error messages aren't as explicit...
                    if !self.types_match(argument_type, parameter.r#type) {
                        self.result.diagnostics.push(Diagnostic::error(
                            argument.span,
                            format!(
                                "parameter's type is '{}', but argument has type of '{}'",
                                self.result.types.get(parameter.r#type),
                                self.result.types.get(argument_type)
                            ),
                        ));
                    }
                }

                signature.return_type
            }
        };

        self.result.set_expression_type(expression.id, type_id);
        type_id
    }
}

impl Typechecker {
    /// Resolve the type described by a [`TypeExpression`].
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

    /// Checks whether the types referenced by the provided [`TypeId`]s are compatible.
    fn types_match(&self, a: TypeId, b: TypeId) -> bool {
        let invalid = self.result.types.invalid();
        a == b || a == invalid || b == invalid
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
