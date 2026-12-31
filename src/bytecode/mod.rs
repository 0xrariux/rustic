//! In-process, verified scalar bytecode. The instruction slice is writable
//! only during compilation. There is deliberately no deserialiser.
//! Compile once with the same HostDef as check_source, then bind independent
//! caller-owned stacks to the resulting Program.
use crate::ast::*;
use crate::check::*;
use crate::diag::*;
use crate::{HostDef, CAP_FNS, CAP_VSTACK, FRAME_MAX};

mod compile;
mod vm;
pub use compile::compile;
pub use vm::{Stacks, Vm, STACKS_INIT};

#[derive(Clone, Copy)]
enum Op {
    Small,
    Literal,
    Constant,
    Load,
    Store(u16),
    Pop,
    Dup,
    Unary(u16),
    Binary(u16),
    Cast(u16),
    Primitive(u16),
    Jump,
    Branch(bool),
    Call(u16),
    Host(u16),
    Return,
    Assert,
}

/// Caller-provided code storage. Node indices are source maps, not operands.
#[derive(Clone, Copy)]
pub struct Instruction {
    op: Op,
    ty: u16,
    height: u16,
    arg: u32,
    node: u32,
}
pub const EMPTY: Instruction = Instruction {
    op: Op::Return,
    ty: TY_UNIT,
    height: 0,
    arg: 0,
    node: NODE_NIL,
};

fn width(t: u16) -> usize {
    usize::from(t != TY_UNIT && t != TY_NEVER)
}

fn scalar(t: u16) -> bool {
    (ty_is_int(t) && t != TY_INTLIT && !ty_is_128(t))
        || ty_is_float(t)
        || t == TY_BOOL
        || t == TY_STR
}

impl Instruction {
    // All supported non-unit values occupy exactly one slot.
    fn effect(self) -> (usize, usize) {
        use Op::*;
        match self.op {
            Small | Literal | Constant | Load => (0, 1),
            Store(_) | Pop | Assert | Branch(_) => (1, 0),
            Dup => (1, 2),
            Binary(_) => (2, 1),
            Unary(_) | Cast(_) => (1, 1),
            Primitive(_) => (1 + self.arg as usize, 1),
            Jump => (0, 0),
            Call(argc) | Host(argc) => (argc as usize, width(self.ty)),
            Return => (width(self.ty), 0),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CompileError {
    pub lo: u32,
    pub hi: u32,
    pub reason: &'static str,
}

pub struct Program<'a> {
    mem: &'a Mem,
    chk: &'a Chk,
    code: &'a [Instruction],
    entries: [u32; CAP_FNS],
}

impl Program<'_> {
    pub fn len(&self) -> usize {
        self.code.len()
    }
    pub fn is_empty(&self) -> bool {
        self.code.is_empty()
    }
    pub fn code_bytes(&self) -> usize {
        core::mem::size_of_val(self.code)
    }
}
