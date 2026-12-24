use std::{collections::HashMap, fmt::Display};

use petal_ast::FunctionId;

/// A unique ID assigned to a [`TypeKind`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TypeId(u32);

impl TypeId {
    pub const INVALID: TypeId = TypeId(0);
    pub const VOID: TypeId = TypeId(1);
    pub const BOOLEAN: TypeId = TypeId(2);
    pub const STRING: TypeId = TypeId(3);

    pub fn matches(self, other: TypeId) -> bool {
        self == other || self == TypeId::INVALID || other == TypeId::INVALID
    }
}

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

pub struct TypeDisplay<'a> {
    types: &'a Types,
    type_kind: TypeKind,
}

impl Display for TypeDisplay<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.type_kind {
            TypeKind::Boolean => write!(f, "boolean"),
            TypeKind::Generic { index, .. } => write!(f, "generic {index}"),
            TypeKind::Pointer(inner) => write!(f, "*{}", self.types.display(*inner)),
            TypeKind::Invalid => write!(f, "invalid"),
            TypeKind::Void => write!(f, "void"),
            TypeKind::SignedInteger(bits) => write!(f, "i{bits}"),
            TypeKind::UnsignedInteger(bits) => write!(f, "u{bits}"),
            TypeKind::Structure(structure_id) => {
                let structure = self.types.get_structure(*structure_id);
                write!(f, "{}", structure.name)
            }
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
}

impl Default for Types {
    /// Create a new [`Types`] with the built-in types already interned.
    fn default() -> Self {
        let mut types = Self {
            vec: Vec::new(),
            structures: Vec::new(),
            named: HashMap::new(),
            map: HashMap::new(),
        };

        assert_eq!(types.intern(TypeKind::Invalid), TypeId::INVALID);
        assert_eq!(types.intern(TypeKind::Void), TypeId::VOID);
        assert_eq!(types.intern(TypeKind::Boolean), TypeId::BOOLEAN);

        types
    }
}

impl Types {
    pub fn display(&'_ self, type_id: TypeId) -> TypeDisplay<'_> {
        self.display_kind(*self.get(type_id))
    }

    pub fn display_kind(&'_ self, type_kind: TypeKind) -> TypeDisplay<'_> {
        TypeDisplay { types: self, type_kind }
    }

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
