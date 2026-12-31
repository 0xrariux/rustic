use super::*;
use crate::parse::PARSE_DEPTH_CAP;
use crate::platform::{HostTy, HT_ARR, HT_STRUCT};
use crate::HOST_RET_MAX;

type Result<T> = core::result::Result<T, CompileError>;
const INVALID: &str = "inconsistent types or layout in checked program";
const UNSUPPORTED: &str = "unsupported construct in bytecode engine";
const BAD_STACK: &str = "invalid bytecode stack effect or jump target";

// Pending jumps form lists in the instruction buffer, one pair of heads per
// enclosing loop. Patching never consumes another instruction or a heap slot.
#[derive(Clone, Copy)]
struct Loop {
    breaks: u32,
    continues: u32,
}
const NO_LOOP: Loop = Loop {
    breaks: NODE_NIL,
    continues: NODE_NIL,
};

struct Compiler<'a, 'b> {
    mem: &'a Mem,
    chk: &'a Chk,
    api: &'a HostDef,
    code: &'b mut [Instruction],
    pc: usize,
    descriptors: usize,
    height: usize,
    depth: u16,
    vars: [u16; FRAME_MAX as usize],
    frame: usize,
    ret: u16,
    jumps: Loop,
    pool_use: u32,
}

/// Lower every function before starting any execution. The caller must pass
/// the immutable Mem and Chk from a successful check_source with this API.
pub fn compile<'a>(
    mem: &Mem,
    chk: &Chk,
    api: &HostDef,
    code: &'a mut [Instruction],
) -> Result<Program<'a>> {
    // The immutable entry table lives in the caller's buffer. Only active
    // entries are written, and returning Program never copies a capacity.
    let first = mem.node(mem.root_first);
    if mem.diag_n != 0 || mem.overflow || chk.fn_n > CAP_FNS || chk.fn_n > code.len() {
        return Err(CompileError {
            lo: first.lo,
            hi: first.hi,
            reason: if chk.fn_n > code.len() {
                CAPACITY
            } else {
                INVALID
            },
        });
    }
    let (entries, code) = code.split_at_mut(chk.fn_n);
    let mut c = Compiler {
        mem,
        chk,
        api,
        code,
        pc: 0,
        descriptors: 0,
        height: 0,
        depth: 0,
        vars: [TY_ERR; FRAME_MAX as usize],
        frame: 0,
        ret: TY_UNIT,
        jumps: NO_LOOP,
        pool_use: NODE_NIL,
    };
    let mut item = mem.root_first;
    while item != NODE_NIL {
        let n = mem.node(item);
        if !matches!(n.kind, N_FN | N_STRUCT | N_ENUM | N_IMPL)
            && !(n.kind == N_CONST && supported(c.ty(n.e)))
        {
            return Err(c.error(item, UNSUPPORTED));
        }
        item = n.link;
    }
    for (fi, f) in chk.fns[..chk.fn_n].iter().enumerate() {
        c.frame = f.frame as usize;
        if c.frame > c.vars.len() || !supported(f.ret) {
            return Err(c.error(f.node, UNSUPPORTED));
        }
        c.ret = f.ret;
        c.vars[..c.frame].fill(TY_ERR);
        c.height = 0;
        let mut p = f.first_param;
        let mut argc = 0;
        let params = c.pc;
        let mut slots = 0;
        while p != NODE_NIL {
            let t = c.ty(p);
            if !supported(t) {
                return Err(c.error(p, UNSUPPORTED));
            }
            if c.res(p) as usize != slots {
                return Err(c.error(p, INVALID));
            }
            c.declare(p, t)?;
            slots += c.layout(p, t, 0)?;
            argc += 1;
            p = mem.node(p).link;
        }
        if argc != f.param_n || slots > c.frame {
            return Err(c.error(f.node, INVALID));
        }
        let start = c.pc;
        entries[fi] = Instruction {
            op: Op::Slot,
            arg: start as u32,
            extra: f.frame,
            height: slots as u16,
            // Entry records are never executed. Their span delimits the ABI.
            span: Span {
                lo: params as u32,
                hi: start as u32,
            },
            ..EMPTY
        };
        let body = mem.node(f.node).e;
        c.value(body, f.ret)?;
        c.emit(body, Op::Return, f.ret, 0)?;
        c.verify(start)?;
    }
    // Only programs which inspect string bytes need an owned pool.
    // Keep this suffix outside the range verified as executable.
    let used = c.pc;
    if c.pool_use != NODE_NIL {
        let id = c.pool_use;
        for entry in &chk.strs[..chk.str_n] {
            c.immediate(
                id,
                Op::Slot,
                TY_STR,
                entry.off as u64 | (entry.len as u64) << 32,
            )?;
        }
        for chunk in chk.str_pool[..chk.pool_n].chunks(8) {
            let mut word = [0; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            c.immediate(id, Op::Slot, TY_U64, u64::from_le_bytes(word))?;
        }
    }
    Ok(Program {
        code: &c.code[..used],
        data: &c.code[used..c.pc],
        entries,
        strings: chk.str_n,
        descriptors: c.descriptors - (c.pc - used),
    })
}

// Concrete primitives are contiguous through TY_STR. TY_INTLIT and
// TY_FLOATLIT are checker placeholders and must never reach lowering.
fn supported(t: u16) -> bool {
    matches!(t, TY_UNIT..=TY_STR | TY_NEVER | TY_F32)
        || aggregate(t)
        || ty_is_ref(t)
        || ty_is_slice(t)
        || ty_is_enum(t)
}

impl Compiler<'_, '_> {
    #[cold]
    #[inline(never)]
    fn error(&self, id: u32, reason: &'static str) -> CompileError {
        let n = self.mem.node(id);
        CompileError {
            lo: n.lo,
            hi: n.hi,
            reason,
        }
    }
    fn ty(&self, id: u32) -> u16 {
        self.chk.ty.get(id as usize).copied().unwrap_or(TY_ERR)
    }
    fn res(&self, id: u32) -> u32 {
        self.chk.res[id as usize]
    }

