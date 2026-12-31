use super::*;
use crate::check::variants::OPTION;

pub(super) fn pad(inst: &mut Instance, used: usize, end: usize, n: Node) -> bool {
    if end > CAP_VSTACK {
        trap(inst, E_T_STACK, n);
        return false;
    }
    if used > end {
        trap(inst, E_T_INTERNAL, n);
        return false;
    }
    inst.vstack[used..end].fill(0);
    inst.v_n = end;
    true
}

pub(super) fn propagate(chk: &Chk, inst: &mut Instance, n: Node, i: usize) {
    let info = chk.einfo(chk.ty[n.e as usize]);
    let base = inst.v_n - info.size as usize;
    if inst.vstack[base] == (info.family == OPTION) as u64 {
        let size = chk.size_of(info.success) as usize;
        inst.vstack.copy_within(base + 1..base + 1 + size, base);
        inst.v_n = base + size;
        inst.c_n -= 1;
    } else {
        // Keep only the discriminant and the live error. The enclosing
        // function may have a completely different success layout.
        let size = chk.size_of(chk.res[i] as u16) as usize;
        let used = base + 1 + chk.size_of(info.error) as usize;
        if pad(inst, used, base + size, n) {
            unwind_return(inst, size, n);
        }
    }
}

pub(super) fn choose(mem: &Mem, chk: &Chk, inst: &mut Instance, n: Node, t: u16) -> u32 {
    let end = inst.v_n;
    inst.v_n -= chk.size_of(t) as usize;
    let subject = &inst.vstack[inst.v_n..end];
    let frame = &mut inst.frames[inst.frame_base as usize..inst.frame_top as usize];
    let mut arm = n.b;
    while arm != NODE_NIL {
        let a = mem.node(arm);
        let mut pat = a.b;
        while pat != NODE_NIL {
            if matches(mem, chk, subject, frame, pat) {
                return a.e;
            }
            pat = mem.node(pat).link;
        }
        arm = a.link;
    }
    NODE_NIL
}

fn matches(mem: &Mem, chk: &Chk, subject: &[u64], frame: &mut [u64], pat: u32) -> bool {
    let p = mem.node(pat);
    let at = p.e as usize;
    let t = chk.ty[pat as usize];
    let k = chk.res[pat as usize] as usize;
    match p.kind {
        N_PAT_WILD => true,
        N_PAT_BIND => {
            // Each arm owns disjoint slots, inaccessible on a failed test.
            let width = chk.size_of(t) as usize;
            frame[k..k + width].copy_from_slice(&subject[at..at + width]);
            true
        }
        N_PAT_ENUM => {
            if chk.vals[k] != subject[at] {
                return false;
            }
            let mut field = p.d;
            while field != NODE_NIL {
                if !matches(mem, chk, subject, frame, field) {
                    return false;
                }
                field = mem.node(field).link;
            }
            true
        }
        N_PAT_BOOL => p.x as u64 == subject[at],
        N_PAT_STR => k as u64 == subject[at],
        N_PAT_INT | N_PAT_CONST | N_PAT_BYTE => {
            chk.vals[k] == subject[at] && (!ty_is_128(t) || chk.vals[k + 1] == subject[at + 1])
        }
        _ => false,
    }
}

// Public entry points accept raw words. Check active values and canonical
// padding before making them accessible to a script. Internal calls already
// carry checked types and never use this path.
pub(super) fn valid_args(mem: &Mem, chk: &Chk, mut param: u32, mut args: &[u64]) -> bool {
    while param != NODE_NIL {
        let t = chk.ty[param as usize];
        let width = chk.size_of(t) as usize;
        if args.len() < width || !valid(mem, chk, t, &args[..width], 0) {
            return false;
        }
        args = &args[width..];
        param = mem.node(param).link;
    }
    args.is_empty()
}

fn valid(mem: &Mem, chk: &Chk, t: u16, mut value: &[u64], depth: u16) -> bool {
    if depth > crate::parse::PARSE_DEPTH_CAP {
        return false;
    }
    if value.is_empty() {
        return true;
    }
    let take = |field: u16, data: &mut &[u64]| {
        let width = chk.size_of(field) as usize;
        let (head, rest) = data.split_at(width);
        *data = rest;
        valid(mem, chk, field, head, depth + 1)
    };
    if ty_is_enum(t) {
        let tag = value[0];
        if tag >= chk.einfo(t).variant_n as u64 {
            return false;
        }
        value = &value[1..];
        let mut fields = crate::check::variants::fields(mem, chk, t, tag as u32);
        while let Some(field) = fields.next(mem, chk) {
            if !take(field, &mut value) {
                return false;
            }
        }
        return value.iter().all(|&v| v == 0);
    }
    if ty_is_arr(t) {
        let info = chk.ainfo(t);
        return (0..info.len).all(|_| take(info.elem, &mut value));
    }
    if ty_is_tuple(t) {
        let info = chk.tinfo(t);
        return info.elems[..info.count as usize]
            .iter()
            .all(|&e| take(e, &mut value));
    }
    if ty_is_struct(t) {
        let mut f = chk.sinfo(t).first_field;
        while f != NODE_NIL {
            if !take(chk.ty[f as usize], &mut value) {
                return false;
            }
            f = mem.node(f).link;
        }
        return true;
    }
    match t {
        TY_BOOL => value[0] <= 1,
        TY_STR => value[0] < chk.str_n as u64,
        TY_F32 => value[0] <= u32::MAX as u64,
        TY_F64 | TY_I128 | TY_U128 => true,
        _ => ty_is_int(t) && mask_to(value[0], t) == value[0],
    }
}
