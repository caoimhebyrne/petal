use petal_ast::{Expression, ExpressionKind, FieldAccess, StructureInitialization};

use crate::{Call, Local, StructureField, TypeId, TypeKind, Typechecker};

const INTEGER_TYPES: [TypeKind; 8] = [
    TypeKind::UnsignedInteger(8),
    TypeKind::UnsignedInteger(16),
    TypeKind::UnsignedInteger(32),
    TypeKind::UnsignedInteger(64),
    TypeKind::SignedInteger(8),
    TypeKind::SignedInteger(16),
    TypeKind::SignedInteger(32),
    TypeKind::SignedInteger(64),
];

fn fits(kind: TypeKind, value: i64) -> bool {
    match kind {
        TypeKind::UnsignedInteger(8) => u8::try_from(value).is_ok(),
        TypeKind::UnsignedInteger(16) => u16::try_from(value).is_ok(),
        TypeKind::UnsignedInteger(32) => u32::try_from(value).is_ok(),
        TypeKind::UnsignedInteger(64) => u64::try_from(value).is_ok(),
        TypeKind::SignedInteger(8) => i8::try_from(value).is_ok(),
        TypeKind::SignedInteger(16) => i16::try_from(value).is_ok(),
        TypeKind::SignedInteger(32) => i32::try_from(value).is_ok(),
        TypeKind::SignedInteger(64) => true,
        _ => false,
    }
}

#[derive(Clone, Copy)]
pub(super) enum Context {
    BinaryOperation,
    Condition,
    ReturnValue,
    FunctionArgument,
    VariableValue,
}

impl Context {
    fn message(self, expected: TypeKind, found: TypeKind) -> String {
        match self {
            Self::BinaryOperation => format!(
                "right side of binary operation is '{found}', which does not match the left side of '{expected}'"
            ),
            Self::Condition => format!("condition in if statement must evaluate to a boolean type, but got '{found}'"),
            Self::ReturnValue => {
                format!("cannot return value of type '{found}' from function with return type '{expected}'")
            }
            Self::FunctionArgument => format!("parameter's type is '{expected}', but argument has type of '{found}'"),
            Self::VariableValue => format!("value type '{found}' does not match variable's type of '{expected}'"),
        }
    }
}

impl Typechecker {
    pub(super) fn check_expression(&mut self, expression: &Expression, expected: TypeId, context: Context) -> TypeId {
        let type_id = self.infer_expression(expression, Some(expected));
        if !self.types_match(type_id, expected) {
            let message = context.message(self.ty(expected), self.ty(type_id));
            self.error(expression.span, message);
        }
        type_id
    }

    pub(super) fn infer_expression(&mut self, expression: &Expression, expected_type: Option<TypeId>) -> TypeId {
        let type_id = self.infer_expression_kind(expression, expected_type);
        self.result.expression_types.insert(expression.id, type_id);
        type_id
    }

