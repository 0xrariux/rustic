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
    reply: u16,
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
            reply: TY_UNIT,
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
                width(self.reply),
            ))
        } else {
            None
        }
    }

    fn fail(&mut self, code: u16, node: u32) -> u16 {
        let n = self.program.mem.node(node);
        self.trap = Diag {
            code,
            span: Span { lo: n.lo, hi: n.hi },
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
        if fi >= prog.chk.fn_n {
            return self.fail(E_T_NO_ENTRY, NODE_NIL);
        }
        let f = prog.chk.fns[fi];
        if args.len() != f.param_n as usize {
            return self.fail(E_T_HOST, f.node);
        }
        let mut p = f.first_param;
        for &v in args {
            if !self.valid(v, prog.chk.ty[p as usize]) {
                return self.fail(E_T_HOST, p);
            }
            p = prog.mem.node(p).link;
        }
        let end = f.frame as usize;
        self.buf.locals[..args.len()].copy_from_slice(args);
        self.buf.locals[args.len()..end].fill(0);
        self.frame.end = end;
        self.frame.pc = prog.entries[fi] as usize;
        self.run()
    }

    fn valid(&self, v: u64, ty: u16) -> bool {
        match ty {
            TY_BOOL => v <= 1,
            TY_STR => v < self.program.chk.str_n as u64,
            TY_F32 => v <= u32::MAX as u64,
            TY_F64 => true,
            _ => mask_to(v, ty) == v,
        }
    }

    pub fn resume(&mut self, ret: &[u64]) -> u16 {
        if !self.pending {
            return self.fail(E_T_HOST, NODE_NIL);
        }
        let node = self.program.code[self.frame.pc - 1].node;
        if ret.len() != width(self.reply) || (!ret.is_empty() && !self.valid(ret[0], self.reply)) {
            return self.fail(E_T_HOST, node);
        }
        self.pending = false;
        self.sp -= self.argc;
        if !ret.is_empty() {
            if self.sp == CAP_VSTACK {
                return self.fail(E_T_STACK, node);
            }
            self.buf.values[self.sp] = ret[0];
            self.sp += 1;
        }
        self.run()
    }

    /// Pump the same Platform interface as the tree interpreter.
    pub fn call(&mut self, fi: usize, args: &[u64], fuel: u64, host: &mut dyn Platform) -> SrErr {
        if fi >= self.program.chk.fn_n {
            self.start(fi, args, fuel);
            return SR_E_LINK;
        }
        let mut status = self.start(fi, args, fuel);
        while let Some((id, args, n)) = self.request() {
            let mut ret = [0u64; 1];
            let err = host.host_call(id, args, &mut ret[..n]);
            if err != SR_OK {
                self.fail(E_T_HOST, self.program.code[self.frame.pc - 1].node);
                return err;
            }
            status = self.resume(&ret[..n]);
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
                return self.fail(E_T_FUEL, ins.node);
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
                Small | Literal | Constant | Load | Dup => {
                    if self.sp == CAP_VSTACK {
                        return self.fail(E_T_STACK, ins.node);
                    }
                    v[self.sp] = match ins.op {
                        Small => ins.arg as u64,
                        Literal => program.chk.vals[arg],
                        Constant => program.chk.consts[arg].bits,
                        Load => self.buf.locals[self.frame.fp + arg],
                        _ => v[self.sp - 1],
                    };
                    self.sp += 1;
                }
                Pop => self.sp -= 1,
                Store(op) => {
                    self.sp -= 1;
                    let dest = &mut self.buf.locals[self.frame.fp + arg];
                    *dest = if op == 0 {
                        v[self.sp]
                    } else {
                        ce_bin(op, *dest, v[self.sp], ty, &mut err)
                    };
                }
                Unary(op) => {
                    let top = &mut v[self.sp - 1];
                    *top = un_op(op, *top, ty, &mut err);
                }
                Binary(op) => {
                    self.sp -= 1;
                    v[self.sp - 1] = ce_bin(op, v[self.sp - 1], v[self.sp], ty, &mut err);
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
                        return self.fail(E_T_ASSERT, ins.node);
                    }
                }
                Host(argc) => {
                    self.pending = true;
                    self.host = ins.arg as u16;
                    self.argc = argc as usize;
                    self.reply = ty;
                    return RAN_HOST;
                }
                Call(argc) => {
                    let fp = self.frame.end;
                    let end = fp + program.chk.fns[arg].frame as usize;
                    if self.depth == CALL_DEPTH_MAX || end > CAP_FRAME_MEM {
                        return self.fail(E_T_STACK, ins.node);
                    }
                    self.buf.calls[self.depth] = self.frame;
                    self.depth += 1;
                    let base = self.sp - argc as usize;
                    self.buf.locals[fp..fp + argc as usize].copy_from_slice(&v[base..self.sp]);
                    self.buf.locals[fp + argc as usize..end].fill(0);
                    self.sp = base;
                    self.frame = Frame {
                        pc: program.entries[arg] as usize,
                        fp,
                        base,
                        end,
                    };
                }
                Return => {
                    let slots = width(ty);
                    if slots != 0 {
                        v[self.frame.base] = v[self.sp - 1];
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
                return self.fail(E_T_ARITH, ins.node);
            }
        }
    }
}
