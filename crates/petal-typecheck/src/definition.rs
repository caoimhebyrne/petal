use petal_ast::{Definition, DefinitionKind};

use crate::{Parameter, Signature, Typechecker};

impl Typechecker {
    pub(super) fn declare_definition(&mut self, definition: &Definition) {
        match &definition.kind {
            DefinitionKind::Function(function) => {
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
                    self.result.local_types.insert(parameter.local_id, parameter.r#type);
                }

                let return_type = match &function.return_type {
                    Some(expression) => self.resolve(expression),
                    None => self.result.types.void(),
                };

                let signature = Signature {
                    function_id: function.id,
                    name: function.name.clone(),
                    parameters,
                    return_type,
                };

                self.result.function_signatures.insert(function.id, signature);
            }

            DefinitionKind::Type(_) => todo!(),
        }
    }

    pub(super) fn check_definition(&mut self, definition: &Definition) {
        match &definition.kind {
            DefinitionKind::Function(function) => {
                debug_assert!(
                    self.return_type.is_none(),
                    "tried to check a function definition, but the last one did not clean up properly"
                );

                // fixme(clone): bad
                let signature = self.result.function_signatures[&function.id].clone();

                self.return_type = Some(signature.return_type);
                self.check_block(&function.body, Some(&signature.parameters));
                self.return_type = None;

                let returns_value = !self.types_match(signature.return_type, self.result.types.void());
                if returns_value && !function.body.statements.iter().any(Self::always_returns) {
                    let span = function.return_type.as_ref().map_or(definition.span, |it| it.span);
                    self.error(span, "function is missing a return statement");
                }
            }

            DefinitionKind::Type(_) => todo!(),
        }
    }
}
