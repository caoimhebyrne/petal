use std::fmt::Display;

use crate::{BlockId, FunctionId, StackVariableId, ValueId};

#[derive(Debug)]
pub struct Instruction {
    pub kind: InstructionKind,

    /// The ID of the value that this instruction returns when evaluated.
    pub result: Option<ValueId>,
}

#[derive(Debug)]
pub enum InstructionKind {
    IntegerConstant(i64),
    StackAddress(StackVariableId),
    FieldAddress {
        base: ValueId,
        index: usize,
    },
    DataConstant(Vec<u8>),
    Load(ValueId), // must be of a pointer type
    Store(ValueId /* must be of a pointer type */, ValueId),
    Arithmetic {
        operation: ArithmethicOperation,
        left: ValueId,
        right: ValueId,
    },
    Compare {
        comparison: Comparison,
        left: ValueId,
        right: ValueId,
    },
    Call {
        function_id: FunctionId,
        arguments: Vec<ValueId>,
    },
}

impl Display for InstructionKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::IntegerConstant(value) => write!(f, "{value}"),
            Self::DataConstant(bytes) => write!(f, "<{} byte{}>", bytes.len(), if bytes.len() == 1 { "" } else { "s" }),
            Self::StackAddress(stack_variable_id) => write!(f, "addr.stack {stack_variable_id}"),
            Self::Load(address) => write!(f, "load {address}"),
            Self::Store(address, value_id) => write!(f, "store {value_id}, {address}"),
            Self::Arithmetic { operation, left, right } => write!(f, "arithmetic.{operation} {left}, {right}"),

            Self::Compare {
                comparison,
                left,
                right,
            } => write!(f, "compare.{comparison} {left}, {right}"),

            Self::Call { function_id, arguments } => {
                write!(f, "call {function_id} (")?;

                for (index, argument) in arguments.iter().enumerate() {
                    write!(f, "{argument}")?;

                    if index < arguments.len() - 1 {
                        write!(f, ", ")?;
                    }
                }

                write!(f, ")")
            }

            Self::FieldAddress { base, index } => write!(f, "addr.field {base}, {index}"),
        }
    }
}

#[derive(Debug)]
pub enum ArithmethicOperation {
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl Display for ArithmethicOperation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Add => write!(f, "add"),
            Self::Subtract => write!(f, "subtract"),
            Self::Multiply => write!(f, "multiply"),
            Self::Divide => write!(f, "divide"),
        }
    }
}

#[derive(Debug)]
pub enum Comparison {
    EqualTo,
    NotEqualTo,
    GreaterThan,
    LessThan,
    GreaterThanOrEqualTo,
    LessThanOrEqualTo,
}

impl Display for Comparison {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EqualTo => write!(f, "equal-to"),
            Self::NotEqualTo => write!(f, "not-equal-to"),
            Self::GreaterThan => write!(f, "greater-than"),
            Self::LessThan => write!(f, "less-than"),
            Self::GreaterThanOrEqualTo => write!(f, "greater-than-or-equal-to"),
            Self::LessThanOrEqualTo => write!(f, "less-than-or-equal-to"),
        }
    }
}

#[derive(Debug)]
pub enum Terminator {
    Return(Option<ValueId>),
    Branch {
        condition: ValueId,
        then_block: BlockId,
        else_block: BlockId,
    },
    Jump(BlockId),
}

impl Display for Terminator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Return(Some(value_id)) => write!(f, "return {value_id}"),
            Self::Return(None) => write!(f, "return"),
            Self::Branch {
                condition,
                then_block,
                else_block,
            } => write!(f, "branch {condition}: {then_block}, {else_block}"),
            Self::Jump(block_id) => write!(f, "jump {block_id}"),
        }
    }
}
