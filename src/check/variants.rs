//! Nominal sum types. The tag is followed by enough slots for the longest
//! variant. Payloads own their data, so no provenance can cross this boundary.
use super::*;

pub const OPTION: u16 = 1;
pub const RESULT: u16 = 2;

fn family(src: &str, mem: &Mem, name: u32) -> u16 {
    match tok_bytes(src, mem.tok(name)) {
        b"Option" => OPTION,
        b"Result" => RESULT,
        _ => 0,
    }
}

fn builtin(src: &str, mem: &Mem, name: u32) -> Option<(u16, u32)> {
    match tok_bytes(src, mem.tok(name)) {
        b"None" => Some((OPTION, 0)),
        b"Some" => Some((OPTION, 1)),
        b"Ok" => Some((RESULT, 0)),
        b"Err" => Some((RESULT, 1)),
        _ => None,
    }
}

// Arrays and tuples may contain string handles in the ordinary dialect.
// They are not owned variant fields, even behind another aggregate.
fn contains_str(mem: &Mem, chk: &Chk, t: u16, work: &mut usize) -> bool {
    if *work == 0 {
        return true;
    }
    *work -= 1;
    if ty_is_arr(t) {
        return contains_str(mem, chk, chk.ainfo(t).elem, work);
    }
    if ty_is_tuple(t) {
        let info = chk.tinfo(t);
        return info.elems[..info.count as usize]
            .iter()
            .any(|&item| contains_str(mem, chk, item, work));
    }
    if ty_is_struct(t) {
        let mut f = chk.sinfo(t).first_field;
        while f != NODE_NIL {
            if contains_str(mem, chk, chk.ty[f as usize], work) {
                return true;
            }
            f = mem.node(f).link;
        }
    }
    t == TY_STR
}

fn owned(src: &str, mem: &mut Mem, chk: &mut Chk, host: &HostDef, t: u16, n: Node) -> bool {
    if ty_is_struct(t) {
        size_struct(src, mem, chk, host, (t - TY_STRUCT0) as usize);
    }
    if mem.diag_n != 0 {
        return false;
    }
    let mut budget = CAP_NODES;
    if ty_is_ref(t) || ty_is_slice(t) || contains_str(mem, chk, t, &mut budget) {
        ndiag(mem, E_ENUM_PAYLOAD, n, 0, 0);
        return false;
    }
    if matches!(t, TY_NEVER | TY_ERR) {
        ndiag(mem, E_INFER_VARIANT, n, 0, 0);
        return false;
    }
    true
}

pub(super) fn size_enum(src: &str, mem: &mut Mem, chk: &mut Chk, host: &HostDef, k: usize) {
    let info = chk.enums[k];
    if info.state == 2 {
        return;
    }
    if info.state == 1 {
        ndiag(mem, E_RECURSIVE_STRUCT, mem.node(info.first_variant), 0, 0);
        return;
    }
    chk.enums[k].state = 1;
    let mut width = 1;
    let mut v = info.first_variant;
    while v != NODE_NIL {
        let n = mem.node(v);
        let mut size = 1u32;
        let mut field = n.e;
        while field != NODE_NIL {
            chk.enums[k].payload = true;
            let t = ty_of(src, mem, chk, host, field);
            if owned(src, mem, chk, host, t, mem.node(field)) {
                size = size.saturating_add(chk.size_of(t));
            }
            field = mem.node(field).link;
        }
        if size > FRAME_MAX {
            ndiag(mem, E_FRAME_TOO_BIG, n, 0, 0);
            size = 1
        }
        width = width.max(size);
        v = n.link;
    }
    chk.enums[k].size = width;
    chk.enums[k].state = 2;
}

