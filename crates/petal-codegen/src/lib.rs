use std::collections::HashMap;

use cranelift::{
    module::{self, FuncId, Module},
    native, object,
    prelude::*,
};
use petal_ast::{Definition, DefinitionKind, FunctionId};
use petal_typecheck::{TypeId, TypeKind, TypecheckerResult};

use crate::function::FunctionCodegen;

mod expression;
mod function;
mod layout;
mod statement;

struct Codegen<'a> {
    builder_context: FunctionBuilderContext,
    check_result: &'a TypecheckerResult,
    context: codegen::Context,
    dump_ir: bool,
    func_ids: HashMap<FunctionId, FuncId>,
    module: object::ObjectModule,
}

impl<'a> Codegen<'a> {
    /// Create a new Cranelift [`Codegen`].
    ///
    /// The code for this codegen has been based off the JIT demo, and has been adjusted to emit an object instead of
    /// a JIT module.
    ///
    /// <https://github.com/bytecodealliance/cranelift-jit-demo/blob/main/src/jit.rs>
    fn new<V>(check_result: &'a TypecheckerResult, object_name: V, dump_ir: bool) -> Self
    where
        V: Into<Vec<u8>>,
    {
        let flags_builder = settings::builder();

        let isa_builder = native::builder().expect("host machine is not supported by cranelift");

        let isa = isa_builder
            .finish(settings::Flags::new(flags_builder))
            .expect("failed to build isa");

        let object_builder = object::ObjectBuilder::new(isa, object_name, module::default_libcall_names())
            .expect("failed to create objectbuilder");

        let module = object::ObjectModule::new(object_builder);

        Self {
            builder_context: FunctionBuilderContext::new(),
            check_result,
            context: module.make_context(),
            dump_ir,
            func_ids: HashMap::new(),
            module,
        }
    }
}

impl Codegen<'_> {
    /// Finishes compilation by returning the bytes of the final object file.
    fn finish(self) -> Vec<u8> {
        let product = self.module.finish();
        product.emit().expect("failed to emit object")
    }
}

impl Codegen<'_> {
    fn declare_definition(&mut self, definition: &Definition) {
        match &definition.kind {
            DefinitionKind::Function(function) => {
                let function_signature = &self.check_result.function_signatures[&function.id];

                let mut signature = self.module.make_signature();

                for parameter in &function_signature.parameters {
                    let r#type = Self::type_of(&self.module, self.check_result, parameter.r#type);
                    signature.params.push(AbiParam::new(r#type));
                }

                if function_signature.return_type != self.check_result.types.void() {
                    let return_type = Self::type_of(&self.module, self.check_result, function_signature.return_type);
                    signature.returns.push(AbiParam::new(return_type));
                }

                let id = self
                    .module
                    .declare_function(&function.name, module::Linkage::Export, &signature)
                    .expect("failed to declare function");

                self.func_ids.insert(function.id, id);
            }

            // type definitions are handled when their defined types are used
            DefinitionKind::Type(_) => {}
        }
    }

    /// Visits a top level definition in a program.
    fn visit_definition(&mut self, definition: &Definition) {
        match &definition.kind {
            DefinitionKind::Function(function) => {
                let id = self.func_ids[&function.id];
                self.context.func.signature = self.module.declarations().get_function_decl(id).signature.clone();

                let function_codegen = FunctionCodegen {
                    builder: FunctionBuilder::new(&mut self.context.func, &mut self.builder_context),
                    check_result: self.check_result,
                    func_ids: &self.func_ids,
                    locals: HashMap::new(),
                    module: &mut self.module,
                };

                function_codegen.build(function);

                if self.dump_ir {
                    println!("; {}", function.name);
                    // Name the function after its id so that it matches how call sites refer to it.
                    self.context.func.name = codegen::ir::UserFuncName::user(0, id.as_u32());
                    println!("{}", self.context.func);
                }

                self.module
                    .define_function(id, &mut self.context)
                    .expect("failed to define function");

                self.module.clear_context(&mut self.context);
            }

            // type definitions are handled when their defined types are used
            DefinitionKind::Type(_) => {}
        }
    }
}

impl Codegen<'_> {
    /// Converts a Petal type into a Cranelift type.
    pub fn type_of(module: &object::ObjectModule, check_result: &TypecheckerResult, id: TypeId) -> Type {
        match check_result.types.get(id) {
            TypeKind::SignedInteger(bits) | TypeKind::UnsignedInteger(bits) => {
                Type::int(u16::from(*bits)).expect("failed to create int type")
            }
            TypeKind::Boolean => types::I8,
            TypeKind::Structure(_) => module.target_config().pointer_type(),
            TypeKind::Void => panic!("unexpected void type"),
            TypeKind::Invalid => panic!("unexpected invalid type"),
        }
    }
}

pub fn codegen(check_result: &TypecheckerResult, definitions: &[Definition], dump_ir: bool) -> Vec<u8> {
    let mut codegen = Codegen::new(check_result, "main", dump_ir);

    for definition in definitions {
        codegen.declare_definition(definition);
    }

    for definition in definitions {
        codegen.visit_definition(definition);
    }

    codegen.finish()
}
