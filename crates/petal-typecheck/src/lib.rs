use std::collections::HashMap;

use petal_ast::{
    Block, ExpressionId, FunctionDefinition, FunctionId, LocalId, ParseResult, TypeDefinitionId, TypeExpression,
    TypeExpressionKind,
};
use petal_core::{Diagnostic, DiagnosticSeverity, Span};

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
    generic_types: HashMap<String, TypeId>,
    return_type: Option<TypeId>,
    scopes: Vec<scope::Scope>,
}

impl Typechecker {
    fn declare_generic_types(&mut self, function: &FunctionDefinition) {
        for (index, parameter) in (0..).zip(&function.generic_type_parameters) {
            let type_id = self.result.types.intern(TypeKind::Generic {
                function: function.id,
                index,
            });

            self.generic_types.insert(parameter.name.clone(), type_id);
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
        match &expression.kind {
            TypeExpressionKind::Named {
                name,
                generic_type_arguments,
            } => self.resolve_named_type(name, generic_type_arguments, expression.span),

            TypeExpressionKind::Pointer(inner_expression) => {
                let inner_type_id = self.resolve(inner_expression);
                self.result.types.intern(TypeKind::Pointer(inner_type_id))
            }
        }
    }

    fn resolve_named_type(&mut self, name: &str, generic_type_arguments: &[TypeExpression], span: Span) -> TypeId {
        debug_assert!(
            generic_type_arguments.is_empty(),
            "generic type arguments are not supported"
        );

        let kind = match name {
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
                if let Some(id) = self.generic_types.get(name) {
                    return *id;
                }

                if let Some(id) = self.result.types.get_by_name(name) {
                    return id;
                }

                self.error(span, format!("unknown type: '{name}'"));
                TypeKind::Invalid
            }
        };

        self.result.types.intern(kind)
    }

    /// Attempts to find the best function to call given a function name, argument count, and a function which infers
    /// the type of an argument given its index and expected type ID.
    fn find_closest_function<A>(
        &mut self,
        name: &str,
        argument_count: usize,
        mut argument_type_fn: A,
    ) -> Option<(FunctionId, Signature)>
    where
        A: FnMut(&mut Self, usize, TypeId) -> Option<TypeId>,
    {
        // todo(typecheck): generic functions won't be monomorphised by this point

        // The first thing we can do is narrow down functions by name. If there is only one function with the matching
        // name, then we just return it and let the caller do the rest.
        let mut matching_signatures = self
            .result
            .function_signatures
            .iter()
            .filter(|(_, it)| it.name == name)
            .map(|it| (*it.0, it.1.clone()))
            .collect::<Vec<_>>();

        match matching_signatures.len() {
            0 => return None,
            1 => return matching_signatures.first().cloned(),
            _ => {}
        }

        // There is more than one candidate. We can then find whichever function has the best match by the number of
        // parameters.
        matching_signatures.retain(|(_, it)| it.parameters.len() == argument_count);

        match matching_signatures.len() {
            0 => return None,
            1 => return matching_signatures.first().cloned(),
            _ => {}
        }

        // We have more than one function with this exact number of parameters. We can then find whichever function has
        // a set of parameters that matches the types we gave.
        matching_signatures.retain(|(_, it)| {
            let arguments = it
                .parameters
                .iter()
                .enumerate()
                .filter_map(|(i, it)| argument_type_fn(self, i, it.r#type));

            it.parameters.iter().map(|it| it.r#type).eq(arguments)
        });

        match matching_signatures.len() {
            1 => matching_signatures.first().cloned(),

            // At this point, we have two functions with identical signatures. We can't do anything else.
            _ => None,
        }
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

#[derive(Clone)]
pub struct Call {
    pub function_id: FunctionId,
    pub type_arguments: Vec<TypeId>,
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
    pub function_calls: HashMap<ExpressionId, Call>,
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