fn intern(mem: &mut Mem, chk: &mut Chk, n: Node, kind: u16, ok: u16, err: u16) -> u16 {
    if ok == TY_ERR || (kind == RESULT && err == TY_ERR) {
        return TY_ERR;
    }
    for (i, e) in chk.enums[..chk.enum_n].iter().enumerate() {
        if e.family == kind && e.success == ok && e.error == err {
            return TY_ENUM0 + i as u16;
        }
    }
    if chk.enum_n == CAP_ENUMS {
        ndiag(mem, E_TOO_MANY_ITEMS, n, 0, 0);
        return TY_ERR;
    }
    let size = 1u32.saturating_add(chk.size_of(ok).max(chk.size_of(err)));
    if size > FRAME_MAX {
        ndiag(mem, E_FRAME_TOO_BIG, n, 0, 0);
        return TY_ERR;
    }
    let id = chk.enum_n;
    chk.enums[id] = EInfo {
        family: kind,
        success: ok,
        error: err,
        payload: true,
        variant_n: 2,
        state: 2,
        size,
        ..EINFO_NONE
    };
    chk.enum_n += 1;
    TY_ENUM0 + id as u16
}

pub(super) fn generic(src: &str, mem: &mut Mem, chk: &mut Chk, host: &HostDef, n: Node) -> u16 {
    let kind = family(src, mem, n.a);
    type_args(src, mem, chk, host, n, kind)
}

fn type_args(src: &str, mem: &mut Mem, chk: &mut Chk, host: &HostDef, n: Node, kind: u16) -> u16 {
    if kind == 0 {
        ndiag(mem, E_UNKNOWN_TYPE, n, 0, 0);
        return TY_ERR;
    }
    let count = if kind == OPTION { 1 } else { 2 };
    if n.c != count {
        ndiag(mem, E_ARG_COUNT, n, count, n.c);
        return TY_ERR;
    }
    let ok = ty_of(src, mem, chk, host, n.b);
    if !owned(src, mem, chk, host, ok, n) {
        return TY_ERR;
    }
    let err = if kind == RESULT {
        let second = mem.node(n.b).link;
        let e = ty_of(src, mem, chk, host, second);
        if !owned(src, mem, chk, host, e, n) {
            return TY_ERR;
        }
        e
    } else {
        TY_UNIT
    };
    intern(mem, chk, n, kind, ok, err)
}

// A cursor keeps field traversal independent of the number of fields.
// Built-ins have at most one field and need no synthetic syntax nodes.
pub(crate) struct Fields {
    first: u32,
    single: Option<u16>,
    pub count: u32,
}
impl Fields {
    pub(crate) fn next(&mut self, mem: &Mem, chk: &Chk) -> Option<u16> {
        if self.first == NODE_NIL {
            return self.single.take();
        }
        let i = self.first as usize;
        self.first = mem.nodes[i].link;
        Some(chk.ty[i])
    }
}
pub(crate) fn fields(mem: &Mem, chk: &Chk, t: u16, tag: u32) -> Fields {
    let e = chk.einfo(t);
    if e.family != 0 {
        let single = match (e.family, tag) {
            (OPTION, 0) => None,
            (RESULT, 1) => Some(e.error),
            _ => Some(e.success),
        };
        Fields {
            first: NODE_NIL,
            single,
            count: single.is_some() as u32,
        }
    } else {
        let mut v = e.first_variant;
        for _ in 0..tag {
            v = mem.node(v).link;
        }
        let n = mem.node(v);
        Fields {
            first: n.e,
            single: None,
            count: n.c,
        }
    }
}

