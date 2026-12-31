use super::*;
use crate::platform::{SR_E_LINK, SR_E_TRAP};
use crate::{Platform, SrErr, CALL_DEPTH_MAX, CAP_FRAME_MEM, RAN_DONE, RAN_HOST, RAN_TRAP, SR_OK};

#[derive(Clone, Copy)]
struct Frame {
    pc: usize,
    fp: usize,
    base: usize,
    end: usize,
}
const ROOT: Frame = Frame {
    pc: 0,
    fp: 0,
    base: 0,
    end: 0,
};

/// Per-instance storage, independent of the shared immutable instructions.
pub struct Stacks {
    values: [u64; CAP_VSTACK],
    locals: [u64; CAP_FRAME_MEM],
    calls: [Frame; CALL_DEPTH_MAX],
}

pub const STACKS_INIT: Stacks = Stacks {
    values: [0; CAP_VSTACK],
    locals: [0; CAP_FRAME_MEM],
    calls: [ROOT; CALL_DEPTH_MAX],
};

pub struct Vm<'a> {
    program: &'a Program<'a>,
    buf: &'a mut Stacks,
    frame: Frame,
    depth: usize,
    sp: usize,
    pending: bool,
    host: u16,
    argc: usize,
    reply_slots: usize,
    result_size: usize,
    fuel: u64,
    pub trap: Diag,
    pub trap_msg: u32,
}

impl<'a> Vm<'a> {
    pub fn new(program: &'a Program<'a>, stacks: &'a mut Stacks) -> Self {
        Self {
            program,
            buf: stacks,
            frame: ROOT,
            depth: 0,
            sp: 0,
            pending: false,
            host: 0,
            argc: 0,
            reply_slots: 0,
            result_size: 0,
            fuel: 0,
            trap: DIAG_NONE,
            trap_msg: NODE_NIL,
        }
    }

    pub fn remaining(&self) -> u64 {
        self.fuel
    }
    pub fn result(&self) -> &[u64] {
        &self.buf.values[..self.result_size]
    }

    /// The request remains borrowed until the caller supplies the reply.
    pub fn request(&self) -> Option<(u16, &[u64], usize)> {
        if self.pending {
            Some((
                self.host,
                &self.buf.values[self.sp - self.argc..self.sp],
                self.reply_slots,
            ))
        } else {
            None
        }
    }

    fn fail(&mut self, code: u16, span: Span) -> u16 {
        self.trap = Diag {
            code,
            span,
            a: 0,
            b: 0,
        };
        self.pending = false;
        self.result_size = 0;
        RAN_TRAP
    }

    /// Restart at a checked entry with a fresh instruction budget. Slots above
    /// the live stack tops are inaccessible; every local is initialized on entry.
    pub fn start(&mut self, fi: usize, args: &[u64], fuel: u64) -> u16 {
        self.frame = ROOT;
        self.sp = 0;
        self.depth = 0;
        self.pending = false;
        self.fuel = fuel;
        self.result_size = 0;
        self.trap = DIAG_NONE;
        self.trap_msg = NODE_NIL;
        let prog = self.program;
        if fi >= prog.entries.len() {
            return self.fail(E_T_NO_ENTRY, SPAN_NONE);
        }
        let entry = prog.entries[fi];
        let pc = entry.arg as usize;
        if args.len() != entry.height as usize {
            return self.fail(E_T_HOST, prog.code[pc].span);
        }
        let layout = &prog.code[entry.span.lo as usize..pc];
        if let Err(span) = self.valid_args(args, layout) {
            return self.fail(E_T_HOST, span);
        }
        let end = entry.extra as usize;
        self.buf.locals[..args.len()].copy_from_slice(args);
        self.buf.locals[args.len()..end].fill(0);
        self.frame.end = end;
        self.frame.pc = pc;
        self.run()
    }

