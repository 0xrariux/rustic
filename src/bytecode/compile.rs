use super::*;
use crate::parse::PARSE_DEPTH_CAP;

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
    height: usize,
    depth: u16,
    vars: [u16; FRAME_MAX as usize],
    frame: usize,
    ret: u16,
    jumps: Loop,
}

/// Lower every function before starting any execution. The caller must pass
/// the immutable Mem and Chk from a successful check_source with this API.
pub fn compile<'a>(
    mem: &'a Mem,
    chk: &'a Chk,
    api: &HostDef,
    code: &'a mut [Instruction],
) -> Result<Program<'a>> {
    let mut c = Compiler {
        mem,
        chk,
        api,
        code,
        pc: 0,
        height: 0,
        depth: 0,
        vars: [TY_ERR; FRAME_MAX as usize],
        frame: 0,
        ret: TY_UNIT,
        jumps: NO_LOOP,
    };
    if mem.diag_n != 0 || mem.overflow || chk.fn_n > CAP_FNS {
        return Err(c.error(mem.root_first, INVALID));
    }
    let mut item = mem.root_first;
    while item != NODE_NIL {
        let n = mem.node(item);
        if n.kind != N_FN && !(n.kind == N_CONST && scalar(c.ty(n.e))) {
            return Err(c.error(item, UNSUPPORTED));
        }
        item = n.link;
    }
    let mut entries = [0; CAP_FNS];
    for (fi, f) in chk.fns[..chk.fn_n].iter().enumerate() {
        let start = c.pc;
        entries[fi] = start as u32;
        c.frame = f.frame as usize;
        if c.frame > c.vars.len() || !(f.ret == TY_UNIT || scalar(f.ret)) {
            return Err(c.error(f.node, UNSUPPORTED));
        }
        c.ret = f.ret;
        c.vars[..c.frame].fill(TY_ERR);
        c.height = 0;
        let mut p = f.first_param;
        let mut argc = 0;
        while p != NODE_NIL {
            if !scalar(c.ty(p)) {
                return Err(c.error(p, UNSUPPORTED));
            }
            if c.res(p) != argc {
                return Err(c.error(p, INVALID));
            }
            c.declare(p, c.ty(p))?;
            argc += 1;
            p = mem.node(p).link;
        }
        if argc != f.param_n {
            return Err(c.error(f.node, INVALID));
        }
        let body = mem.node(f.node).e;
        c.value(body, f.ret)?;
        c.emit(body, Op::Return, f.ret, 0)?;
        c.verify(start)?;
    }
    Ok(Program {
        mem,
        chk,
        code: &c.code[..c.pc],
        entries,
    })
}

impl Compiler<'_, '_> {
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

    fn declare(&mut self, id: u32, ty: u16) -> Result<()> {
        let slot = self.res(id) as usize;
        if slot >= self.frame || self.vars[slot] != TY_ERR {
            return Err(self.error(id, INVALID));
        }
        self.vars[slot] = ty;
        Ok(())
    }