pub(super) fn constructor(
    src: &str,
    mem: &mut Mem,
    chk: &mut Chk,
    host: &HostDef,
    id: u32,
    expected: u16,
) -> Option<u16> {
    let n = mem.node(id);
    let (parent, name, args, arity, call) = match n.kind {
        N_ASSOC_CALL => (n.a, n.e, n.b, n.c, true),
        N_PATHCONST => (n.a, n.b, NODE_NIL, 0, false),
        N_CALL => (NODE_NIL, n.a, n.b, n.c, true),
        N_NAME => (NODE_NIL, n.a, NODE_NIL, 0, false),
        _ => return None,
    };
    let mut inferred = false;
    let user = if parent == NODE_NIL {
        u16::MAX
    } else {
        find_enum(src, mem, chk, parent)
    };
    let (t, tag) = if matches!(n.kind, N_PATHCONST | N_ASSOC_CALL) && n.d != NODE_NIL {
        // Option::<T>::Some and Some::<T> both supply the whole instance.
        let Some((kind, tag)) = builtin(src, mem, name) else {
            ndiag(mem, E_UNKNOWN_VARIANT, n, 0, 0);
            return Some(TY_ERR);
        };
        if user != u16::MAX || (parent != name && family(src, mem, parent) != kind) {
            ndiag(mem, E_UNKNOWN_TYPE, n, 0, 0);
            return Some(TY_ERR);
        }
        let t = type_args(src, mem, chk, host, mem.node(n.d), kind);
        chk.ty[n.d as usize] = t;
        (t, tag)
    } else if user != u16::MAX {
        let t = TY_ENUM0 + user;
        if !chk.einfo(t).payload && !call {
            return None;
        }
        let tag = variant_tag(src, mem, chk, t, name);
        if tag == u32::MAX {
            ndiag(mem, E_UNKNOWN_VARIANT, n, 0, 0);
            return Some(TY_ERR);
        }
        (t, tag)
    } else {
        let (kind, tag) = builtin(src, mem, name)?;
        if parent != NODE_NIL && family(src, mem, parent) != kind {
            ndiag(mem, E_UNKNOWN_VARIANT, n, 0, 0);
            return Some(TY_ERR);
        }
        let required = u32::from(kind == RESULT || tag == 1);
        if required != arity {
            ndiag(mem, E_ARG_COUNT, n, required, arity);
            return Some(TY_ERR);
        }
        let expected = exp_ty(expected);
        let t = if ty_is_enum(expected) && chk.einfo(expected).family == kind {
            expected
        } else if expected != TY_ANY && expected != TY_ERR {
            ndiag(mem, E_TYPE_MISMATCH, n, expected as u32, TY_ERR as u32);
            return Some(TY_ERR);
        } else if kind == OPTION && tag == 1 && call && arity == 1 {
            let item = ck_expr(src, mem, chk, host, args, TY_ANY);
            let item = concrete(src, mem, chk, args, item);
            if !owned(src, mem, chk, host, item, n) {
                return Some(TY_ERR);
            }
            inferred = true;
            intern(mem, chk, n, kind, item, TY_UNIT)
        } else {
            ndiag(mem, E_INFER_VARIANT, n, 0, 0);
            return Some(TY_ERR);
        };
        (t, tag)
    };
    if t == TY_ERR {
        return Some(t);
    }
    if chk.in_const {
        ndiag(mem, E_NOT_CONST, n, 0, 0);
        return Some(TY_ERR);
    }
    let mut fs = fields(mem, chk, t, tag);
    if fs.count != arity || call != (fs.count != 0) {
        ndiag(mem, E_ARG_COUNT, n, fs.count, arity);
        return Some(TY_ERR);
    }
    let mut arg = args;
    while let Some(want) = fs.next(mem, chk) {
        if !inferred {
            ck_ex(src, mem, chk, host, arg, want);
        }
        arg = mem.node(arg).link;
    }
    // Normalize all spellings before the loan pass and both backends.
    let slot = id as usize;
    mem.nodes[slot].kind = N_CTOR;
    mem.nodes[slot].b = args;
    mem.nodes[slot].c = arity;
    chk.res[slot] = tag;
    Some(t)
}

