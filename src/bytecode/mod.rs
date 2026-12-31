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
    WideUnary(u16),
    WideBinary(u16),
    WideCast(u16),
    WidePrimitive(u16),
    WideDup,
    NarrowShift,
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
    SliceIndex,
    Subslice(bool),
    Str(bool),
    Read,
    Write(u16),
    Project(u16),
    // Copy a value from a checked depth, or keep a tag and active fields
    // while zero-extending/truncating the inactive tail of a variant.
    Pick,
    Resize(u16),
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
    matches!(t, TY_BOOL..=TY_U64 | TY_ISIZE..=TY_STR | TY_F32) || ty_is_enum(t)
}

fn aggregate(t: u16) -> bool {
    ty_is_struct(t) || ty_is_arr(t) || ty_is_tuple(t)
}

impl Instruction {
    #[inline]
    fn effect(self) -> (usize, usize) {
        use Op::*;
        let n = self.extra as usize;
        match self.op {
            Small | Address => (0, 1),
            Load | Reserve | Pick => (0, n),
            Store(_) | Pop | InitField | Return => (n, 0),
            Assert | Branch(_) => (1, 0),
            Dup => (1, 2),
            WideDup => (2, 4),
            WideUnary(_) => (2, 2),
            WideBinary(op) => (4, if op >= OP_EQ { 1 } else { 2 }),
            WideCast(from) => (1 + ty_is_128(from) as usize, n),
            WidePrimitive(_) => (2 + self.arg as usize, 2),
            NarrowShift => (2, 1),
            Binary(_) | IndexAddress => (2, 1),
            Unary(_) | Cast(_) | Offset | BinaryImmediate(_) => (1, 1),
            Primitive(_) => (1 + self.arg as usize, 1),
            Jump | Unreachable | Slot => (0, 0),
            Call(argc) | Host(argc) => (argc as usize, n),
            Read | Str(_) => (1, n),
            SliceIndex => (3, 1),
            Subslice(end) => (3 + end as usize, 2),
            Write(_) => (n + 1, 0),
            Project(base) | Resize(base) => (base as usize, n),
            Index => (self.arg as usize * n + 1, n),
            Repeat => (self.arg as usize, n),
        }
    }