    fn emit(&mut self, node: u32, op: Op, ty: u16, arg: u32) -> Result<u32> {
        if self.pc >= self.code.len() {
            return Err(self.error(node, "bytecode instruction capacity exceeded"));
        }
        let ins = Instruction {
            op,
            ty,
            height: self.height as u16,
            node,
            arg,
        };
        let (pop, push) = ins.effect();
        if self.height < pop || self.height - pop + push > CAP_VSTACK {
            return Err(self.error(node, BAD_STACK));
        }
        self.height = self.height - pop + push;
        let i = self.pc;
        self.code[i] = ins;
        self.pc += 1;
        Ok(i as u32)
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
    fn verify(&self, start: usize) -> Result<()> {
        for pc in start..self.pc {
            let ins = self.code[pc];
            if !valid_edges(&self.code[..self.pc], start, pc) {
                return Err(self.error(ins.node, BAD_STACK));
            }
            if matches!(ins.op, Op::Load | Op::Store(_))
                && (ins.arg as usize >= self.frame || self.vars[ins.arg as usize] != ins.ty)
            {
                return Err(self.error(ins.node, INVALID));
            }
        }
        Ok(())
    }

    fn value(&mut self, id: u32, want: u16) -> Result<()> {
        if id == NODE_NIL && want == TY_UNIT {
            return Ok(());
        }
        let t = self.ty(id);
        if !scalar(t) && t != TY_UNIT && t != TY_NEVER {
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
            self.height = base + width(want);
        } else if self.height != base + width(t) {
            return Err(self.error(id, BAD_STACK));
        }
        Ok(())
    }

    fn expr(&mut self, id: u32, n: Node, t: u16) -> Result<()> {
        use Op::*;
        let r = self.res(id);
        match n.kind {
            N_LIT_UNIT => {}
            N_LIT_BOOL => {
                self.emit(id, Small, t, n.x as u32)?;
            }
            N_LIT_STR => {
                self.emit(id, Small, t, r)?;
            }
            N_LIT_INT | N_LIT_FLOAT | N_LIT_BYTE | N_PATHCONST => {
                if r as usize >= self.chk.val_n {
                    return Err(self.error(id, INVALID));
                }
                self.emit(id, Literal, t, r)?;
            }
            N_NAME if r & RES_CONST != 0 => {
                let k = (r & RES_MASK) as usize;
                if k >= self.chk.const_n || self.chk.consts[k].ty != t {
                    return Err(self.error(id, INVALID));
                }
                self.emit(id, Constant, t, k as u32)?;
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
                    self.emit(id, Unary(n.x), t, 0)?;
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
                self.value(n.e, rhs)?;
                self.emit(id, Binary(n.x), lhs, 0)?;
            }
            N_CAST => {
                let from = self.ty(n.d);
                self.value(n.d, from)?;
                self.emit(id, Cast(from), t, 0)?;
            }
            N_ASSIGN => {
                if self.mem.node(n.d).kind != N_NAME {
                    return Err(self.error(n.d, UNSUPPORTED));
                }
                let target = self.ty(n.d);
                let rhs = if matches!(n.x, OP_SHL | OP_SHR) {
                    self.ty(n.e)
                } else {
                    target
                };
                self.value(n.e, rhs)?;
                self.emit(id, Store(n.x), target, self.res(n.d))?;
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
            N_METHOD if r & RES_PRIM != 0 => {
                let recv = self.ty(n.d);
                self.value(n.d, recv)?;
                if n.c == 1 {
                    self.value(n.b, self.ty(n.b))?;
                }
                self.emit(id, Primitive((r & RES_PRIM_MASK) as u16), recv, n.c)?;
            }
            _ => return Err(self.error(id, UNSUPPORTED)),
        }
        Ok(())
    }

    fn call(&mut self, id: u32, n: Node, ret: u16, r: u32) -> Result<()> {
        let mut arg = n.b;
        if r & RES_HOST != 0 {
            let index = (r & RES_MASK) as usize;
            let h = self
                .api
                .fns
                .get(index)
                .ok_or_else(|| self.error(id, INVALID))?;
            if index > u16::MAX as usize || h.params.len() != n.c as usize || h.ret.kind != ret {
                return Err(self.error(id, INVALID));
            }
            for param in h.params {
                if !scalar(param.kind) {
                    return Err(self.error(id, UNSUPPORTED));
                }
                self.value(arg, param.kind)?;
                arg = self.mem.node(arg).link;
            }
            self.emit(id, Op::Host(n.c as u16), ret, index as u32)?;
        } else {
            if r as usize >= self.chk.fn_n {
                return Err(self.error(id, INVALID));
            }
            let f = self.chk.fns[r as usize];
            if f.param_n != n.c || f.ret != ret {
                return Err(self.error(id, INVALID));
            }
            let mut p = f.first_param;
            while p != NODE_NIL {
                self.value(arg, self.ty(p))?;
                arg = self.mem.node(arg).link;
                p = self.mem.node(p).link;
            }
            self.emit(id, Op::Call(n.c as u16), ret, r)?;
        }
        if arg != NODE_NIL {
            return Err(self.error(id, INVALID));
        }
        Ok(())
    }

    fn statement(&mut self, id: u32, n: Node) -> Result<()> {
        let before = self.height;
        match n.kind {
            N_LET if n.x & FLAG_TUPLE == 0 => {
                let ty = self.ty(n.e);
                self.value(n.e, ty)?;
                if scalar(ty) {
                    self.declare(id, ty)?;
                    self.emit(id, Op::Store(0), ty, self.res(id))?;
                }
            }
            N_EXPR_STMT => {
                let ty = self.ty(n.e);
                self.value(n.e, ty)?;
                if width(ty) != 0 {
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

    fn loop_body(&mut self, id: u32, n: Node) -> Result<()> {
        use Op::*;
        let outer = self.jumps;
        self.jumps = NO_LOOP;
        let vt = self.ty(id);
        let slot = self.res(id);
        let inclusive = n.x & FLAG_INCLUSIVE != 0;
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
            self.emit(id, Dup, vt, 0)?;
            self.emit(id, Load, vt, slot)?;
            self.emit(id, Binary(if inclusive { OP_GE } else { OP_GT }), vt, 0)?;
        }
        if n.kind != N_LOOP {
            self.jumps.breaks = self.emit(id, Branch(false), TY_BOOL, NODE_NIL)?;
        }
        self.value(n.e, TY_UNIT)?;
        self.patch(self.jumps.continues);
        if n.kind == N_FOR {
            if inclusive {
                self.emit(id, Dup, vt, 0)?;
                self.emit(id, Load, vt, slot)?;
                self.emit(id, Binary(OP_EQ), vt, 0)?;
                self.jumps.breaks = self.emit(id, Branch(true), TY_BOOL, self.jumps.breaks)?;
            }
            self.emit(id, Small, vt, 1)?;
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
    let after = rest + push;
    let valid = |target: usize| {
        target >= start && target < code.len() && code[target].height as usize == after
    };
    after <= CAP_VSTACK
        && (!matches!(ins.op, Op::Jump | Op::Branch(_)) || valid(ins.arg as usize))
        && (matches!(ins.op, Op::Jump | Op::Return) || valid(pc + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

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
