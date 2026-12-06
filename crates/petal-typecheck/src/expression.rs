use petal_ast::{Expression, ExpressionKind, Operator};

use crate::{TypeId, TypeKind, Typechecker};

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
                if let Some(local_id) = self.find_local(value) {
                    self.result.identifier_locals.insert(expression.id, local_id);
                    self.result.local_types[&local_id] // todo: this should be optional so that we dont panic
                } else {
                    self.error(expression.span, format!("variable '{value}' does not exist"));
                    self.result.types.invalid()
                }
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

                // fixme(clone): this is ugly
                let maybe_signature = self
                    .result
                    .function_signatures
                    .values()
                    .find(|it| &it.name == function_name)
                    .cloned();

                let Some(signature) = maybe_signature else {
                    self.error(expression.span, format!("function '{function_name}' does not exist"));

                    // fixme: i don't want to do this here
                    for argument in &function_call.arguments {
                        self.infer_expression(argument, None);
                    }

                    return self.result.types.invalid();
                };

                self.result.function_calls.insert(expression.id, signature.function_id);

                if signature.parameters.len() != function_call.arguments.len() {
                    self.error(
                        expression.span,
                        format!(
                            "function has {} parameter(s), but {} argument(s) were passed",
                            signature.parameters.len(),
                            function_call.arguments.len()
                        ),
                    );

                    // we don't return here, because we want to still check the expressions that we have for any errors
                }

                for (index, argument) in function_call.arguments.iter().enumerate() {
                    match signature.parameters.get(index) {
                        Some(parameter) => self.check_expression(argument, parameter.r#type, Context::FunctionArgument),
                        None => self.infer_expression(argument, None),
                    };
                }

                signature.return_type
            }

            ExpressionKind::BinaryOperation(binary_operation) => {
                // we can infer the expression on the left, and then use that to check it against the expression
                // on the right
                let left = self.infer_expression(&binary_operation.left, expected_type);
                self.check_expression(&binary_operation.right, left, Context::BinaryOperation);

                // for comparisons, the result of the operation will always be a boolean
                if binary_operation.operator == Operator::Equals || binary_operation.operator == Operator::NotEquals {
                    self.result.types.boolean()
                } else {
                    left
                }
            }

            ExpressionKind::BooleanLiteral(_) => self.result.types.boolean(),
        }
    }
}
