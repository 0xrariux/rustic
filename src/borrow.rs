//! A bounded loan pass over *resolved* functions. Frame slots identify bindings
//! even under shadowing. A call retains its arguments until all are evaluated.
//! This is deliberately conservative at dynamic projections and control joins.
use crate::ast::*;
use crate::check::*;
use crate::diag::*;
use crate::{CAP_LOCALS, FRAME_MAX};

const NONE: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Place {
    root: u32,
    start: u32,
    end: u32,
    indexed: bool,
    through: u32,
}

const STATIC: Place = Place {
    root: NONE,
    start: 0,
    end: 0,
    indexed: false,
    through: NONE,
};

impl Place {
    fn slot(root: u32) -> Self {
        Self {
            root,
            end: u32::MAX,
            ..STATIC
        }
    }

    fn overlaps(self, other: Self) -> bool {
        self.root != NONE
            && self.root == other.root
            && self.start < other.end
            && other.start < self.end
    }
}

#[derive(Clone, Copy)]
struct Loan {
    place: Place,
    owner: u32,
    until: u32,
    exclusive: bool,
    reserved: bool,
    at: u32,
}
const EMPTY: Loan = Loan {
    place: STATIC,
    owner: NONE,
    until: 0,
    exclusive: false,
    reserved: false,
    at: NONE,
};

fn borrowed(t: u16) -> bool {
    ty_is_ref(t) || ty_is_slice(t)
}

struct Pass<'a> {
    mem: &'a mut Mem,
    chk: &'a Chk,
    loans: [Loan; CAP_LOCALS],
    count: usize,
    last: [u32; FRAME_MAX as usize],
    declared: [u32; FRAME_MAX as usize],
    input: u32,
    returns_borrow: bool,
}

pub(crate) fn validate(mem: &mut Mem, chk: &Chk) {
    let mut pass = Pass {
        mem,
        chk,
        loans: [EMPTY; CAP_LOCALS],
        count: 0,
        last: [0; FRAME_MAX as usize],
        declared: [0; FRAME_MAX as usize],
        input: NONE,
        returns_borrow: false,
    };
    let mut first = 0;
    for f in &chk.fns[..chk.fn_n] {
        let n = pass.mem.node(f.node);
        pass.returns_borrow = borrowed(f.ret);
        pass.input = NONE;
        let mut p = f.first_param;
        while p != NODE_NIL {
            let t = pass.ty(p);
            if borrowed(t) || t == TY_STR {
                if pass.returns_borrow && pass.input != NONE {
                    pass.error(n, E_REF_ESCAPES);
                    return;
                }
                pass.input = pass.res(p);
            }
            p = pass.mem.node(p).link;
        }
        if ty_is_ref(f.ret) && pass.input == NONE {
            pass.error(n, E_REF_ESCAPES);
            return;
        }
        // The parser appends a function after its children, in item order.
        pass.last.fill(0);
        pass.declared.fill(0);
        for i in first..f.node {
            let m = pass.mem.node(i);
            if m.kind == N_LET && pass.res(i) < FRAME_MAX {
                pass.declared[pass.res(i) as usize] = m.lo;
            }
            if m.kind == N_NAME && borrowed(pass.ty(i)) {
                let slot = pass.res(i) as usize;
                if slot < pass.last.len() {
                    pass.last[slot] = pass.last[slot].max(m.hi);
                }
            }
        }
        first = f.node + 1;
        let result = pass.expr(n.e);
        pass.check_return(n, result);
        if pass.mem.diag_n != 0 {
            return;
        }
    }
}