    // The compiler verifies the descriptor tree and bounds its depth.
    // Only the active alternative is decoded. Padding must be canonical.
    fn valid_args(&self, mut args: &[u64], mut layout: &[Instruction]) -> Result<(), Span> {
        while let Some((&slot, rest)) = layout.split_first() {
            layout = rest;
            let v = args[0];
            if !self.valid(v, slot) {
                return Err(slot.span);
            }
            if ty_is_enum(slot.ty) && slot.extra > 1 {
                let width = slot.extra as usize;
                for tag in 0..slot.arg {
                    let header = layout[0];
                    let (fields, next) = layout[1..].split_at(header.extra as usize);
                    layout = next;
                    if u64::from(tag) == v {
                        let end = 1 + header.arg as usize;
                        self.valid_args(&args[1..end], fields)?;
                        if args[end..width].iter().any(|&v| v != 0) {
                            return Err(slot.span);
                        }
                    }
                }
                args = &args[width..];
            } else {
                args = &args[1..];
            }
        }
        debug_assert!(args.is_empty());
        Ok(())
    }

    fn valid(&self, v: u64, slot: Instruction) -> bool {
        match slot.ty {
            TY_BOOL => v <= 1,
            TY_STR => v < self.program.strings as u64,
            TY_F32 => v <= u32::MAX as u64,
            TY_F64 => true,
            t if ty_is_enum(t) => v < slot.arg as u64,
            t if ty_is_int(t) => mask_to(v, t) == v,
            // References must originate inside this VM, never in the host.
            _ => false,
        }
    }

    pub fn resume(&mut self, ret: &[u64]) -> u16 {
        if !self.pending {
            return self.fail(E_T_HOST, SPAN_NONE);
        }
        let pc = self.frame.pc;
        let ins = self.program.code[pc - 1];
        if ret.len() != self.reply_slots {
            return self.fail(E_T_HOST, ins.span);
        }
        if ret.is_empty() {
            self.pending = false;
            self.sp -= self.argc;
            return self.run();
        }
        let descriptors = ins.descriptors();
        if descriptors != 0 {
            for (&v, &slot) in ret.iter().zip(&self.program.code[pc..pc + descriptors]) {
                if !self.valid(v, slot) {
                    return self.fail(E_T_HOST, ins.span);
                }
            }
        } else if !self.valid(ret[0], ins) {
            return self.fail(E_T_HOST, ins.span);
        }
        self.pending = false;
        self.frame.pc += descriptors;
        self.sp -= self.argc;
        let end = self.sp + ret.len();
        if end > CAP_VSTACK {
            return self.fail(E_T_STACK, ins.span);
        }
        self.buf.values[self.sp..end].copy_from_slice(ret);
        self.sp = end;
        self.run()
    }

    /// Pump the same Platform interface as the tree interpreter.
    pub fn call(&mut self, fi: usize, args: &[u64], fuel: u64, host: &mut dyn Platform) -> SrErr {
        if fi >= self.program.entries.len() {
            self.start(fi, args, fuel);
            return SR_E_LINK;
        }
        let mut status = self.start(fi, args, fuel);
        while let Some((id, args, n)) = self.request() {
            // Keep scalar and void requests off the wide-return path.
            let mut scalar = [0u64; 1];
            let mut wide;
            let ret = if n <= 1 {
                &mut scalar[..n]
            } else {
                wide = [0u64; crate::HOST_RET_MAX];
                &mut wide[..n]
            };
            let err = host.host_call(id, args, ret);
            if err != SR_OK {
                self.fail(E_T_HOST, self.program.code[self.frame.pc - 1].span);
                return err;
            }
            status = self.resume(ret);
        }
        if status == RAN_DONE {
            SR_OK
        } else {
            SR_E_TRAP
        }
    }

