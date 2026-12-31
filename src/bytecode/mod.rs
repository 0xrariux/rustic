//! Verified in-process bytecode. Only compilation borrows Mem, Chk and the
//! host signatures. Code and VM stacks live in separate caller-owned buffers.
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
    Load,
    Store(u16),
    Pop,
    Dup,
    Unary(u16),
    Binary(u16),
    BinaryImmediate(u16),
    Cast(u16),
    Primitive(u16),
    Jump,
    Branch(bool),
    Call(u16),
    Host(u16),
    Return,
    Assert,
    // Address values are indices into the VM's locals buffer.
    Address,
    Offset,
    IndexAddress,
    Read,
    Write(u16),
    Project(u16),
    Index,
    Reserve,
    InitField,
    Repeat,
    Unreachable,
    // Non-executable type descriptors for external arguments and host replies.
    Slot,
}

/// Fixed-size code storage, including source spans and boundary type descriptors.
#[derive(Clone, Copy)]
pub struct Instruction {
    op: Op,
    ty: u16,
    height: u16,
    arg: u32,
    // Upper bits for immediate operands, flattened slot count otherwise.
    extra: u32,
    span: Span,
}

pub const EMPTY: Instruction = Instruction {
    op: Op::Return,
    ty: TY_UNIT,
    height: 0,
    arg: 0,
    extra: 0,
    span: SPAN_NONE,
};

fn scalar(t: u16) -> bool {
    (ty_is_int(t) && t != TY_INTLIT && !ty_is_128(t))
        || ty_is_float(t)
        || t == TY_BOOL
        || t == TY_STR
        || ty_is_enum(t)
}

fn aggregate(t: u16) -> bool {
    ty_is_struct(t) || ty_is_arr(t)
}

impl Instruction {
    fn effect(self) -> (usize, usize) {
        use Op::*;
        let n = self.extra as usize;
        match self.op {
            Small | Address => (0, 1),
            Load | Reserve => (0, n),
            Store(_) | Pop | InitField | Return => (n, 0),
            Assert | Branch(_) => (1, 0),
            Dup => (1, 2),
            Binary(_) | IndexAddress => (2, 1),
            Unary(_) | Cast(_) | Offset | BinaryImmediate(_) => (1, 1),
            Primitive(_) => (1 + self.arg as usize, 1),
            Jump | Unreachable | Slot => (0, 0),
            Call(argc) | Host(argc) => (argc as usize, n),
            Read => (1, n),
            Write(_) => (n + 1, 0),
            Project(base) => (base as usize, n),
            Index => (self.arg as usize * n + 1, n),
            Repeat => (self.arg as usize, n),
        }
    }

    fn descriptors(self) -> usize {
        if matches!(self.op, Op::Host(_)) && aggregate(self.ty) {
            self.extra as usize
        } else {
            0
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CompileError {
    pub lo: u32,
    pub hi: u32,
    pub reason: &'static str,
}

#[derive(Clone, Copy, Default)]
struct Entry {
    pc: u32,
    frame: u16,
    args: u16,
}

/// Bounded reservation used by the CLI and the differential harness. Arrays
/// may occupy many slots despite a short spelling. Keep the original absolute
/// code limit even for a script with many uses of a large aggregate constant.
/// Embedders may supply any buffer length and handle a capacity diagnostic.
pub fn code_capacity(mem: &Mem, chk: &Chk) -> usize {
    let mut count = 4 * mem.node_n + chk.fn_n;
    if chk.arr_n != 0 || chk.struct_n != 0 {
        for (i, n) in mem.nodes[..mem.node_n].iter().enumerate() {
            if n.kind == N_PARAM
                || (n.kind == N_CALL && chk.res[i] & RES_HOST != 0)
                || (n.kind == N_NAME && chk.res[i] & RES_CONST != 0)
            {
                let t = chk.ty[i];
                if aggregate(t) {
                    count = count.saturating_add(chk.size_of(t) as usize);
                }
            }
        }
    }
    count.min(4 * crate::CAP_NODES + CAP_FNS)
}

/// An immutable program. Only the instruction buffer must outlive this value.
/// Resolve public entry indices with fn_find_name before recycling the checker.
pub struct Program<'a> {
    code: &'a [Instruction],
    entries: [Entry; CAP_FNS],
    functions: usize,
    strings: usize,
    descriptors: usize,
}

impl Program<'_> {
    /// Number of executable instructions, excluding ABI descriptors.
    pub fn len(&self) -> usize {
        self.code.len() - self.descriptors
    }
    pub fn is_empty(&self) -> bool {
        self.code.is_empty()
    }
    /// Total bytes used in the code buffer, including ABI descriptors.
    pub fn code_bytes(&self) -> usize {
        core::mem::size_of_val(self.code)
    }
}

/// Optional copy of the active string table for hosts that resolve string IDs
/// after releasing the compiler. The bytecode itself only compares IDs.
pub struct Strings<'a> {
    entries: &'a [StrEntry],
    bytes: &'a [u8],
}

impl<'a> Strings<'a> {
    pub fn copy_from(chk: &Chk, entries: &'a mut [StrEntry], bytes: &'a mut [u8]) -> Option<Self> {
        let entries = entries.get_mut(..chk.str_n)?;
        let bytes = bytes.get_mut(..chk.pool_n)?;
        entries.copy_from_slice(&chk.strs[..chk.str_n]);
        bytes.copy_from_slice(&chk.str_pool[..chk.pool_n]);
        Some(Self { entries, bytes })
    }
    pub fn str_bytes(&self, id: u32) -> Option<&[u8]> {
        let s = self.entries.get(id as usize)?;
        self.bytes
            .get(s.off as usize..s.off as usize + s.len as usize)
    }
}