    // Keep repeated helpers out of recursive lowering. Expanding them
    // increased first-load cost on the short programs (docs/benchmarks.md).
    #[inline(never)]
    fn width(&self, t: u16) -> usize {
        match t {
            TY_UNIT | TY_NEVER | TY_ERR => 0,
            TY_I128 | TY_U128 => 2,
            _ if t < TY_STRUCT0 => 1,
            _ => self.chk.size_of(t) as usize,
        }
    }

    fn declare(&mut self, id: u32, ty: u16) -> Result<()> {
        self.declare_at(id, ty, self.res(id) as usize)
    }

    #[inline(never)]
    fn declare_at(&mut self, id: u32, ty: u16, slot: usize) -> Result<()> {
        let end = slot + self.width(ty);
        if end > self.frame || self.vars[slot..end].iter().any(|&v| v != TY_ERR) {
            return Err(self.error(id, INVALID));
        }
        // Mark interior slots so an offset cannot masquerade as another local.
        self.vars[slot..end].fill(TY_ANY);
        if end > slot {
            self.vars[slot] = ty;
        }
        Ok(())
    }

    #[inline(never)]
    fn emit(&mut self, node: u32, op: Op, ty: u16, arg: u32) -> Result<u32> {
        if self.pc >= self.code.len() {
            return Err(self.error(node, CAPACITY));
        }
        let n = self.mem.node(node);
        let ins = Instruction {
            op,
            ty,
            height: self.height as u16,
            arg,
            extra: if matches!(op, Op::Small) {
                0
            } else {
                self.width(ty) as u32
            },
            span: Span { lo: n.lo, hi: n.hi },
        };
        let (pop, push) = ins.effect();
        if self.height < pop || self.height - pop + push > CAP_VSTACK {
            return Err(self.error(node, BAD_STACK));
        }
        self.height = self.height - pop + push;
        let i = self.pc;
        self.code[i] = ins;
        self.pc += 1;
        if matches!(op, Op::Slot) {
            self.descriptors += 1;
        }
        Ok(i as u32)
    }

    fn literal(&mut self, id: u32, ty: u16, bits: u64) -> Result<()> {
        self.immediate(id, Op::Small, ty, bits)
    }

    fn immediate(&mut self, id: u32, op: Op, ty: u16, bits: u64) -> Result<()> {
        let i = self.emit(id, op, ty, bits as u32)?;
        self.code[i as usize].extra = (bits >> 32) as u32;
        Ok(())
    }

    // One descriptor per ordinary flattened slot. Sum types additionally
    // describe the active slots and sub-layout for every discriminant.
    #[inline(never)]
    fn layout(&mut self, id: u32, t: u16, depth: u16) -> Result<usize> {
        if depth > PARSE_DEPTH_CAP || self.width(t) > CAP_VSTACK {
            return Err(self.error(id, UNSUPPORTED));
        }
        let mut slots = 0;
        if ty_is_struct(t) {
            let info = self.chk.sinfo(t);
            if info.host == 0 {
                let mut field = info.first_field;
                while field != NODE_NIL {
                    slots += self.layout(id, self.ty(field), depth + 1)?;
                    field = self.mem.node(field).link;
                }
            } else {
                let fields = self
                    .api
                    .structs
                    .get((info.host - 1) as usize)
                    .ok_or_else(|| self.error(id, INVALID))?
                    .fields;
                for field in fields {
                    let h = field.ty;
                    if h.kind == HT_ARR && (scalar(h.elem) || ty_is_128(h.elem)) {
                        for _ in 0..h.len {
                            slots += self.layout(id, h.elem, depth + 1)?;
                        }
                    } else if scalar(h.kind) || ty_is_128(h.kind) {
                        slots += self.layout(id, h.kind, depth + 1)?;
                    } else {
                        return Err(self.error(id, UNSUPPORTED));
                    }
                }
            }
        } else if ty_is_tuple(t) {
            let info = self.chk.tinfo(t);
            for &elem in &info.elems[..info.count as usize] {
                slots += self.layout(id, elem, depth + 1)?;
            }
        } else if ty_is_arr(t) {
            let a = self.chk.ainfo(t);
            if a.size != 0 {
                for _ in 0..a.len {
                    slots += self.layout(id, a.elem, depth + 1)?;
                }
            }
        } else if ty_is_128(t) {
            slots = 2;
            self.emit(id, Op::Slot, TY_U64, 0)?;
            self.emit(id, Op::Slot, TY_U64, 0)?;
        } else if ty_is_slice(t) {
            slots = 2;
            // Neither half is an external argument. Only the script can
            // produce an address/length pair.
            self.emit(id, Op::Slot, t, 0)?;
            self.emit(id, Op::Slot, t, 0)?;
        } else if ty_is_enum(t) && self.width(t) > 1 {
            let count = self.chk.einfo(t).variant_n;
            self.emit(id, Op::Slot, t, count)?;
            slots = 1;
            for tag in 0..count {
                let header = self.emit(id, Op::Slot, TY_UNIT, 0)? as usize;
                let mut fields = variants::fields(self.mem, self.chk, t, tag);
                let mut active = 0;
                while let Some(field) = fields.next(self.mem, self.chk) {
                    active += self.layout(id, field, depth + 1)?;
                }
                if active >= self.width(t) {
                    return Err(self.error(id, INVALID));
                }
                slots = slots.max(1 + active);
                self.code[header].arg = active as u32;
                self.code[header].extra = (self.pc - header - 1) as u32;
            }
        } else if scalar(t) || ty_is_ref(t) {
            let limit = if ty_is_enum(t) {
                self.chk.einfo(t).variant_n
            } else {
                0
            };
            slots = 1;
            self.emit(id, Op::Slot, t, limit)?;
        } else if t != TY_UNIT {
            return Err(self.error(id, UNSUPPORTED));
        }
        if slots != self.width(t) {
            return Err(self.error(id, INVALID));
        }
        Ok(slots)
    }