    #[allow(clippy::too_many_lines)]
    fn infer_expression_kind(&mut self, expression: &Expression, expected_type: Option<TypeId>) -> TypeId {
        match &expression.kind {
            ExpressionKind::IntegerLiteral(value) => {
                let kind = match expected_type.map(|it| self.ty(it)) {
                    // if the value fits in the expected kind, then we will use that
                    Some(kind) if fits(kind, *value) => kind,

                    // if an intefer type was expected, but the value is just too large, then we report a specific error
                    // message
                    Some(kind) if INTEGER_TYPES.contains(&kind) => {
                        self.error(
                            expression.span,
                            format!("integer literal `{value}` does not fit in '{kind}'"),
                        );

                        return self.result.types.invalid();
                    }

                    // otherwise, we will pick the best integer type that fits the value
                    _ => INTEGER_TYPES.into_iter().find(|it| fits(*it, *value)).unwrap(),
                };

                self.result.types.intern(kind)
            }

            ExpressionKind::IdentifierReference(value) => {
                let Some(local) = self.resolve_local_from_identifier_reference(expression, value) else {
                    return self.result.types.invalid();
                };

                local.type_id
            }

            ExpressionKind::FunctionCall(function_call) => {
                // todo(type): allow function calls to be done on various types of expressions
                let ExpressionKind::IdentifierReference(function_name) = &function_call.callee.kind else {
                    self.error(
                        function_call.callee.span,
                        "this expression is not supported as a function callee at the moment",
                    );

                    return self.result.types.invalid();
                };

                let Some((function_id, mut signature)) =
                    self.find_closest_function(function_name, function_call.arguments.len(), |it, i, expected_type| {
                        let diagnostic_count = it.result.diagnostics.len();

                        let argument = function_call.arguments.get(i)?;
                        let expression_type = it.infer_expression(argument, Some(expected_type));

                        // fixme(typechecker): this sucks
                        //
                        // inferring an expression currently also produces diagnostics if something is wrong. the only
                        // difference between check_expression and infer_expression is that check_expression takes an
                        // expected type, and verifies that the expected type matches the inferrted type.
                        //
                        // infer_expression should be read-only, and not produce any diagnostics.
                        //
                        // without this little hack, function overloading where one of the parameters is a structure
                        // would not work properly, see `tests/success/functions/overloading.petal`.
                        it.result.diagnostics.drain(diagnostic_count..);

                        if expression_type == it.result.types.invalid() {
                            return None;
                        }

                        Some(expression_type)
                    })
                else {
                    self.error(expression.span, "function call to '{function_name}' is too ambiguous. either too many functions exist, or no matching functions exist");
                    return self.result.types.invalid();
                };

                let type_arguments: Vec<TypeId> = function_call
                    .generic_type_arguments
                    .iter()
                    .map(|it| self.resolve(it))
                    .collect();

                if type_arguments.len() != signature.generic_type_parameter_count {
                    self.error(
                        expression.span,
                        format!(
                            "function has {} generic type parameter(s), but {} type argument(s) were passed",
                            signature.generic_type_parameter_count,
                            type_arguments.len()
                        ),
                    );

                    return self.result.types.invalid();
                }

                signature = signature.with_type_arguments(&mut self.result.types, &type_arguments);

                let call = Call {
                    function_id,
                    type_arguments,
                };

                self.result.function_calls.insert(expression.id, call);

                if signature.parameters.len() != function_call.arguments.len() {
                    self.error(
                        expression.span,
                        format!(
                            "function has {} parameter(s), but {} argument(s) were passed",
                            signature.parameters.len(),
                            function_call.arguments.len()
                        ),
                    );

                    return signature.return_type;
                }

                for (index, argument) in function_call.arguments.iter().enumerate() {
                    let parameter = &signature.parameters[index];

                    // The argument type might've been inferred already from the call to `find_closest_function`. Now,
                    // we
                    self.check_expression(argument, parameter.r#type, Context::FunctionArgument);
                }

                signature.return_type
            }

            ExpressionKind::BinaryOperation(binary_operation) => {
                // we can infer the expression on the left, and then use that to check it against the expression
                // on the right
                let left = self.infer_expression(&binary_operation.left, expected_type);
                self.check_expression(&binary_operation.right, left, Context::BinaryOperation);

                // Now that we have verified that the types match, we need to check whether aritmethic or comparison
                // is supported by the types.
                if binary_operation.operator.is_comparison() {
                    if self.ty(left).can_compare() {
                        self.result.types.boolean()
                    } else {
                        self.error(
                            expression.span,
                            format!("type '{}' does not support comparison", self.ty(left)),
                        );

                        self.result.types.invalid()
                    }
                } else {
                    if self.ty(left).can_do_arithmetic() {
                        left
                    } else {
                        self.error(
                            expression.span,
                            format!("type '{}' does not support arithmetic operations", self.ty(left)),
                        );

                        self.result.types.invalid()
                    }
                }
            }

            ExpressionKind::BooleanLiteral(_) => self.result.types.boolean(),

            ExpressionKind::StructureInitialization(initialization) => {
                self.check_structure_initialization(expression, initialization, expected_type)
            }

            ExpressionKind::FieldAccess(field_access) => {
                let Some(field) = self.resolve_field_access(expression, field_access) else {
                    return self.result.types.invalid();
                };

                field.r#type
            }

            ExpressionKind::StringLiteral(_) => self.result.types.string(),
        }
    }

    /// Attempts to resolve the local that corresponds to the provided identifier reference expression.
    pub(super) fn resolve_local_from_identifier_reference(
        &mut self,
        expression: &Expression,
        name: &String,
    ) -> Option<&Local> {
        let Some(local_id) = self.find_local(name) else {
            self.error(expression.span, format!("variable '{name}' does not exist"));
            return None;
        };

        self.result.identifier_locals.insert(expression.id, local_id);

        Some(&self.result.locals[&local_id])
    }

    /// Attempts to resolve the structure and field index that the [`FieldAccess`] is referring to.
    pub(super) fn resolve_field_access(
        &mut self,
        expression: &Expression,
        field_access: &FieldAccess,
    ) -> Option<&StructureField> {
        let receiver_type_id = self.infer_expression(&field_access.receiver, None);

        // The receiver of the field access should end up having the type of a structure.
        let TypeKind::Structure(structure_id) = *self.result.types.get(receiver_type_id) else {
            self.error(
                expression.span,
                "field access expressions can only be performed when the receiver is a structure type",
            );

            return None;
        };

        let structure = self.result.types.get_structure(structure_id);

        let Some(field) = structure.fields.iter().find(|it| it.name == field_access.name) else {
            self.error(
                expression.span,
                format!(
                    "structure '{}' does not have a field named '{}'",
                    structure.name, field_access.name
                ),
            );

            return None;
        };

        Some(field)
    }

    fn check_structure_initialization(
        &mut self,
        expression: &Expression,
        initialization: &StructureInitialization,
        expected_type: Option<TypeId>,
    ) -> TypeId {
        // a structure initialization can only be done when the expected type maps to a structure type.
        let Some(expected_type_id) = expected_type else {
            self.error(
                expression.span,
                "unable to check structure initialization expression without an expected type id",
            );
            return self.result.types.invalid();
        };

        let expected_type_kind = self.result.types.get(expected_type_id);
        let TypeKind::Structure(structure_id) = *expected_type_kind else {
            self.error(expression.span, format!("unable to check structure initialization expression when the expected type is '{expected_type_kind}'"));
            return self.result.types.invalid();
        };

        let structure = self.result.types.get_structure(structure_id).clone(); // fixme: clone

        // The structure initialization must have the exact same fields as the structure's definition.
        // If the structure initialization is missing a field, or has an extra field, we must report an error.
        for (initialization_name, initialization_value) in &initialization.fields {
            let Some(field) = structure.fields.iter().find(|it| &it.name == initialization_name) else {
                self.error(
                    initialization_value.span,
                    format!(
                        "initialization has field '{initialization_name}' that does not exist in the structure '{}'",
                        structure.name
                    ),
                );

                // Even though the expression is invalid because we do not have a field to check its type against,
                // we still want to check whether the expression itself is valid.
                self.infer_expression(initialization_value, None);
                continue;
            };

            self.check_expression(initialization_value, field.r#type, Context::VariableValue);
        }

        // Now that we have checked all of the fields in the initialization, we can loop over the fields in the
        // structure, and make sure that there is a matching one in the initialization.
        for field in &structure.fields {
            if !initialization.fields.contains_key(&field.name) {
                self.error(
                    expression.span,
                    format!(
                        "initialization is missing field '{}' for structure '{}'",
                        field.name, structure.name
                    ),
                );
            }
        }

        expected_type_id
    }
}