impl Pass<'_> {
    fn ty(&self, i: u32) -> u16 {
        self.chk.ty[i as usize]
    }
    fn res(&self, i: u32) -> u32 {
        self.chk.res[i as usize]
    }
    fn error(&mut self, n: Node, code: u16) {
        self.mem.diag(code, n.lo, n.hi, 0, 0);
    }
    fn check_return(&mut self, n: Node, p: Place) {
        if self.returns_borrow && p.root != NONE && p.root != self.input {
            self.error(n, E_REF_ESCAPES);
        }
    }

    fn mutable(&self, t: u16) -> bool {
        (ty_is_ref(t) && self.chk.rinfo(t).mutable != 0)
            || (ty_is_slice(t) && self.chk.slinfo(t).mutable != 0)
    }

    fn access(&mut self, p: Place, write: bool, n: Node) {
        for j in 0..self.count {
            let l = self.loans[j];
            if n.lo >= l.until || (!write && (!l.exclusive || l.reserved)) || !p.overlaps(l.place) {
                continue;
            }
            // Access through a reborrow is authorised by its ancestors.
            let mut k = p.through;
            while k != NONE && k as usize > j {
                k = self.loans[k as usize].place.through;
            }
            if k != j as u32 {
                let at = self.mem.node(l.at);
                self.mem.diag(E_BORROW_CONFLICT, n.lo, n.hi, at.lo, at.hi);
                return;
            }
        }
    }

    fn retain(&mut self, p: Place, id: u32, owner: u32, exclusive: bool, reserved: bool) {
        if self.mem.diag_n != 0 || (p.root == NONE && owner == NONE) {
            return;
        }
        let n = self.mem.node(id);
        self.access(p, exclusive, n);
        if self.count == CAP_LOCALS {
            self.error(n, E_TOO_MANY_ITEMS);
            return;
        }
        let until = if owner == NONE {
            NONE
        } else {
            self.last[owner as usize]
        };
        self.loans[self.count] = Loan {
            place: p,
            owner,
            until,
            exclusive,
            reserved,
            at: id,
        };
        self.count += 1;
    }

    // Visit index expressions once. Rust treats the entire indexed container
    // as one loan, even for two different literal indices.
    fn place(&mut self, id: u32) -> Place {
        let n = self.mem.node(id);
        match n.kind {
            N_NAME if self.res(id) & RES_CONST == 0 => {
                let slot = self.res(id);
                if borrowed(self.ty(id)) {
                    for j in (0..self.count).rev() {
                        if self.loans[j].owner == slot {
                            return Place {
                                through: j as u32,
                                ..self.loans[j].place
                            };
                        }
                    }
                }
                Place::slot(slot)
            }
            N_DEREF => self.expr(n.e),
            N_DOT | N_INDEX | N_SLICE => {
                let mut p = self.place(n.d);
                if n.kind == N_DOT {
                    if !p.indexed {
                        p.start = p.start.saturating_add(self.res(id) & RES_OFF_MASK);
                        p.end = p.start.saturating_add(self.chk.size_of(self.ty(id)).max(1));
                    }
                } else {
                    if n.kind == N_INDEX {
                        self.expr(n.e);
                    } else {
                        self.expr(n.b);
                        self.expr(n.c);
                    }
                    p.indexed = true;
                }
                p
            }
            N_NAME | N_LIT_BSTR => STATIC,
            _ => self.expr(id),
        }
    }

    fn call(&mut self, id: u32, n: Node) -> Place {
        let base = self.count;
        let mut source = STATIC;
        let mut arg = n.b;
        if n.kind == N_METHOD {
            let fi = (self.res(id) & RES_MFN_MASK) as usize;
            if fi < self.chk.fn_n {
                let recv = self.ty(self.chk.fns[fi].first_param);
                if borrowed(recv) {
                    source = self.place(n.d);
                    // An implicit mutable receiver permits reads during argument
                    // evaluation, but not a second live borrow at activation.
                    let exclusive = self.mutable(recv);
                    self.retain(source, n.d, NONE, exclusive, exclusive);
                } else {
                    self.expr(n.d);
                }
            } else {
                self.expr(n.d);
            }
        }
        while arg != NODE_NIL {
            let a = self.mem.node(arg);
            let p = self.expr(arg);
            if borrowed(self.ty(arg)) && p.root != NONE {
                source = p;
                let exclusive =
                    self.mutable(self.ty(arg)) || (a.kind == N_REFOF && a.x & FLAG_MUT != 0);
                self.retain(p, arg, NONE, exclusive, exclusive && a.kind == N_NAME);
            }
            arg = a.link;
        }
        if self.mem.diag_n != 0 {
            self.count = base;
            return STATIC;
        }
        for k in base..self.count {
            if !self.loans[k].reserved {
                continue;
            }
            for j in k + 1..self.count {
                if self.loans[k].place.overlaps(self.loans[j].place) {
                    self.error(self.mem.node(self.loans[j].at), E_BORROW_CONFLICT);
                    break;
                }
            }
        }
        self.count = base;
        if borrowed(self.ty(id)) {
            source
        } else {
            STATIC
        }
    }

    fn expr(&mut self, id: u32) -> Place {
        if id == NODE_NIL || self.mem.diag_n != 0 {
            return STATIC;
        }
        let n = self.mem.node(id);
        match n.kind {
            N_NAME | N_DOT | N_INDEX | N_DEREF => {
                let p = self.place(id);
                if borrowed(self.ty(id)) {
                    return p;
                }
                self.access(p, false, n);
            }
            N_REFOF => {
                let p = self.place(n.e);
                self.access(p, n.x & FLAG_MUT != 0, n);
                return p;
            }
            N_CALL | N_METHOD | N_ASSOC_CALL => return self.call(id, n),
            N_LET => {
                let p = self.expr(n.e);
                if borrowed(self.ty(id)) {
                    self.retain(p, n.e, self.res(id), self.mutable(self.ty(id)), false);
                }
            }
            N_ASSIGN => {
                self.expr(n.e);
                if borrowed(self.ty(n.d)) {
                    self.error(n, E_BORROW_UNSUPPORTED);
                }
                let p = self.place(n.d);
                self.access(p, true, self.mem.node(n.d));
            }
            N_BLOCK => {
                let base = self.count;
                self.list(n.b);
                let mut p = self.expr(n.e);
                if p.root < FRAME_MAX && self.declared[p.root as usize] >= n.lo {
                    self.error(n, E_REF_ESCAPES);
                }
                while p.through != NONE && p.through as usize >= base {
                    p.through = self.loans[p.through as usize].place.through;
                }
                self.count = base;
                return p;
            }
            N_RETURN => {
                let p = self.expr(n.e);
                self.check_return(n, p);
            }
            N_IF => {
                self.expr(n.d);
                let a = self.expr(n.e);
                let b = self.expr(n.b);
                if borrowed(self.ty(id)) {
                    if a.root != NONE
                        && b.root != NONE
                        && (a.root != b.root || a.start != b.start || a.end != b.end)
                    {
                        self.error(n, E_BORROW_UNSUPPORTED);
                    }
                    return if a.root == NONE { b } else { a };
                }
            }
            N_LOOP | N_WHILE | N_FOR => {
                for loan in &mut self.loans[..self.count] {
                    if loan.until > n.lo {
                        loan.until = loan.until.max(n.hi);
                    }
                }
                if n.kind == N_FOR {
                    self.expr(n.b);
                    self.expr(n.c);
                } else if n.kind == N_WHILE {
                    self.expr(n.d);
                }
                self.expr(n.e);
            }
            N_MATCH => {
                self.expr(n.d);
                self.list(n.b);
                if borrowed(self.ty(id)) {
                    self.error(n, E_BORROW_UNSUPPORTED);
                }
            }
            N_BINARY => {
                let base = self.count;
                if self.res(id) == RES_BIN_BORROW {
                    let p = self.place(n.d);
                    self.retain(p, n.d, NONE, false, false);
                } else {
                    self.expr(n.d);
                }
                self.expr(n.e);
                self.count = base;
            }
            N_UNARY | N_EXPR_STMT | N_ARM | N_TRY => {
                self.expr(n.e);
            }
            N_FIELD_INIT if n.e == NODE_NIL => {
                self.access(Place::slot(self.res(id) >> 16), false, n)
            }
            N_FIELD_INIT => {
                self.expr(n.e);
            }
            N_CAST | N_ARRAY_REPEAT => {
                self.expr(n.d);
            }
            N_ASSERT => {
                self.expr(n.c);
            }
            N_STRUCT_LIT | N_ARRAY_LIT | N_TUPLE | N_CTOR => self.list(n.b),
            _ => {}
        }
        STATIC
    }

    fn list(&mut self, mut id: u32) {
        while id != NODE_NIL {
            self.expr(id);
            id = self.mem.node(id).link;
        }
    }
}