    fn run(&mut self) -> u16 {
        use Op::*;
        let program = self.program;
        loop {
            let ins = program.code[self.frame.pc];
            if self.fuel == 0 {
                return self.fail(E_T_FUEL, ins.span);
            }
            self.fuel -= 1;
            self.frame.pc += 1;
            // Relative heights and underflow were checked at compilation.
            // Absolute capacity also depends on the dynamic call chain.
            debug_assert_eq!(self.sp, self.frame.base + ins.height as usize);
            let arg = ins.arg as usize;
            let ty = ins.ty;
            let mut err = CeErr { any: false };
            let v = &mut self.buf.values;
            match ins.op {
                Small | Load | Dup | Address => {
                    let count = if matches!(ins.op, Load) {
                        ins.extra as usize
                    } else {
                        1
                    };
                    if self.sp + count > CAP_VSTACK {
                        return self.fail(E_T_STACK, ins.span);
                    }
                    let local = self.frame.fp + arg;
                    if count == 1 {
                        v[self.sp] = match ins.op {
                            Small => ins.arg as u64 | (ins.extra as u64) << 32,
                            Load => self.buf.locals[local],
                            Address => local as u64,
                            _ => v[self.sp - 1],
                        };
                    } else {
                        v[self.sp..self.sp + count]
                            .copy_from_slice(&self.buf.locals[local..local + count]);
                    }
                    self.sp += count;
                }
                Pop => self.sp -= ins.extra as usize,
                Store(op) | Write(op) => {
                    let count = ins.extra as usize;
                    let dest = if matches!(ins.op, Write(_)) {
                        self.sp -= 1;
                        let addr = v[self.sp];
                        if addr > self.frame.end as u64 || addr as usize + count > self.frame.end {
                            return self.fail(E_T_INTERNAL, ins.span);
                        }
                        addr as usize
                    } else {
                        self.frame.fp + arg
                    };
                    self.sp -= count;
                    if count == 1 {
                        let d = &mut self.buf.locals[dest];
                        *d = if op == 0 {
                            v[self.sp]
                        } else {
                            ce_bin(op, *d, v[self.sp], ty, &mut err)
                        };
                    } else if op != 0 && ty_is_128(ty) {
                        let lhs = wide(&self.buf.locals, dest);
                        let rhs = wide(v, self.sp);
                        let result = ce_bin128(op, lhs, rhs, ty_is_signed(ty), &mut err);
                        if !err.any {
                            put_wide(&mut self.buf.locals, dest, result);
                        }
                    } else {
                        self.buf.locals[dest..dest + count]
                            .copy_from_slice(&v[self.sp..self.sp + count]);
                    }
                }
                Reserve => {
                    let end = self.sp + ins.extra as usize;
                    if end > CAP_VSTACK {
                        return self.fail(E_T_STACK, ins.span);
                    }
                    v[self.sp..end].fill(0);
                    self.sp = end;
                }
                InitField => {
                    let old = self.sp;
                    self.sp -= ins.extra as usize;
                    v.copy_within(self.sp..old, self.sp - arg);
                }
                Repeat => {
                    let base = self.sp - arg;
                    let end = base + ins.extra as usize;
                    if end > CAP_VSTACK {
                        return self.fail(E_T_STACK, ins.span);
                    }
                    if arg != 0 {
                        for start in (self.sp..end).step_by(arg) {
                            v.copy_within(base..base + arg, start);
                        }
                    }
                    self.sp = end;
                }
                Pick => {
                    let count = ins.extra as usize;
                    if self.sp + count > CAP_VSTACK {
                        return self.fail(E_T_STACK, ins.span);
                    }
                    let source = self.sp - arg;
                    v.copy_within(source..source + count, self.sp);
                    self.sp += count;
                }
                Resize(old) => {
                    let base = self.sp - old as usize;
                    let end = base + ins.extra as usize;
                    if end > CAP_VSTACK {
                        return self.fail(E_T_STACK, ins.span);
                    }
                    v[base + arg..end].fill(0);
                    self.sp = end;
                }
                Project(base_width) => {
                    let base = self.sp - base_width as usize;
                    let count = ins.extra as usize;
                    v.copy_within(base + arg..base + arg + count, base);
                    self.sp = base + count;
                }
                Str(bytes) => {
                    let id = v[self.sp - 1] as usize;
                    if id >= program.strings {
                        return self.fail(E_T_INTERNAL, ins.span);
                    }
                    let entry = program.data[id];
                    if bytes {
                        if self.sp == CAP_VSTACK {
                            return self.fail(E_T_STACK, ins.span);
                        }
                        v[self.sp - 1] = POOL_TAG | entry.arg as u64;
                        self.sp += 1;
                    }
                    v[self.sp - 1] = entry.extra as u64;
                }
                Subslice(has_end) => {
                    self.sp -= 1 + has_end as usize;
                    let len = v[self.sp - 1];
                    let lo = v[self.sp];
                    let hi = if has_end { v[self.sp + 1] } else { len };
                    if lo > hi || hi > len {
                        return self.fail(E_T_OOB, ins.span);
                    }
                    v[self.sp - 2] += lo * arg as u64;
                    v[self.sp - 1] = hi - lo;
                }
                SliceIndex => {
                    self.sp -= 2;
                    let index = v[self.sp + 1];
                    if index >= v[self.sp] {
                        return self.fail(E_T_OOB, ins.span);
                    }
                    v[self.sp - 1] += index * ins.extra as u64;
                }
                Index | IndexAddress => {
                    self.sp -= 1;
                    let idx = v[self.sp];
                    if idx >= arg as u64 {
                        return self.fail(E_T_OOB, ins.span);
                    }
                    let size = ins.extra as usize;
                    let offset = idx as usize * size;
                    if matches!(ins.op, IndexAddress) {
                        v[self.sp - 1] += offset as u64;
                    } else {
                        let base = self.sp - arg * size;
                        v.copy_within(base + offset..base + offset + size, base);
                        self.sp = base + size;
                    }
                }
                Offset => v[self.sp - 1] += ins.arg as u64,
                Read => {
                    self.sp -= 1;
                    let start = v[self.sp];
                    if start & POOL_TAG != 0 && ty == TY_U8 {
                        let offset = (start & !POOL_TAG) as usize;
                        let Some(word) = program.data.get(program.strings + offset / 8) else {
                            return self.fail(E_T_INTERNAL, ins.span);
                        };
                        let bits = word.arg as u64 | (word.extra as u64) << 32;
                        v[self.sp] = (bits >> ((offset % 8) * 8)) & 255;
                        self.sp += 1;
                        continue;
                    }
                    let count = ins.extra as usize;
                    if start > self.frame.end as u64 || start as usize + count > self.frame.end {
                        return self.fail(E_T_INTERNAL, ins.span);
                    }
                    if self.sp + count > CAP_VSTACK {
                        return self.fail(E_T_STACK, ins.span);
                    }
                    let start = start as usize;
                    v[self.sp..self.sp + count]
                        .copy_from_slice(&self.buf.locals[start..start + count]);
                    self.sp += count;
                }
                Unreachable | Slot => return self.fail(E_T_INTERNAL, ins.span),
                WideDup => {
                    if self.sp + 2 > CAP_VSTACK {
                        return self.fail(E_T_STACK, ins.span);
                    }
                    v.copy_within(self.sp - 2..self.sp, self.sp);
                    self.sp += 2;
                }
                NarrowShift => {
                    self.sp -= 1;
                    if v[self.sp] != 0 {
                        v[self.sp - 1] = u64::MAX;
                    }
                }
                WideUnary(op) => {
                    let x = un_op128(op, wide(v, self.sp - 2), &mut err);
                    put_wide(v, self.sp - 2, x);
                }
                WideBinary(op) => {
                    self.sp -= 4;
                    let result = ce_bin128(
                        op,
                        wide(v, self.sp),
                        wide(v, self.sp + 2),
                        ty_is_signed(ty),
                        &mut err,
                    );
                    if op >= OP_EQ {
                        v[self.sp] = result as u64;
                        self.sp += 1;
                    } else {
                        put_wide(v, self.sp, result);
                        self.sp += 2;
                    }
                }
                WideCast(from) => {
                    self.sp -= 1 + ty_is_128(from) as usize;
                    let bits = if ty_is_128(from) {
                        wide(v, self.sp)
                    } else {
                        v[self.sp] as u128
                    };
                    let result = crate::machine::cast_wide(bits, from, ty);
                    if ty_is_128(ty) {
                        if self.sp + 2 > CAP_VSTACK {
                            return self.fail(E_T_STACK, ins.span);
                        }
                        put_wide(v, self.sp, result);
                        self.sp += 2;
                    } else {
                        v[self.sp] = result as u64;
                        self.sp += 1;
                    }
                }
                WidePrimitive(op) => {
                    self.sp -= arg;
                    let a = wide(v, self.sp - 2);
                    let b = match arg {
                        0 => 0,
                        1 => v[self.sp] as u128,
                        _ => wide(v, self.sp),
                    };
                    let x = if prim_is_sat(op as u32) {
                        sat_prim128(op as u32, a, b, ty_is_signed(ty))
                    } else {
                        wrap_prim128(op as u32, a, b)
                    };
                    put_wide(v, self.sp - 2, x);
                }
                Unary(op) => {
                    let top = &mut v[self.sp - 1];
                    *top = un_op(op, *top, ty, &mut err);
                }
                Binary(op) => {
                    self.sp -= 1;
                    v[self.sp - 1] = ce_bin(op, v[self.sp - 1], v[self.sp], ty, &mut err);
                }
                BinaryImmediate(op) => {
                    let rhs = ins.arg as u64 | (ins.extra as u64) << 32;
                    let top = &mut v[self.sp - 1];
                    *top = ce_bin(op, *top, rhs, ty, &mut err);
                }
                Cast(from) => {
                    let top = &mut v[self.sp - 1];
                    *top = cast_bits(*top, from, ty);
                }
                Primitive(op) => {
                    self.sp -= arg;
                    let a = v[self.sp - 1];
                    let b = if arg == 0 { 0 } else { v[self.sp] };
                    v[self.sp - 1] = match op as u32 {
                        PRIM_TO_BITS => a,
                        PRIM_IS_NAN if ty == TY_F32 => f32::from_bits(a as u32).is_nan() as u64,
                        PRIM_IS_NAN => f64::from_bits(a).is_nan() as u64,
                        op if prim_is_sat(op) => sat_prim(op, a, b, ty),
                        op => wrap_prim(op, a, b, ty),
                    };
                }
                Jump => self.frame.pc = arg,
                Branch(test) => {
                    self.sp -= 1;
                    if (v[self.sp] != 0) == test {
                        self.frame.pc = arg;
                    }
                }
                Assert => {
                    self.sp -= 1;
                    if v[self.sp] == 0 {
                        self.trap_msg = ins.arg;
                        return self.fail(E_T_ASSERT, ins.span);
                    }
                }
                Host(argc) => {
                    self.pending = true;
                    self.host = ins.arg as u16;
                    self.argc = argc as usize;
                    self.reply_slots = ins.extra as usize;
                    return RAN_HOST;
                }
                Call(argc) => {
                    let fp = self.frame.end;
                    let end = fp + program.entries[arg].extra as usize;
                    if self.depth == CALL_DEPTH_MAX || end > CAP_FRAME_MEM {
                        return self.fail(E_T_STACK, ins.span);
                    }
                    self.buf.calls[self.depth] = self.frame;
                    self.depth += 1;
                    let base = self.sp - argc as usize;
                    self.buf.locals[fp..fp + argc as usize].copy_from_slice(&v[base..self.sp]);
                    self.buf.locals[fp + argc as usize..end].fill(0);
                    self.sp = base;
                    self.frame = Frame {
                        pc: program.entries[arg].arg as usize,
                        fp,
                        base,
                        end,
                    };
                }
                Return => {
                    let slots = ins.extra as usize;
                    if slots == 1 {
                        v[self.frame.base] = v[self.sp - 1];
                    } else if slots > 1 {
                        v.copy_within(self.sp - slots..self.sp, self.frame.base);
                    }
                    self.sp = self.frame.base + slots;
                    if self.depth == 0 {
                        self.result_size = slots;
                        return RAN_DONE;
                    }
                    self.depth -= 1;
                    self.frame = self.buf.calls[self.depth];
                }
            }
            if err.any {
                return self.fail(E_T_ARITH, ins.span);
            }
        }
    }
}

fn wide(slots: &[u64], i: usize) -> u128 {
    slots[i] as u128 | (slots[i + 1] as u128) << 64
}

fn put_wide(slots: &mut [u64], i: usize, x: u128) {
    slots[i] = x as u64;
    slots[i + 1] = (x >> 64) as u64;
}
