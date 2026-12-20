use std::{collections::HashMap, fmt::Display};

use petal_ast::FunctionId;

/// A unique ID assigned to a [`TypeKind`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TypeId(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StructureId(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypeKind {
    Void,
    Boolean,
    Pointer(TypeId),
    SignedInteger(u8),
    UnsignedInteger(u8),
    Structure(StructureId),
    Generic { function: FunctionId, index: u32 },
    Invalid,
}

impl TypeKind {
    pub fn is_signed_integer(&self) -> bool {
        matches!(self, TypeKind::SignedInteger(_))
    }

    pub fn can_compare(&self) -> bool {
        matches!(
            self,
            TypeKind::Boolean | TypeKind::SignedInteger(_) | TypeKind::UnsignedInteger(_) | TypeKind::Pointer(_)
        )
    }

    pub fn can_do_arithmetic(&self) -> bool {
        matches!(self, TypeKind::SignedInteger(_) | TypeKind::UnsignedInteger(_))
    }
}

impl Display for TypeKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Void => write!(f, "void"),
            Self::Boolean => write!(f, "boolean"),
            Self::Pointer(_) => write!(f, "pointer (?)"),
            Self::SignedInteger(bits) => write!(f, "i{bits}"),
            Self::UnsignedInteger(bits) => write!(f, "u{bits}"),
            Self::Generic { index, .. } => write!(f, "generic.{index}"),
            Self::Structure(id) => write!(f, "structure `{}`", id.0),
            Self::Invalid => write!(f, "<invalid>"),
        }
    }
}

pub struct Types {
    /// For lookup from [`TypeId`] -> [`TypeKind`].
    vec: Vec<TypeKind>,
    structures: Vec<Structure>,

    /// For lookup from [`TypeKind`] -> [`TypeId`].
    map: HashMap<TypeKind, TypeId>,

    named: HashMap<String, TypeId>,

    /// The ID of the built-in [`TypeKind::Void`] type.
    void: TypeId,

    /// The ID of the built-in [`TypeKind::Boolean`] type.
    boolean: TypeId,

    /// The ID of the built-in [`TypeKind::Invalid`] type.
    invalid: TypeId,

    string: TypeId,
}

impl Default for Types {
    /// Create a new [`Types`] with the built-in types already interned.
    fn default() -> Self {
        let mut types = Self {
            vec: Vec::new(),
            structures: Vec::new(),
            named: HashMap::new(),
            map: HashMap::new(),
            void: TypeId(0),
            boolean: TypeId(0),
            invalid: TypeId(0),
            string: TypeId(0),
        };

        types.void = types.intern(TypeKind::Void);
        types.boolean = types.intern(TypeKind::Boolean);
        types.invalid = types.intern(TypeKind::Invalid);

        let u8_type = types.intern(TypeKind::UnsignedInteger(8));
        let pointer = types.intern(TypeKind::Pointer(u8_type));
        let length = types.intern(TypeKind::UnsignedInteger(64));

        types.string = types
            .add_structure(Structure {
                name: "string".to_string(),
                fields: vec![
                    StructureField {
                        name: "pointer".to_string(),
                        r#type: pointer,
                    },
                    StructureField {
                        name: "length".to_string(),
                        r#type: length,
                    },
                ],
            })
            .expect("string is the first named type");

        types
    }
}

impl Types {
    pub fn substitute_generic_type(&mut self, id: TypeId, type_arguments: &[TypeId]) -> TypeId {
        match *self.get(id) {
            TypeKind::Generic { index, .. } => type_arguments[index as usize],

            TypeKind::Pointer(inner) => {
                let inner = self.substitute_generic_type(inner, type_arguments);
                self.intern(TypeKind::Pointer(inner))
            }

            _ => id,
        }
    }

    /// Return the ID of the built-in [`TypeKind::Void`] type.
    pub const fn void(&self) -> TypeId {
        self.void
    }

    /// Return the ID of the built-in [`TypeKind::Boolean`] type.
    pub const fn boolean(&self) -> TypeId {
        self.boolean
    }

    /// Return the ID of the built-in [`TypeKind::Invalid`] type.
    pub const fn invalid(&self) -> TypeId {
        self.invalid
    }

    pub const fn string(&self) -> TypeId {
        self.string
    }

    /// Retrieves the [`TypeKind`] associated with the provided [`TypeId`].
    ///
    /// # Panics
    ///
    /// This function will panic if the [`TypeId`] was not produced by this [`Types`].
    pub fn get(&self, id: TypeId) -> &TypeKind {
        self.vec
            .get(id.0 as usize)
            .expect("type id does not have an associated kind")
    }

    /// Retrieves the [`TypeKind`] for a type by its name.
    pub fn get_by_name(&self, name: &str) -> Option<TypeId> {
        self.named.get(name).copied()
    }

    /// Sets the name for a [`TypeId`], returning false if a type with the provided name already exists.
    pub fn set_name(&mut self, name: String, id: TypeId) -> bool {
        if self.named.contains_key(&name) {
            return false;
        }

        self.named.insert(name, id);
        true
    }

    /// # Panics
    ///
    /// This function will panic if the [`StructureId`] was not produced by this [`Types`].
    pub fn get_structure(&self, structure_id: StructureId) -> &Structure {
        self.structures
            .get(structure_id.0 as usize)
            .expect("structure id does not have an associated definition")
    }

    /// # Panics
    ///
    /// This function will panic if the [`StructureId`] was not produced by this [`Types`].
    pub fn get_structure_mut(&mut self, structure_id: StructureId) -> &mut Structure {
        self.structures
            .get_mut(structure_id.0 as usize)
            .expect("structure id does not have an associated definition")
    }

    /// # Panics
    ///
    /// This function will panic if more than [`u32::MAX`] structures are created.
    pub fn add_structure(&mut self, structure: Structure) -> Option<TypeId> {
        // if another type already exists with the name, then we should not add it.
        if self.get_by_name(&structure.name).is_some() {
            return None;
        }

        let structure_name = structure.name.clone();

        // otherwise, we can add the structure to the vec after allocating its id.
        let structure_id = StructureId(u32::try_from(self.structures.len()).expect("too many structures"));
        self.structures.push(structure);

        // then, we can assign the name to the type
        let type_id = self.intern(TypeKind::Structure(structure_id));
        if !self.set_name(structure_name, type_id) {
            return None;
        }

        Some(type_id)
    }

    /// Return a [`TypeId`] for the provided [`TypeKind`].
    ///
    /// If the [`TypeKind`] has already been passed to this function, then its existing type ID will be returned.
    ///
    /// # Panics
    ///
    /// This function will panic if more than [`u32::MAX`] types are interned.
    pub fn intern(&mut self, kind: TypeKind) -> TypeId {
        // If the type has already been allocated, then we can just return it.
        if let Some(id) = self.map.get(&kind) {
            return *id;
        }

        // Otherwise, we can assign a new ID to it, and add it to both the vec and the map.
        let id = TypeId(u32::try_from(self.vec.len()).expect("too many types were interned"));
        self.vec.push(kind);
        self.map.insert(kind, id);
        id
    }
}

#[derive(Debug, Clone)]
pub struct Structure {
    pub name: String,
    pub fields: Vec<StructureField>,
}

#[derive(Debug, Clone)]
pub struct StructureField {
    pub name: String,
    pub r#type: TypeId,
}
