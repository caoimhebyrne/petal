use petal_typecheck::{Structure, TypeId, TypeKind, Types};

pub(super) struct Layout {
    /// The size (in bytes) of this type.
    pub size: u32,

    /// The alignment (in bytes) of this type.
    /// For single types, this is always equal to its size.
    /// For multiple types, this is equal to the largest alignment of its fields.
    pub alignment: u32,
}

pub(super) struct StructureLayout {
    /// Where each field starts within the structure.
    pub offsets: Vec<u32>,

    /// The size of the structure.
    pub size: u32,

    /// The largest alignment of a field within the structure.
    pub alignment: u32,
}

impl Layout {
    pub fn scalar(size: u32) -> Self {
        Self { size, alignment: size }
    }

    pub fn new(types: &Types, type_id: TypeId) -> Self {
        let type_kind = types.get(type_id);
        match type_kind {
            TypeKind::Boolean => Self::scalar(1),
            TypeKind::SignedInteger(bits) | TypeKind::UnsignedInteger(bits) => Self::scalar(u32::from(*bits) / 8),
            TypeKind::Pointer(_) => Self::scalar(8), // todo: this assumes the system is 64-bit

            TypeKind::Structure(structure_id) => {
                let layout = StructureLayout::new(types, types.get_structure(*structure_id));
                Self {
                    size: layout.size,
                    alignment: layout.alignment,
                }
            }

            TypeKind::Generic { .. } => unreachable!("generic type should've been removed during IR generation"),

            TypeKind::Void => unreachable!("cannot get layout of void type"),

            TypeKind::Invalid => unreachable!("cannot get layout of invalid type"),
        }
    }
}

impl StructureLayout {
    pub fn new(types: &Types, structure: &Structure) -> Self {
        let mut layout = Self {
            offsets: Vec::new(),
            size: 0,
            alignment: 1,
        };

        for field in &structure.fields {
            layout.add_field(&Layout::new(types, field.r#type));
        }

        layout.size = layout.size.next_multiple_of(layout.alignment);
        layout
    }

    fn add_field(&mut self, field: &Layout) {
        // the size is the end of the last field
        let offset = self.size.next_multiple_of(field.alignment);
        self.offsets.push(offset);

        self.size = offset + field.size;
        self.alignment = self.alignment.max(field.alignment);
    }
}
