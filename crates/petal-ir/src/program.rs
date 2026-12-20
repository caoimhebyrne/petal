use std::fmt::Display;

use petal_core::{Id, IdVec};
use petal_typecheck::TypeId;

use crate::{Instruction, Terminator};

#[derive(Debug, Default)]
pub struct Program {
    /// The functions defined within this program.
    pub functions: IdVec<FunctionId, Function>,
}

/// A function defined within a program.
#[derive(Debug)]
pub struct Function {
    /// The name of the function, as defined by the user.
    pub name: String,

    /// The ID of the type that the function returns.
    pub return_type_id: TypeId,

    /// The types of each stack variable allocated by the function.
    pub stack_variables: IdVec<StackVariableId, TypeId>,

    /// The types of each value used within the function.
    pub values: IdVec<ValueId, TypeId>,

    /// The blocks that contain instructions within the function.
    pub blocks: IdVec<BlockId, Block>,

    pub is_external: bool,
}

impl Function {
    pub fn new(name: String, return_type_id: TypeId, is_external: bool) -> Self {
        Self {
            name,
            return_type_id,
            stack_variables: IdVec::default(),
            values: IdVec::default(),
            blocks: IdVec::default(),
            is_external,
        }
    }
}

/// A block of instructions within a program.
/// Each block has inputs, instructions, and a terminator.
#[derive(Default, Debug)]
pub struct Block {
    /// This will be the parameters of a function for the first block in a function.
    pub inputs: Vec<ValueId>,

    pub instructions: Vec<Instruction>,

    /// Every block should have a terminator before it goes into code generation.
    pub terminator: Option<Terminator>,
}

impl Block {
    pub fn new(inputs: Vec<ValueId>) -> Self {
        Self {
            inputs,
            instructions: Vec::new(),
            terminator: None,
        }
    }
}

/// A unique ID assigned to a function within a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FunctionId(u32);

impl FunctionId {
    pub fn as_u32(self) -> u32 {
        self.0
    }
}

/// A unique ID assigned to a stack variable within a function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StackVariableId(u32);

/// A unique ID assigned to a value within a function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ValueId(u32);

/// A unique ID assigned to a block within a function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockId(u32);

impl Id for FunctionId {
    fn from_index(index: usize) -> Self {
        Self(index.try_into().expect("too many stack variables"))
    }

    fn index(self) -> usize {
        self.0 as usize
    }
}

impl Display for FunctionId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "function{}", self.0)
    }
}

impl Id for StackVariableId {
    fn from_index(index: usize) -> Self {
        Self(index.try_into().expect("too many stack variables"))
    }

    fn index(self) -> usize {
        self.0 as usize
    }
}

impl Display for StackVariableId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "stack{}", self.0)
    }
}

impl Id for ValueId {
    fn from_index(index: usize) -> Self {
        Self(index.try_into().expect("too many values"))
    }

    fn index(self) -> usize {
        self.0 as usize
    }
}

impl Display for ValueId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "value{}", self.0)
    }
}

impl Id for BlockId {
    fn from_index(index: usize) -> Self {
        Self(index.try_into().expect("too many blocks"))
    }

    fn index(self) -> usize {
        self.0 as usize
    }
}

impl Display for BlockId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "block{}", self.0)
    }
}
