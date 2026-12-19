use petal_ast::{Definition, DefinitionKind, TypeDefinitionKind};

use crate::{Local, Parameter, Signature, Structure, StructureField, TypeKind, Typechecker};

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
                    self.result.locals.insert(parameter.local_id, Local {
                        type_id: parameter.r#type,
                        is_mutable: false,
                    });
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

            DefinitionKind::Type(r#type) => {
                match r#type.kind {
                    TypeDefinitionKind::Structure(_) => {
                        // we won't resolve any types within the definition, we'll wait until we check the definition
                        // in the next pass.
                        let structure = Structure {
                            name: r#type.name.clone(),
                            fields: Vec::new(),
                        };

                        let Some(type_id) = self.result.types.add_structure(structure) else {
                            return self.error(
                                definition.span,
                                format!("another type exists with the name '{}'", r#type.name),
                            );
                        };

                        self.result.type_definitions.insert(r#type.id, type_id);
                    }
                }
            }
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

            DefinitionKind::Type(r#type) => {
                // fixme(clone): bad
                let type_id = self.result.type_definitions[&r#type.id];

                match &r#type.kind {
                    TypeDefinitionKind::Structure(structure_definition) => {
                        // the type kind should refer to a structure definition
                        let TypeKind::Structure(structure_id) = *self.result.types.get(type_id) else {
                            return self.error(
                                definition.span,
                                "type definition's id did not return a structure type kind?",
                            );
                        };

                        let fields = structure_definition
                            .fields
                            .iter()
                            .map(|it| {
                                let r#type = self.resolve(&it.r#type);
                                StructureField {
                                    name: it.name.clone(),
                                    r#type,
                                }
                            })
                            .collect();

                        let structure = self.result.types.get_structure_mut(structure_id);

                        debug_assert!(
                            structure.fields.is_empty(),
                            "tried to check a structure definition, but it already has fields?"
                        );

                        structure.fields = fields;
                    }
                }
            }
        }
    }
}