    fn patch(&mut self, mut head: u32) {
        while head != NODE_NIL {
            let ins = &mut self.code[head as usize];
            head = ins.arg;
            ins.arg = self.pc as u32;
        }
    }

    // Verify both successors of every conditional after patching. The
    // structured lowering checks operand types at each expression boundary.
    #[inline(never)]
    fn verify(&self, start: usize) -> Result<()> {
        let mut pc = start;
        while pc < self.pc {
            let ins = self.code[pc];
            let fault = |reason| CompileError {
                lo: ins.span.lo,
                hi: ins.span.hi,
                reason,
            };
            if !valid_edges(&self.code[..self.pc], start, pc) {
                return Err(fault(BAD_STACK));
            }
            if matches!(ins.op, Op::Load | Op::Store(_) | Op::Address) {
                let slot = ins.arg as usize;
                if slot + ins.extra as usize > self.frame {
                    return Err(fault(INVALID));
                }
                if ins.extra != 0 && self.vars[slot] != ins.ty {
                    // A checked shared reborrow reads the original mutable
                    // reference slot without changing its representation.
                    let local = self.vars[slot];
                    let (from, to) = if ty_is_slice(local) && ty_is_slice(ins.ty) {
                        (self.chk.slinfo(local), self.chk.slinfo(ins.ty))
                    } else if ty_is_ref(local) && ty_is_ref(ins.ty) {
                        (self.chk.rinfo(local), self.chk.rinfo(ins.ty))
                    } else {
                        return Err(fault(INVALID));
                    };
                    if !matches!(ins.op, Op::Load) || to.mutable != 0 || to.pointee != from.pointee
                    {
                        return Err(fault(INVALID));
                    }
                }
            }
            pc += 1 + ins.descriptors();
        }
        Ok(())
    }

    fn value(&mut self, id: u32, want: u16) -> Result<()> {
        if id == NODE_NIL && want == TY_UNIT {
            return Ok(());
        }
        let t = self.ty(id);
        if !supported(t) {
            return Err(self.error(id, UNSUPPORTED));
        }
        if t != want && t != TY_NEVER {
            return Err(self.error(id, INVALID));
        }
        if self.depth >= 2 * PARSE_DEPTH_CAP {
            return Err(self.error(id, "bytecode expression depth exceeded"));
        }
        let base = self.height;
        self.depth += 1;
        self.expr(id, self.mem.node(id), t)?;
        self.depth -= 1;
        if t == TY_NEVER {
            // No edge reaches this continuation. Give dead code its expected
            // shape so it is still checked for unsupported constructs.
            self.height = base + self.width(want);
        } else if self.height != base + self.width(t) {
            return Err(self.error(id, BAD_STACK));
        }
        Ok(())
    }

