"""Source projection for the fieldless, one-slot sr1i dialect.

The seed has no generic types, propagation, or variant fields. Keep these
out of the generated dialect programs without freezing a copy of the
compiler. Fail on missing anchors when the corresponding code changes.
"""
from pathlib import Path


def replace(source, start, end, text=""):
    left = source.index(start)
    right = source.index(end, left + len(start))
    return source[:left] + text + source[right:]


def read(name):
    s = (Path(__file__).resolve().parents[1] / "src" / name).read_text()
    if name == "lex.rs":
        s = s.replace("            b'?' => kind = T_QUESTION,\n", "")
    if name == "parse.rs":
        s = replace(s, "            let mut explicit = NODE_NIL;", "            if member == NODE_NIL {",
                    "            let member = expect_ident(mem, p, false);\n")
        s = s.replace("                n.d = explicit;\n", "").replace("            n.d = explicit;\n", "")
        # Reject payloads at parse time in the seed.
        s = replace(s, "        if !variants::fields", "        let vn = mem.push_node(v);", """
        if at(mem, p, T_LPAREN) {
            mem.diag(E_ENUM_PAYLOAD, vlo, cur(mem, p).pos, 0, 0);
            return NODE_NIL;
        }
""")
        s = replace(s, "        if at(mem, p, T_LT) { return variants::", "        return mem.push_node(n);")
        s = replace(s, "        if k == T_QUESTION {", "        if k == T_LPAREN {")
        s = replace(s, "        if at(mem, p, T_LPAREN) {\n            let mut n = nd(N_PAT_ENUM",
                    "        let mut n = nd(N_PAT_CONST")
        s = s.replace("return variants::pattern_fields(mem, p, n);", "return mem.push_node(n);")
    if name == "check.rs":
        s = replace(s, "    pub family: u16,", "    pub name_tok:")
        s = replace(s, "    family: 0,", "    name_tok:")
        s = s.replace("chk.enums[i].family == 0 && ", "")
        s = s.replace("/// Enum index by ident", """fn size_enum(_src: &str, _mem: &mut Mem, chk: &mut Chk, _host: &HostDef, k: usize) {
    chk.enums[k].size = 1;
    chk.enums[k].state = 2;
}

/// Enum index by ident""")
        s = replace(s, "        N_TY_NAME if n.b", "        N_TY_NAME =>")
        s = replace(s, "    if matches!(n.kind, N_CALL | N_ASSOC_CALL | N_PATHCONST)",
                    "        N_LIT_UNIT => TY_UNIT,", "    match n.kind {\n")
        s = replace(s, "            let payload = ty_is_enum(st)", "            let mut saw_wild")
        s = replace(s, "                if payload {\n                    scope_push", "                let mut pat = an.b;")
        s = replace(s, "                    if payload {\n                        variants::pattern", "                    pat = mem.node(pat).link;", """                    ck_pattern(src, mem, chk, pat, st, &mut saw_wild, &mut saw_true,
                               &mut saw_false, &mut seen_variants);
""")
        s = replace(s, "                if payload {\n                    scope_pop", "                let t = if t == TY_FLOATLIT")
        s = replace(s, "            if payload {\n                if mem.diag_n", "            let exhaustive = saw_wild")
        s = replace(s, "                chk.res[i] = store_int_lit(src, mem, chk, p.a, neg, st, p);",
                    "                return;", "                ndiag(mem, E_PATTERN_TYPE, p, st as u32, 0);\n")
    return s
