use super::*;

// A type argument list can share its closer with a following '>' or '='.
// Consume just one byte in this context. Ordinary shift tokens stay intact.
fn close_type(mem: &mut Mem, p: &mut P) -> bool {
    let kind = match tk(mem, p) {
        T_SHR => T_GT,
        T_GE => T_EQ,
        T_SHREQ => T_GE,
        _ => return expect(mem, p, T_GT),
    };
    let token = &mut mem.toks[p.i as usize];
    token.kind = kind;
    token.pos += 1;
    token.len -= 1;
    true
}

pub(super) fn type_args(src: &str, mem: &mut Mem, p: &mut P, mut node: Node) -> u32 {
    bump(p);
    let mut last = NODE_NIL;
    node.c = 0;
    loop {
        let field = p_type(src, mem, p);
        if field == NODE_NIL {
            return NODE_NIL;
        }
        chain_push(mem, &mut node.b, &mut last, &mut node.c, field);
        if !accept(mem, p, T_COMMA) || matches!(tk(mem, p), T_GT | T_GE | T_SHR | T_SHREQ) {
            break;
        }
    }
    if !close_type(mem, p) {
        return NODE_NIL;
    }
    node.hi = cur(mem, p).pos;
    mem.push_node(node)
}

pub(super) fn fields(src: &str, mem: &mut Mem, p: &mut P, v: &mut Node) -> bool {
    v.c = 0;
    if at(mem, p, T_LBRACE) {
        mem.diag(E_ENUM_PAYLOAD, v.lo, cur(mem, p).pos + 1, 0, 0);
        return false;
    }
    if !accept(mem, p, T_LPAREN) {
        return true;
    }
    let mut last = NODE_NIL;
    loop {
        let field = p_type(src, mem, p);
        if field == NODE_NIL {
            return false;
        }
        chain_push(mem, &mut v.e, &mut last, &mut v.c, field);
        if !accept(mem, p, T_COMMA) || at(mem, p, T_RPAREN) {
            break;
        }
    }
    v.hi = cur(mem, p).pos + 1;
    expect(mem, p, T_RPAREN)
}

pub(super) fn pattern_fields(mem: &mut Mem, p: &mut P, mut n: Node) -> u32 {
    if !accept(mem, p, T_LPAREN) {
        return mem.push_node(n);
    }
    if !enter(mem, p) {
        return NODE_NIL;
    }
    n.x = 1;
    n.c = 0;
    let mut last = NODE_NIL;
    while !at(mem, p, T_RPAREN) {
        let sub = p_pattern(mem, p);
        if sub == NODE_NIL {
            return NODE_NIL;
        }
        chain_push(mem, &mut n.d, &mut last, &mut n.c, sub);
        if !accept(mem, p, T_COMMA) {
            break;
        }
    }
    leave(p);
    if !expect(mem, p, T_RPAREN) {
        return NODE_NIL;
    }
    n.hi = prev_end(mem, p);
    mem.push_node(n)
}