    fn expr(&mut self, id: u32, n: Node, t: u16) -> Result<()> {
        use Op::*;
        let r = self.res(id);
        match n.kind {
            N_CTOR => self.constructor(id, n, t, r)?,
            N_TRY => self.propagate(id, n, t)?,
            N_LIT_UNIT => {}
            N_LIT_BOOL => {
                self.emit(id, Small, t, n.x as u32)?;
            }
            N_LIT_BSTR => {
                self.pool_use = id;
                let k = r as usize;
                if k + 1 >= self.chk.val_n {
                    return Err(self.error(id, INVALID));
                }
                self.literal(id, TY_U64, self.chk.vals[k])?;
                self.literal(id, TY_USIZE, self.chk.vals[k + 1])?;
            }
            N_LIT_STR => {
                self.emit(id, Small, t, r)?;
            }
            N_LIT_INT | N_LIT_FLOAT | N_LIT_BYTE | N_PATHCONST => {
                if r as usize >= self.chk.val_n {
                    return Err(self.error(id, INVALID));
                }
                if ty_is_128(t) {
                    let k = r as usize;
                    if k + 1 >= self.chk.val_n {
                        return Err(self.error(id, INVALID));
                    }
                    self.literal(id, TY_U64, self.chk.vals[k])?;
                    self.literal(id, TY_U64, self.chk.vals[k + 1])?;
                } else {
                    self.literal(id, t, self.chk.vals[r as usize])?;
                }
            }
            N_NAME if r & RES_CONST != 0 => {
                let k = (r & RES_MASK) as usize;
                if k >= self.chk.const_n || self.chk.consts[k].ty != t {
                    return Err(self.error(id, INVALID));
                }
                let bits = self.chk.consts[k].bits;
                if aggregate(t) {
                    let base = bits as usize;
                    let count = self.width(t);
                    if base > self.chk.val_n || count > self.chk.val_n - base {
                        return Err(self.error(id, INVALID));
                    }
                    for pos in base..base + count {
                        self.literal(id, TY_U64, self.chk.vals[pos])?;
                    }
                } else {
                    self.literal(id, t, bits)?;
                }
            }
            N_NAME => {
                self.emit(id, Load, t, r)?;
            }
            N_BLOCK => {
                let mut s = n.b;
                while s != NODE_NIL {
                    let stmt = self.mem.node(s);
                    self.statement(s, stmt)?;
                    s = stmt.link;
                }
                if n.e != NODE_NIL {
                    self.value(n.e, t)?;
                }
            }
            N_UNARY => {
                self.value(n.e, t)?;
                if r != 1 {
                    self.emit(
                        id,
                        if ty_is_128(t) {
                            WideUnary(n.x)
                        } else {
                            Unary(n.x)
                        },
                        t,
                        0,
                    )?;
                }
            }
            N_BINARY if n.x == OP_AND || n.x == OP_OR => {
                self.value(n.d, TY_BOOL)?;
                self.emit(id, Dup, TY_BOOL, 0)?;
                let end = self.emit(id, Branch(n.x == OP_OR), TY_BOOL, NODE_NIL)?;
                self.emit(id, Pop, TY_BOOL, 0)?;
                self.value(n.e, TY_BOOL)?;
                self.patch(end);
            }
            N_BINARY => {
                let lhs = self.ty(n.d);
                let rhs = self.ty(n.e);
                let shift = n.x == OP_SHL || n.x == OP_SHR;
                if (if n.x >= OP_EQ { TY_BOOL } else { lhs }) != t
                    || (!shift && lhs != rhs)
                    || (shift && !ty_is_int(rhs))
                {
                    return Err(self.error(id, INVALID));
                }
                self.value(n.d, lhs)?;
                // A checked scalar literal has no effects. Carry its exact
                // bits in the operation and keep the binary expression span.
                if !ty_is_128(lhs)
                    && scalar(rhs)
                    && matches!(
                        self.mem.node(n.e).kind,
                        N_LIT_INT | N_LIT_FLOAT | N_LIT_BYTE | N_PATHCONST
                    )
                {
                    let k = self.res(n.e) as usize;
                    if k >= self.chk.val_n {
                        return Err(self.error(n.e, INVALID));
                    }
                    self.immediate(id, BinaryImmediate(n.x), lhs, self.chk.vals[k])?;
                } else {
                    self.value(n.e, rhs)?;
                    if shift {
                        self.shift_count(id, lhs, rhs)?;
                    }
                    self.emit(
                        id,
                        if ty_is_128(lhs) {
                            WideBinary(n.x)
                        } else {
                            Binary(n.x)
                        },
                        lhs,
                        0,
                    )?;
                }
            }
            N_CAST => {
                let from = self.ty(n.d);
                self.value(n.d, from)?;
                self.emit(
                    id,
                    if ty_is_128(from) || ty_is_128(t) {
                        WideCast(from)
                    } else {
                        Cast(from)
                    },
                    t,
                    0,
                )?;
            }
            N_ASSIGN => {
                let target = self.ty(n.d);
                let rhs = if matches!(n.x, OP_SHL | OP_SHR) {
                    self.ty(n.e)
                } else {
                    target
                };
                self.value(n.e, rhs)?;
                if matches!(n.x, OP_SHL | OP_SHR) {
                    self.shift_count(id, target, rhs)?;
                }
                if self.mem.node(n.d).kind == N_NAME {
                    self.emit(id, Store(n.x), target, self.res(n.d))?;
                } else {
                    self.place(n.d)?;
                    self.emit(id, Write(n.x), target, 0)?;
                }
            }
            N_IF => {
                self.value(n.d, TY_BOOL)?;
                let other = self.emit(id, Branch(false), TY_BOOL, NODE_NIL)?;
                let base = self.height;
                self.value(n.e, t)?;
                let end = self.emit(id, Jump, TY_UNIT, NODE_NIL)?;
                self.patch(other);
                self.height = base;
                self.value(n.b, t)?;
                self.patch(end);
            }
            N_RETURN => {
                self.value(n.e, self.ret)?;
                self.emit(id, Return, self.ret, 0)?;
            }
            N_ASSERT => {
                self.value(n.c, TY_BOOL)?;
                self.emit(id, Assert, TY_BOOL, r)?;
            }
            N_CALL => self.call(id, n, t, r)?,
            N_ASSOC_CALL if r == RES_PRIM => {
                self.value(n.b, if t == TY_F32 { TY_U32 } else { TY_U64 })?;
            }
            N_ASSOC_CALL => self.call(id, n, t, r)?,
            _ => self.composite(id, n, t, r)?,
        }
        Ok(())
    }

    // Keep extended expressions out of the scalar path.
    #[inline(never)]
    fn composite(&mut self, id: u32, n: Node, t: u16, r: u32) -> Result<()> {
        use Op::*;
        match n.kind {
            N_METHOD if r == RES_SLICE_LEN => {
                let recv = self.ty(n.d);
                if !ty_is_slice(recv) || t != TY_USIZE {
                    return Err(self.error(id, INVALID));
                }
                self.value(n.d, recv)?;
                self.emit(id, Project(2), t, 1)?;
            }
            N_METHOD if matches!(r, RES_STR_LEN | RES_STR_BYTES) => {
                self.pool_use = id;
                self.value(n.d, TY_STR)?;
                self.emit(id, Str(r == RES_STR_BYTES), t, 0)?;
            }
            N_METHOD if r & RES_ARRAY_LEN != 0 => {
                let recv = self.ty(n.d);
                self.value(n.d, recv)?;
                self.emit(id, Pop, recv, 0)?;
                let k = (r & RES_ALEN_MASK) as usize;
                if k >= self.chk.val_n {
                    return Err(self.error(id, INVALID));
                }
                self.literal(id, t, self.chk.vals[k])?;
            }
            N_METHOD if r & RES_PRIM != 0 => {
                let recv = self.ty(n.d);
                self.value(n.d, recv)?;
                if n.c == 1 {
                    self.value(n.b, self.ty(n.b))?;
                }
                let op = (r & RES_PRIM_MASK) as u16;
                if ty_is_128(recv) {
                    let count = if n.c == 0 {
                        0
                    } else {
                        self.chk.size_of(self.ty(n.b))
                    };
                    self.emit(id, WidePrimitive(op), recv, count)?;
                } else {
                    self.emit(id, Primitive(op), recv, n.c)?;
                }
            }
            N_METHOD if r & !(RES_MPLACE | 0xffff) == 0 => self.call(id, n, t, r)?,
            N_STRUCT_LIT => self.structure(id, n, t)?,
            N_TUPLE if ty_is_tuple(t) => {
                let info = self.chk.tinfo(t);
                if info.count as u32 != n.c {
                    return Err(self.error(id, INVALID));
                }
                let mut elem = n.b;
                for &ty in &info.elems[..info.count as usize] {
                    self.value(elem, ty)?;
                    elem = self.mem.node(elem).link;
                }
                if elem != NODE_NIL {
                    return Err(self.error(id, INVALID));
                }
            }
            N_ARRAY_LIT => {
                let a = self.chk.ainfo(t);
                if n.c != a.len {
                    return Err(self.error(id, INVALID));
                }
                let mut elem = n.b;
                while elem != NODE_NIL {
                    self.value(elem, a.elem)?;
                    elem = self.mem.node(elem).link;
                }
            }
            N_ARRAY_REPEAT => {
                let a = self.chk.ainfo(t);
                self.value(n.d, a.elem)?;
                self.emit(id, Repeat, t, self.chk.size_of(a.elem))?;
            }
            N_REFOF if ty_is_ref(t) => self.place(n.e)?,
            N_REFOF if ty_is_slice(t) => {
                let inner = self.mem.node(n.e);
                let elem = self.chk.slinfo(t).pointee;
                if inner.kind == N_ARRAY_LIT && inner.c == 0 {
                    self.literal(id, TY_U64, 0)?;
                    self.literal(id, TY_USIZE, 0)?;
                } else if inner.kind == N_SLICE {
                    self.slice_base(inner.d, elem)?;
                    self.value(inner.b, TY_USIZE)?;
                    if inner.c != NODE_NIL {
                        self.value(inner.c, TY_USIZE)?;
                    }
                    self.emit(
                        n.e,
                        Subslice(inner.c != NODE_NIL),
                        t,
                        self.chk.size_of(elem),
                    )?;
                } else {
                    self.slice_base(n.e, elem)?;
                }
            }
            N_DEREF => {
                self.value(n.e, self.ty(n.e))?;
                self.emit(id, Read, t, 0)?;
            }
            N_DOT | N_INDEX => self.project(id, n, false)?,
            N_MATCH => self.match_expr(id, n, t)?,
            _ => return Err(self.error(id, UNSUPPORTED)),
        }
        Ok(())
    }