pub(super) fn propagation(
    src: &str,
    mem: &mut Mem,
    chk: &mut Chk,
    host: &HostDef,
    id: u32,
    expected: u16,
) -> u16 {
    let n = mem.node(id);
    let ret = chk.ret_ty;
    if !ty_is_enum(ret) || chk.einfo(ret).family == 0 {
        ndiag(mem, E_TRY_TYPE, n, 0, 0);
        return TY_ERR;
    }
    let outer = chk.einfo(ret);
    let inner = mem.node(n.e);
    let mut hint = TY_ANY;
    if matches!(inner.kind, N_NAME | N_CALL | N_ASSOC_CALL | N_PATHCONST) {
        let name = match inner.kind {
            N_ASSOC_CALL => inner.e,
            N_PATHCONST => inner.b,
            _ => inner.a,
        };
        let success = exp_ty(expected);
        if builtin(src, mem, name).is_some()
            && success != TY_ANY
            && success != TY_ERR
            && owned(src, mem, chk, host, success, n)
        {
            hint = intern(mem, chk, n, outer.family, success, outer.error);
        }
    }
    let input = ck_expr(src, mem, chk, host, n.e, hint);
    if input == TY_ERR {
        return TY_ERR;
    }
    if !ty_is_enum(input) || chk.einfo(input).family != outer.family {
        ndiag(mem, E_TRY_TYPE, n, 0, 0);
        return TY_ERR;
    }
    let from = chk.einfo(input);
    if from.error != outer.error {
        ndiag(mem, E_TRY_ERROR, n, outer.error as u32, from.error as u32);
        return TY_ERR;
    }
    chk.res[id as usize] = ret as u32;
    from.success
}

// Pattern nodes retain their type and absolute offset in the scrutinee.
// res is the tag's constant index, a literal's index, or a binding's slot.
pub(super) fn pattern(
    src: &str,
    mem: &mut Mem,
    chk: &mut Chk,
    pat: u32,
    t: u16,
    offset: u32,
    alternatives: bool,
) {
    let i = pat as usize;
    let p = mem.node(pat);
    chk.ty[i] = t;
    mem.nodes[i].e = offset;
    if p.kind == N_PAT_WILD {
        return;
    }
    let name = if p.kind == N_PAT_ENUM { p.b } else { p.a };
    if p.kind == N_PAT_CONST
        && builtin(src, mem, name).is_none()
        && const_find(src, mem, chk, name) == usize::MAX
    {
        if alternatives {
            ndiag(mem, E_PATTERN_FORM, p, 0, 0);
            return;
        }
        let mut j = chk.local_n;
        while j > 0 && chk.locals[j - 1].depth == chk.depth {
            j -= 1;
            if tok_eq(src, mem, chk.locals[j].name_tok, name) {
                ndiag(mem, E_DUP_NAME, p, 0, 0);
                return;
            }
        }
        chk.res[i] = local_add(src, mem, chk, name, t, 0, p);
        mem.nodes[i].kind = N_PAT_BIND;
        return;
    }
    if !ty_is_enum(t) {
        if matches!(p.kind, N_PAT_ENUM | N_PAT_CONST) && builtin(src, mem, name).is_some() {
            ndiag(mem, E_PATTERN_TYPE, p, t as u32, 0);
            return;
        }
        ck_pattern(
            src, mem, chk, pat, t, &mut false, &mut false, &mut false, &mut 0,
        );
        return;
    }
    let e = chk.einfo(t);
    let tag = if e.family == 0 {
        if p.kind != N_PAT_ENUM
            || p.a == NODE_NIL
            || find_enum(src, mem, chk, p.a) != (t - TY_ENUM0)
        {
            ndiag(mem, E_PATTERN_TYPE, p, t as u32, 0);
            return;
        }
        variant_tag(src, mem, chk, t, name)
    } else if matches!(p.kind, N_PAT_ENUM | N_PAT_CONST) {
        let Some((kind, tag)) = builtin(src, mem, name) else {
            ndiag(mem, E_UNKNOWN_VARIANT, p, 0, 0);
            return;
        };
        if e.family != kind
            || (p.kind == N_PAT_ENUM && p.a != NODE_NIL && family(src, mem, p.a) != kind)
        {
            ndiag(mem, E_PATTERN_TYPE, p, t as u32, 0);
            return;
        }
        tag
    } else {
        ndiag(mem, E_PATTERN_TYPE, p, t as u32, 0);
        return;
    };
    if tag >= e.variant_n {
        ndiag(mem, E_UNKNOWN_VARIANT, p, 0, 0);
        return;
    }
    let mut fs = fields(mem, chk, t, tag);
    let supplied = if p.x == 0 { 0 } else { p.c };
    if supplied != fs.count || (p.x == 1) != (fs.count != 0) {
        ndiag(mem, E_ARG_COUNT, p, fs.count, supplied);
        return;
    }
    mem.nodes[i].kind = N_PAT_ENUM;
    chk.res[i] = push_val(mem, chk, tag as u64, p);
    let mut child = p.d;
    let mut off = offset + 1;
    while let Some(ft) = fs.next(mem, chk) {
        pattern(src, mem, chk, child, ft, off, alternatives);
        off += chk.size_of(ft);
        child = mem.node(child).link;
    }
}