    fn descriptors(self) -> usize {
        if matches!(self.op, Op::Host(_)) && (aggregate(self.ty) || ty_is_128(self.ty)) {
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

impl CompileError {
    pub fn out_of_space(&self) -> bool {
        self.reason == CAPACITY
    }
}
const CAPACITY: &str = "bytecode instruction capacity exceeded";

/// Cheap first reservation for growable host buffers. Retry with
/// code_capacity on out_of_space. No instruction is run during compilation.
#[inline]
pub fn initial_capacity(mem: &Mem, chk: &Chk) -> usize {
    mem.node_n + 2 * chk.fn_n
}

/// Space for one header per function and one record per ordinary node.
/// Control flow, flattened ABI layouts and constants can emit extra records.
/// Embedders may supply any buffer length and handle a capacity diagnostic.
pub fn code_capacity(mem: &Mem, chk: &Chk) -> usize {
    let mut count = initial_capacity(mem, chk);
    let mut bytes = false;
    for (i, n) in mem.nodes[..mem.node_n].iter().enumerate() {
        count = count.saturating_add(match n.kind {
            N_FOR => 14,
            N_LIT_INT | N_PATHCONST if ty_is_128(chk.ty[i]) => 1,
            N_BINARY | N_ASSIGN if matches!(n.x, OP_SHL | OP_SHR) => 1,
            N_LIT_BSTR => {
                bytes = true;
                1
            }
            N_METHOD if matches!(chk.res[i], RES_STR_LEN | RES_STR_BYTES) => {
                bytes = true;
                0
            }
            N_SLICE | N_REFOF => 1,
            N_INDEX => 2,
            // Shorthand has no expression node to account for the field load.
            N_FIELD_INIT if n.e == NODE_NIL => 1,
            N_IF | N_WHILE | N_DOT | N_METHOD => 1,
            N_BINARY if matches!(n.x, OP_AND | OP_OR) => 2,
            N_ARM => 2,
            N_CTOR => 1,
            N_TRY => 5,
            N_PAT_BIND => 1,
            N_PAT_ENUM if chk.einfo(chk.ty[i]).payload => 3,
            N_PAT_INT if ty_is_128(chk.ty[i]) => 4,
            N_PAT_INT | N_PAT_BYTE | N_PAT_ENUM | N_PAT_CONST | N_PAT_BOOL | N_PAT_STR => 2,
            N_PARAM => layout_capacity(mem, chk, chk.ty[i]).saturating_sub(1),
            N_CALL
                if chk.res[i] & RES_HOST != 0 && (aggregate(chk.ty[i]) || ty_is_128(chk.ty[i])) =>
            {
                chk.size_of(chk.ty[i]) as usize
            }
            N_NAME
                if chk.res[i] & RES_CONST != 0
                    && (aggregate(chk.ty[i]) || ty_is_128(chk.ty[i])) =>
            {
                chk.size_of(chk.ty[i]).saturating_sub(1) as usize
            }
            _ => 0,
        });
    }
    if bytes {
        count = count.saturating_add(chk.str_n + chk.pool_n.div_ceil(8));
    }
    count.min(4 * crate::CAP_NODES + CAP_FNS)
}

// A sum descriptor includes a header and all alternatives, not only
// the widest payload. Limit traversal even for exponentially shared types.
fn layout_capacity(mem: &Mem, chk: &Chk, t: u16) -> usize {
    if !chk.enums[..chk.enum_n].iter().any(|e| e.payload) {
        return chk.size_of(t) as usize;
    }
    const LIMIT: usize = 4 * crate::CAP_NODES + CAP_FNS;
    fn visit(mem: &Mem, chk: &Chk, t: u16, depth: u16, left: &mut usize) -> Option<usize> {
        *left = left.checked_sub(1)?;
        if depth > crate::parse::PARSE_DEPTH_CAP {
            return None;
        }
        let mut size = 0usize;
        if ty_is_enum(t) && chk.einfo(t).size > 1 {
            let count = chk.einfo(t).variant_n;
            size = 1 + count as usize;
            for tag in 0..count {
                let mut fields = variants::fields(mem, chk, t, tag);
                while let Some(field) = fields.next(mem, chk) {
                    size = size.checked_add(visit(mem, chk, field, depth + 1, left)?)?;
                }
            }
        } else if ty_is_arr(t) {
            let a = chk.ainfo(t);
            size = visit(mem, chk, a.elem, depth + 1, left)?.checked_mul(a.len as usize)?;
        } else if ty_is_tuple(t) {
            let info = chk.tinfo(t);
            for &elem in &info.elems[..info.count as usize] {
                size = size.checked_add(visit(mem, chk, elem, depth + 1, left)?)?;
            }
        } else if ty_is_struct(t) && chk.sinfo(t).host == 0 {
            let mut field = chk.sinfo(t).first_field;
            while field != NODE_NIL {
                size =
                    size.checked_add(visit(mem, chk, chk.ty[field as usize], depth + 1, left)?)?;
                field = mem.node(field).link;
            }
        } else {
            size = chk.size_of(t) as usize;
        }
        Some(size)
    }
    let mut budget = LIMIT;
    visit(mem, chk, t, 0, &mut budget).unwrap_or(LIMIT)
}

/// An immutable program. Only the instruction buffer must outlive this value.
/// Resolve public entry indices with fn_find_name before recycling the checker.
pub struct Program<'a> {
    code: &'a [Instruction],
    // Non-executable prefix, kept separate from all jump destinations.
    entries: &'a [Instruction],
    // Optional read-only string offsets and packed bytes, never executable.
    data: &'a [Instruction],
    strings: usize,
    descriptors: usize,
}

/// Disjoint record classes. Immediate operands and spans are subfields,
/// already included in the record sizes, not separate allocations.
#[derive(Debug, Clone, Copy)]
pub struct Storage {
    pub entry_bytes: usize,
    pub descriptor_bytes: usize,
    pub data_bytes: usize,
    pub immediate_bytes: usize,
    pub span_bytes: usize,
}

impl Program<'_> {
    /// Number of executable instructions, excluding ABI descriptors.
    pub fn len(&self) -> usize {
        self.code.len() - self.descriptors
    }
    pub fn is_empty(&self) -> bool {
        self.code.is_empty()
    }
    pub fn storage(&self) -> Storage {
        let literals = self
            .code
            .iter()
            .filter(|i| matches!(i.op, Op::Small | Op::BinaryImmediate(_)))
            .count();
        Storage {
            entry_bytes: core::mem::size_of_val(self.entries),
            descriptor_bytes: self.descriptors * core::mem::size_of::<Instruction>(),
            data_bytes: core::mem::size_of_val(self.data),
            immediate_bytes: literals * core::mem::size_of::<u64>(),
            span_bytes: self.code.len() * core::mem::size_of::<Span>(),
        }
    }

    /// Total bytes used in the code buffer, including ABI descriptors.
    pub fn code_bytes(&self) -> usize {
        core::mem::size_of_val(self.code)
            + core::mem::size_of_val(self.entries)
            + core::mem::size_of_val(self.data)
    }
}

/// Optional copy of the active string table for hosts that resolve string IDs
/// after releasing the compiler. A script that reads string bytes also
/// has its own read-only data in Program, independent of this host copy.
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