    // A wide RHS must not silently lose its high half on smaller shifts.
    // Normalize to the target width so compound stores use the same path.
    fn shift_count(&mut self, id: u32, lhs: u16, rhs: u16) -> Result<()> {
        match (ty_is_128(lhs), ty_is_128(rhs)) {
            (true, false) => self.literal(id, TY_U64, 0)?,
            (false, true) => {
                self.emit(id, Op::NarrowShift, TY_U64, 0)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn structure(&mut self, id: u32, n: Node, t: u16) -> Result<()> {
        // Evaluate fields in source order but copy into declaration order.
        let total = self.chk.size_of(t);
        self.emit(id, Op::Reserve, t, 0)?;
        let mut f = n.b;
        while f != NODE_NIL {
            let init = self.mem.node(f);
            let ft = self.ty(f);
            let offset = self.res(f) & 0xffff;
            if !supported(ft) {
                return Err(self.error(f, UNSUPPORTED));
            }
            if offset + self.chk.size_of(ft) > total {
                return Err(self.error(f, INVALID));
            }
            if init.e == NODE_NIL {
                self.emit(f, Op::Load, ft, self.res(f) >> 16)?;
            } else {
                self.value(init.e, ft)?;
            }
            self.emit(f, Op::InitField, ft, total - offset)?;
            f = init.link;
        }
        Ok(())
    }

    fn place(&mut self, id: u32) -> Result<()> {
        let n = self.mem.node(id);
        if self.depth >= 2 * PARSE_DEPTH_CAP || !supported(self.ty(id)) {
            return Err(self.error(id, UNSUPPORTED));
        }
        self.depth += 1;
        match n.kind {
            N_NAME => {
                self.emit(id, Op::Address, self.ty(id), self.res(id))?;
            }
            N_DOT | N_INDEX => self.project(id, n, true)?,
            N_DEREF if ty_is_ref(self.ty(n.e)) => self.value(n.e, self.ty(n.e))?,
            _ => return Err(self.error(id, UNSUPPORTED)),
        }
        self.depth -= 1;
        Ok(())
    }

    fn slice_base(&mut self, id: u32, elem: u16) -> Result<()> {
        let t = self.ty(id);
        if ty_is_arr(t) && self.chk.ainfo(t).elem == elem {
            self.place(id)?;
            self.literal(id, TY_USIZE, self.chk.ainfo(t).len as u64)
        } else if ty_is_slice(t) && self.chk.slinfo(t).pointee == elem {
            self.value(id, t)
        } else {
            Err(self.error(id, INVALID))
        }
    }

    fn project(&mut self, id: u32, n: Node, place: bool) -> Result<()> {
        let base = self.ty(n.d);
        let t = self.ty(id);
        if n.kind == N_INDEX && ty_is_slice(base) {
            if self.chk.slinfo(base).pointee != t {
                return Err(self.error(id, INVALID));
            }
            self.value(n.d, base)?;
            self.value(n.e, TY_USIZE)?;
            self.emit(id, Op::SliceIndex, t, 0)?;
            if !place {
                self.emit(id, Op::Read, t, 0)?;
            }
            return Ok(());
        }
        let deref = self.res(id) & RES_DEREF != 0;
        if deref && !ty_is_ref(base) {
            return Err(self.error(id, INVALID));
        }
        let container = if deref {
            self.chk.rinfo(base).pointee
        } else {
            base
        };
        let address = place || deref;
        if place && !deref {
            self.place(n.d)?;
        } else {
            self.value(n.d, base)?;
        }
        if n.kind == N_DOT {
            let off = self.res(id) & RES_OFF_MASK;
            let size = self.width(container);
            if !ty_is_struct(container) && !ty_is_tuple(container) {
                return Err(self.error(id, UNSUPPORTED));
            }
            if off as usize + self.width(t) > size || size > CAP_VSTACK {
                return Err(self.error(id, INVALID));
            }
            let op = if address {
                Op::Offset
            } else {
                Op::Project(size as u16)
            };
            self.emit(id, op, t, off)?;
        } else {
            if !ty_is_arr(container) {
                return Err(self.error(id, UNSUPPORTED));
            }
            let a = self.chk.ainfo(container);
            if a.elem != t || self.width(t) * a.len as usize != self.width(container) {
                return Err(self.error(id, INVALID));
            }
            self.value(n.e, TY_USIZE)?;
            self.emit(
                id,
                if address { Op::IndexAddress } else { Op::Index },
                t,
                a.len,
            )?;
        }
        if deref && !place {
            self.emit(id, Op::Read, t, 0)?;
        }
        Ok(())
    }

    fn constructor(&mut self, id: u32, n: Node, t: u16, tag: u32) -> Result<()> {
        if !ty_is_enum(t) || tag >= self.chk.einfo(t).variant_n {
            return Err(self.error(id, INVALID));
        }
        let base = self.height;
        self.literal(id, TY_U64, tag as u64)?;
        let mut fields = variants::fields(self.mem, self.chk, t, tag);
        let mut arg = n.b;
        while let Some(field) = fields.next(self.mem, self.chk) {
            self.value(arg, field)?;
            arg = self.mem.node(arg).link;
        }
        let used = self.height - base;
        if arg != NODE_NIL || used > self.width(t) {
            return Err(self.error(id, INVALID));
        }
        if used < self.width(t) {
            self.emit(id, Op::Resize(used as u16), t, used as u32)?;
        }
        Ok(())
    }

    fn propagate(&mut self, id: u32, n: Node, t: u16) -> Result<()> {
        use Op::*;
        let input = self.ty(n.e);
        let info = self.chk.einfo(input);
        let dest = self.chk.einfo(self.ret);
        if info.family == 0
            || info.family != dest.family
            || info.error != dest.error
            || t != info.success
        {
            return Err(self.error(id, INVALID));
        }
        self.value(n.e, input)?;
        self.emit(id, Pick, TY_U64, info.size)?;
        let success = self.emit(
            id,
            Branch(info.family == variants::OPTION),
            TY_BOOL,
            NODE_NIL,
        )?;
        let saved = self.height;
        let live = 1 + self.chk.size_of(info.error);
        self.emit(id, Resize(info.size as u16), self.ret, live)?;
        self.emit(id, Return, self.ret, 0)?;
        self.patch(success);
        self.height = saved;
        self.emit(id, Project(info.size as u16), t, 1)?;
        Ok(())
    }

    // Every failure leaves the scrutinee intact for the next alternative.
    // Test the tag before touching any of its active fields.
    fn pattern(&mut self, id: u32, width: u32, misses: &mut u32) -> Result<()> {
        use Op::*;
        let p = self.mem.node(id);
        if p.kind == N_PAT_WILD {
            return Ok(());
        }
        let t = self.ty(id);
        let distance = width
            .checked_sub(p.e)
            .ok_or_else(|| self.error(id, INVALID))?;
        let k = self.res(id) as usize;
        if p.kind == N_PAT_BIND {
            self.declare(id, t)?;
            self.emit(id, Pick, t, distance)?;
            self.emit(id, Store(0), t, k as u32)?;
            return Ok(());
        }
        let ty = if p.kind == N_PAT_ENUM { TY_U64 } else { t };
        self.emit(id, Pick, ty, distance)?;
        let values = &self.chk.vals[..self.chk.val_n];
        let bits = match p.kind {
            N_PAT_BOOL => p.x as u64,
            N_PAT_STR => k as u64,
            N_PAT_INT | N_PAT_BYTE | N_PAT_ENUM | N_PAT_CONST if k < values.len() => values[k],
            _ => return Err(self.error(id, INVALID)),
        };
        if ty_is_128(ty) {
            let high = *values.get(k + 1).ok_or_else(|| self.error(id, INVALID))?;
            self.literal(id, TY_U64, bits)?;
            self.literal(id, TY_U64, high)?;
            self.emit(id, WideBinary(OP_EQ), ty, 0)?;
        } else {
            self.immediate(id, BinaryImmediate(OP_EQ), ty, bits)?;
        }
        *misses = self.emit(id, Branch(false), TY_BOOL, *misses)?;
        if p.kind == N_PAT_ENUM {
            let mut field = p.d;
            while field != NODE_NIL {
                self.pattern(field, width, misses)?;
                field = self.mem.node(field).link;
            }
        }
        Ok(())
    }

    fn match_expr(&mut self, id: u32, n: Node, t: u16) -> Result<()> {
        use Op::*;
        let base = self.height;
        let subject = self.ty(n.d);
        let payload = ty_is_enum(subject) && self.chk.einfo(subject).payload;
        let wide = ty_is_128(subject);
        if !scalar(subject) && !wide {
            return Err(self.error(n.d, UNSUPPORTED));
        }
        self.value(n.d, subject)?;
        let mut arm = n.b;
        let mut ends = NODE_NIL;
        while arm != NODE_NIL {
            let a = self.mem.node(arm);
            let mut pat = a.b;
            let mut hits = NODE_NIL;
            while pat != NODE_NIL {
                let p = self.mem.node(pat);
                if payload {
                    let mut misses = NODE_NIL;
                    self.pattern(pat, self.chk.size_of(subject), &mut misses)?;
                    hits = self.emit(pat, Jump, TY_UNIT, hits)?;
                    self.patch(misses);
                } else if p.kind == N_PAT_WILD {
                    hits = self.emit(pat, Jump, TY_UNIT, hits)?;
                } else {
                    let k = self.res(pat) as usize;
                    let bits = match p.kind {
                        N_PAT_BOOL => p.x as u64,
                        N_PAT_STR => k as u64,
                        N_PAT_INT | N_PAT_BYTE | N_PAT_ENUM | N_PAT_CONST if k < self.chk.val_n => {
                            self.chk.vals[k]
                        }
                        _ => return Err(self.error(pat, UNSUPPORTED)),
                    };
                    if wide {
                        let Some(&high) = self.chk.vals[..self.chk.val_n].get(k + 1) else {
                            return Err(self.error(pat, INVALID));
                        };
                        self.emit(pat, WideDup, subject, 0)?;
                        self.literal(pat, TY_U64, bits)?;
                        self.literal(pat, TY_U64, high)?;
                        self.emit(pat, WideBinary(OP_EQ), subject, 0)?;
                    } else {
                        self.emit(pat, Dup, subject, 0)?;
                        self.immediate(pat, BinaryImmediate(OP_EQ), subject, bits)?;
                    }
                    hits = self.emit(pat, Branch(true), TY_BOOL, hits)?;
                }
                pat = p.link;
            }
            let miss = self.emit(arm, Jump, TY_UNIT, NODE_NIL)?;
            self.patch(hits);
            self.emit(arm, Pop, subject, 0)?;
            self.value(a.e, t)?;
            ends = self.emit(arm, Jump, TY_UNIT, ends)?;
            self.patch(miss);
            self.height = base + self.width(subject);
            arm = a.link;
        }
        // Exhaustiveness was proved by the checker. Never fall into another
        // function if an invalid external discriminant somehow reaches us.
        self.emit(id, Unreachable, TY_UNIT, 0)?;
        self.patch(ends);
        self.height = base + self.width(t);
        Ok(())
    }

    fn host_matches(&self, t: u16, h: HostTy) -> bool {
        match h.kind {
            HT_STRUCT if ty_is_struct(t) => {
                let k = self.chk.sinfo(t).host;
                k != 0 && self.api.structs.get(k as usize - 1).map(|s| s.name) == Some(h.sname)
            }
            HT_ARR if ty_is_arr(t) => {
                let a = self.chk.ainfo(t);
                (scalar(h.elem) || ty_is_128(h.elem)) && a.elem == h.elem && a.len == h.len
            }
            _ => t == h.kind && (scalar(t) || ty_is_128(t) || t == TY_UNIT),
        }
    }

    fn call(&mut self, id: u32, n: Node, ret: u16, r: u32) -> Result<()> {
        let mut arg = n.b;
        let base = self.height;
        if r & RES_HOST != 0 {
            let index = (r & RES_MASK) as usize;
            let h = self
                .api
                .fns
                .get(index)
                .ok_or_else(|| self.error(id, INVALID))?;
            if index > u16::MAX as usize
                || h.params.len() != n.c as usize
                || !self.host_matches(ret, h.ret)
            {
                return Err(self.error(id, INVALID));
            }
            if self.width(ret) > HOST_RET_MAX {
                return Err(self.error(id, UNSUPPORTED));
            }
            for param in h.params {
                let at = self.ty(arg);
                if !self.host_matches(at, *param) {
                    return Err(self.error(id, INVALID));
                }
                self.value(arg, at)?;
                arg = self.mem.node(arg).link;
            }
            self.emit(id, Op::Host((self.height - base) as u16), ret, index as u32)?;
            if aggregate(ret) || ty_is_128(ret) {
                self.layout(id, ret, 0)?;
            }
        } else {
            let index = (r & RES_MFN_MASK) as usize;
            let method = n.kind == N_METHOD;
            if index >= self.chk.fn_n {
                return Err(self.error(id, INVALID));
            }
            let f = self.chk.fns[index];
            if f.param_n != n.c + method as u32 || f.ret != ret {
                return Err(self.error(id, INVALID));
            }
            let mut p = f.first_param;
            let mut slots = 0;
            if method {
                let pt = self.ty(p);
                let recv = self.ty(n.d);
                if r & RES_MPLACE != 0 {
                    if !ty_is_ref(pt) || self.chk.rinfo(pt).pointee != recv {
                        return Err(self.error(id, INVALID));
                    }
                    self.place(n.d)?;
                } else {
                    if pt != recv
                        && !(ty_is_ref(pt)
                            && ty_is_ref(recv)
                            && self.chk.rinfo(pt).pointee == self.chk.rinfo(recv).pointee
                            && self.chk.rinfo(pt).mutable == 0)
                    {
                        return Err(self.error(id, INVALID));
                    }
                    self.value(n.d, recv)?;
                }
                slots += self.width(pt);
                p = self.mem.node(p).link;
            }
            while p != NODE_NIL {
                let pt = self.ty(p);
                self.value(arg, pt)?;
                slots += self.width(pt);
                arg = self.mem.node(arg).link;
                p = self.mem.node(p).link;
            }
            if self.height != base + slots || slots > f.frame as usize {
                return Err(self.error(id, INVALID));
            }
            self.emit(id, Op::Call(slots as u16), ret, index as u32)?;
        }
        if arg != NODE_NIL {
            return Err(self.error(id, INVALID));
        }
        Ok(())
    }

    #[inline(never)]
    fn statement(&mut self, id: u32, n: Node) -> Result<()> {
        let before = self.height;
        match n.kind {
            N_LET if n.x & FLAG_TUPLE != 0 => {
                let ty = self.ty(id);
                if !ty_is_tuple(ty) {
                    return Err(self.error(id, INVALID));
                }
                let info = self.chk.tinfo(ty);
                if info.count as u32 != n.c {
                    return Err(self.error(id, INVALID));
                }
                self.value(n.e, ty)?;
                // Expressions ran left to right. Pop each complete field from
                // the top, retaining the checker's offsets (including '_').
                for i in (0..info.count as usize).rev() {
                    let slot = self.res(id) + info.offs[i] as u32;
                    let field = info.elems[i];
                    self.declare_at(id, field, slot as usize)?;
                    self.emit(id, Op::Store(0), field, slot)?;
                }
            }
            N_LET => {
                let ty = self.ty(n.e);
                self.value(n.e, ty)?;
                if self.width(ty) != 0 {
                    self.declare(id, ty)?;
                    self.emit(id, Op::Store(0), ty, self.res(id))?;
                }
            }
            N_EXPR_STMT => {
                let ty = self.ty(n.e);
                self.value(n.e, ty)?;
                if self.width(ty) != 0 {
                    self.emit(id, Op::Pop, ty, 0)?;
                }
            }
            N_ASSIGN => self.value(id, TY_UNIT)?,
            N_WHILE | N_LOOP | N_FOR => self.loop_body(id, n)?,
            N_BREAK => self.jumps.breaks = self.emit(id, Op::Jump, TY_UNIT, self.jumps.breaks)?,
            N_CONTINUE => {
                self.jumps.continues = self.emit(id, Op::Jump, TY_UNIT, self.jumps.continues)?
            }
            _ => return Err(self.error(id, UNSUPPORTED)),
        }
        if before != self.height {
            return Err(self.error(id, BAD_STACK));
        }
        Ok(())
    }

    #[inline(never)]
    fn loop_body(&mut self, id: u32, n: Node) -> Result<()> {
        use Op::*;
        let outer = self.jumps;
        self.jumps = NO_LOOP;
        let vt = self.ty(id);
        let slot = self.res(id);
        let inclusive = n.x & FLAG_INCLUSIVE != 0;
        let wide = ty_is_128(vt);
        let dup = if wide { WideDup } else { Dup };
        let compare = |op| if wide { WideBinary(op) } else { Binary(op) };
        if n.kind == N_FOR {
            self.value(n.b, vt)?;
            self.declare(id, vt)?;
            self.emit(id, Store(0), vt, slot)?;
            self.value(n.c, vt)?; // the upper bound lives across iterations
        }
        let head = self.pc as u32;
        if n.kind == N_WHILE {
            self.value(n.d, TY_BOOL)?;
        } else if n.kind == N_FOR {
            self.emit(id, dup, vt, 0)?;
            self.emit(id, Load, vt, slot)?;
            self.emit(id, compare(if inclusive { OP_GE } else { OP_GT }), vt, 0)?;
        }
        if n.kind != N_LOOP {
            self.jumps.breaks = self.emit(id, Branch(false), TY_BOOL, NODE_NIL)?;
        }
        self.value(n.e, TY_UNIT)?;
        self.patch(self.jumps.continues);
        if n.kind == N_FOR {
            if inclusive {
                self.emit(id, dup, vt, 0)?;
                self.emit(id, Load, vt, slot)?;
                self.emit(id, compare(OP_EQ), vt, 0)?;
                self.jumps.breaks = self.emit(id, Branch(true), TY_BOOL, self.jumps.breaks)?;
            }
            self.emit(id, Small, TY_U64, 1)?;
            if wide {
                self.emit(id, Small, TY_U64, 0)?;
            }
            self.emit(id, Store(OP_ADD), vt, slot)?;
        }
        self.emit(id, Jump, TY_UNIT, head)?;
        self.patch(self.jumps.breaks);
        if n.kind == N_FOR {
            self.emit(id, Pop, vt, 0)?;
        }
        self.jumps = outer;
        Ok(())
    }
}

// Cross-function transfers must always go through Call/Return. A jump must
// enter a block with the same live values as its fall-through predecessor.
fn valid_edges(code: &[Instruction], start: usize, pc: usize) -> bool {
    let ins = code[pc];
    let (pop, push) = ins.effect();
    let Some(rest) = (ins.height as usize).checked_sub(pop) else {
        return false;
    };
    match ins.op {
        Op::Pick if ins.arg < ins.extra || ins.arg > ins.height as u32 => return false,
        Op::Resize(old) if ins.arg > u32::from(old).min(ins.extra) => return false,
        Op::Project(old) if ins.arg.saturating_add(ins.extra) > u32::from(old) => return false,
        _ => {}
    }
    let after = rest + push;
    let valid = |target: usize| {
        target >= start
            && target < code.len()
            && !matches!(code[target].op, Op::Slot)
            && code[target].height as usize == after
    };
    let next = pc + 1 + ins.descriptors();
    !matches!(ins.op, Op::Slot)
        && next <= code.len()
        && code[pc + 1..next].iter().all(|i| matches!(i.op, Op::Slot))
        && after <= CAP_VSTACK
        && (!matches!(ins.op, Op::Jump | Op::Branch(_)) || valid(ins.arg as usize))
        && (matches!(ins.op, Op::Jump | Op::Return | Op::Unreachable) || valid(next))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptors_are_not_jump_targets() {
        let mut code = [EMPTY; 4];
        code[0] = Instruction {
            op: Op::Host(0),
            ty: TY_STRUCT0,
            extra: 1,
            ..EMPTY
        };
        code[1] = Instruction {
            op: Op::Slot,
            height: 1,
            ty: TY_BOOL,
            ..EMPTY
        };
        code[2] = Instruction {
            op: Op::Jump,
            height: 1,
            arg: 1,
            ..EMPTY
        };
        assert!(valid_edges(&code, 0, 0));
        assert!(!valid_edges(&code, 0, 1));
        assert!(!valid_edges(&code, 0, 2));
        code[1].op = Op::Return;
        assert!(!valid_edges(&code, 0, 0));
        assert!(!valid_edges(&code[..1], 0, 0));
    }

    #[test]
    fn jump_range_and_stack_effects() {
        let mut code = [EMPTY; 4];
        code[1] = Instruction {
            op: Op::Branch(false),
            height: 1,
            arg: 3,
            ..EMPTY
        };
        assert!(valid_edges(&code, 1, 1));
        for bad in [0, 1, 4, u32::MAX] {
            code[1].arg = bad;
            assert!(!valid_edges(&code, 1, 1));
        }
        code[1].arg = 3;
        code[2].height = 1;
        assert!(!valid_edges(&code, 1, 1));
        code[1].height = 0;
        assert!(!valid_edges(&code, 1, 1));
    }
}
