use petal_typecheck::{Structure, TypeId, TypeKind, Types};

pub(super) struct Layout {
    pub size: u32,
    pub align: u32,

    /// The offset between each field in a structure, or each member of an array.
    pub offsets: Vec<u32>,
}

impl Layout {
    pub fn of(types: &Types, id: TypeId) -> Self {
        match *types.get(id) {
            TypeKind::Boolean => Self::scalar(1),

            TypeKind::SignedInteger(bits) | TypeKind::UnsignedInteger(bits) => Self::scalar(u32::from(bits) / 8),

            TypeKind::Structure(id) => Self::structure(types, types.get_structure(id)),

            TypeKind::Void | TypeKind::Invalid => panic!("type has no layout"),
        }
    }

    fn scalar(size: u32) -> Self {
        Self {
            size,
            align: size,
            offsets: Vec::new(),
        }
    }

    fn structure(types: &Types, structure: &Structure) -> Self {
        let mut layout = Self {
            size: 0,
            align: 1,
            offsets: Vec::new(),
        };

        for field in &structure.fields {
            let inner = Self::of(types, field.r#type);
            let offset = layout.size.next_multiple_of(inner.align);
            layout.offsets.push(offset);
            layout.size = offset + inner.size;
            layout.align = layout.align.max(inner.align);
        }

        layout.size = layout.size.next_multiple_of(layout.align);
        layout
    }
}
