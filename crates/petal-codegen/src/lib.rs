use std::collections::HashMap;

use cranelift::{
    module::{self, FuncId, Linkage, Module},
    native,
    object::{ObjectBuilder, ObjectModule},
    prelude::*,
};
use petal_ir::{Function, FunctionId, Program};
use petal_typecheck::{TypeId, TypeKind, Types};

use crate::function::FunctionCodegen;

mod function;
mod layout;

struct Codegen<'a> {
    cranelift_function_ids: HashMap<FunctionId, FuncId>,

    module: ObjectModule,

    pointer_type: Type,

    types: &'a Types,
}

impl<'a> Codegen<'a> {
    /// Create a new Cranelift [`Codegen`].
    ///
    /// The code for this codegen has been based off the JIT demo, and has been adjusted to emit an object instead of
    /// a JIT module.
    ///
    /// <https://github.com/bytecodealliance/cranelift-jit-demo/blob/main/src/jit.rs>
    fn new(types: &'a Types, object_name: impl Into<Vec<u8>>) -> Self {
        let mut flags_builder = settings::builder();

        // Imported symbols must be addressed through the GOT, as some linkers (notably macOS') reject absolute
        // relocations within the text section.
        flags_builder
            .set("is_pic", "true")
            .expect("failed to enable position-independent code");

        let isa_builder = native::builder().expect("host machine is not supported by cranelift");

        let isa = isa_builder
            .finish(settings::Flags::new(flags_builder))
            .expect("failed to build isa");

        let pointer_type = isa.pointer_type();

        let object_builder = ObjectBuilder::new(isa, object_name, module::default_libcall_names())
            .expect("failed to create objectbuilder");

        let module = ObjectModule::new(object_builder);

        Self {
            cranelift_function_ids: HashMap::new(),
            module,
            pointer_type,
            types,
        }
    }
}

impl Codegen<'_> {
    pub fn type_of(&self, type_id: TypeId) -> Type {
        match self.types.get(type_id) {
            TypeKind::SignedInteger(bits) | TypeKind::UnsignedInteger(bits) => {
                Type::int(u16::from(*bits)).expect("invalid integer type")
            }

            TypeKind::Boolean => types::I8,
            TypeKind::Pointer(_) => self.module.target_config().pointer_type(),

            TypeKind::Generic { .. } => unreachable!("generic type should've been removed during IR generation"),

            TypeKind::Structure(_) => unreachable!("structure cannot be used as a value type"),
            TypeKind::Void => unreachable!("void cannot be used as a value type"),
            TypeKind::Invalid => unreachable!("encountered invalid type kind"),
        }
    }
}

impl Codegen<'_> {
    pub fn declare_function(&mut self, function_id: FunctionId, function: &Function) {
        let mut signature = self.module.make_signature();

        // The inputs to the entry block are the parameters of the function.
        let entry_block = function.blocks.iter_items().next().expect("function has no blocks");

        for value_id in &entry_block.inputs {
            let value_type_id = function.values[*value_id];
            let value_type = self.type_of(value_type_id);
            signature.params.push(AbiParam::new(value_type));
        }

        if function.return_type_id != self.types.void() {
            let r#type = self.type_of(function.return_type_id);
            signature.returns.push(AbiParam::new(r#type));
        }

        // We can have multiple functions with the same name but different signatures, but each function name needs to
        // be unique. We create a mangled name for functions, except for the `main` function, it will always have its
        // true name.
        let function_name = if function.name == "main" || function.is_external {
            &function.name
        } else {
            &format!("fn_{}_{}", function_id, function.name)
        };

        let linkage = if function.is_external {
            Linkage::Import
        } else {
            Linkage::Export
        };

        let cranelift_function_id = self
            .module
            .declare_function(function_name, linkage, &signature)
            .expect("failed to declare function");

        self.cranelift_function_ids.insert(function_id, cranelift_function_id);
    }

    pub fn define_function(&mut self, function_id: FunctionId, function: &Function, dump_backend_ir: bool) {
        if function.is_external {
            return;
        }

        let cranelift_function_id = self.cranelift_function_ids[&function_id];
        let declaration = self.module.declarations().get_function_decl(cranelift_function_id);

        // todo(perf): cranelift suggests re-using the contexts
        let mut context = self.module.make_context();
        let mut builder_context = FunctionBuilderContext::new();

        context.func.signature = declaration.signature.clone();
        context.func.name = codegen::ir::UserFuncName::user(0, function_id.as_u32());

        let builder = FunctionBuilder::new(&mut context.func, &mut builder_context);
        FunctionCodegen::new(self, builder, function).build();

        if dump_backend_ir {
            println!("; {}", function.name);
            println!("{}", context.func);
        }

        self.module
            .define_function(cranelift_function_id, &mut context)
            .expect("failed to define function");
    }
}

impl Codegen<'_> {
    /// Finishes compilation by returning the bytes of the final object file.
    fn finish(self) -> Vec<u8> {
        let product = self.module.finish();
        product.emit().expect("failed to emit object")
    }
}

pub fn codegen(types: &Types, program: &Program, dump_backend_ir: bool) -> Vec<u8> {
    if dump_backend_ir {
        println!("=== backend ir:");
    }

    let mut codegen = Codegen::new(types, "main");

    for (function_id, function) in program.functions.iter() {
        codegen.declare_function(function_id, function);
    }

    for (function_id, function) in program.functions.iter() {
        codegen.define_function(function_id, function, dump_backend_ir);
    }

    codegen.finish()
}