fn total(n: Node) -> bool {
    matches!(n.kind, N_PAT_WILD | N_PAT_BIND)
}

// For a unary variant, partition its patterns again on the inner tag.
// Products require one arm with unrestricted fields. Never count a
// literal as covering a complete variant. Limit work on large matrices.
pub(super) fn exhaustive(mem: &mut Mem, chk: &Chk, m: Node, t: u16) -> bool {
    let mut path = [0u32; crate::parse::PARSE_DEPTH_CAP as usize];
    let mut work = CAP_NODES * 16;
    match covered(mem, chk, m, t, &mut path, 0, &mut work) {
        Some(ok) => ok,
        None => {
            ndiag(mem, E_PATTERN_FORM, m, 0, 0);
            false
        }
    }
}
fn covered(
    mem: &Mem,
    chk: &Chk,
    m: Node,
    t: u16,
    path: &mut [u32],
    depth: usize,
    work: &mut usize,
) -> Option<bool> {
    let mut seen = 0u64;
    let mut partial = 0u64;
    let mut products = 0u64;
    let mut arm = m.b;
    while arm != NODE_NIL {
        let mut root = mem.node(arm).b;
        while root != NODE_NIL {
            *work = work.checked_sub(1 + depth)?;
            let mut id = root;
            for &tag in &path[..depth] {
                let p = mem.node(id);
                if total(p) {
                    return Some(true);
                }
                if p.kind != N_PAT_ENUM || chk.vals[chk.res[id as usize] as usize] != tag as u64 {
                    id = NODE_NIL;
                    break;
                }
                id = p.d;
            }
            if id != NODE_NIL {
                let p = mem.node(id);
                if total(p) {
                    return Some(true);
                }
                if p.kind == N_PAT_BOOL {
                    seen |= 1 << p.x
                }
                if p.kind == N_PAT_ENUM {
                    let tag = chk.vals[chk.res[id as usize] as usize];
                    if tag < 64 {
                        let mut field = p.d;
                        while field != NODE_NIL && total(mem.node(field)) {
                            field = mem.node(field).link
                        }
                        if field == NODE_NIL {
                            seen |= 1 << tag
                        } else if p.c == 1 {
                            partial |= 1 << tag
                        } else {
                            products |= 1 << tag
                        }
                    }
                }
            }
            root = mem.node(root).link;
        }
        arm = mem.node(arm).link;
    }
    if !ty_is_enum(t) {
        return Some(t == TY_BOOL && seen == 3);
    }
    let count = chk.einfo(t).variant_n;
    if count > 64 {
        return None;
    }
    for tag in 0..count {
        if seen & (1 << tag) != 0 {
            continue;
        }
        if products & (1 << tag) != 0 {
            return None;
        }
        if partial & (1 << tag) == 0 {
            return Some(false);
        }
        let inner = fields(mem, chk, t, tag).next(mem, chk)?;
        *path.get_mut(depth)? = tag;
        if !covered(mem, chk, m, inner, path, depth + 1, work)? {
            return Some(false);
        }
    }
    Some(true)
}
