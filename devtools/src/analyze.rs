use crate::Options;
use rustic_auto::tooling;
use rustic_script::{ast::tok_text, check::*, diag::*, *};
use serde_json::{json, Value};

fn point(src: &str, byte: usize) -> Value {
    let before = &src[..byte];
    json!({"byte":byte,"line":before.bytes().filter(|b|*b==10).count(),"character":before.rsplit('\n').next().unwrap_or("").encode_utf16().count()})
}
fn issue(
    o: &Options,
    src: &str,
    span: Span,
    code: &str,
    message: &str,
    detail: &str,
    hint: Option<&str>,
) -> Value {
    let mut lo = (span.lo as usize).min(src.len());
    while !src.is_char_boundary(lo) {
        lo -= 1
    }
    let mut hi = (span.hi as usize)
        .min(src.len())
        .max((lo + 1).min(src.len()));
    while !src.is_char_boundary(hi) {
        hi += 1
    }
    json!({"code":code,"level":"error","file":o.path,"range":{"start":point(src,lo),"end":point(src,hi)},"message":message,"explanation":detail,"suggestion":hint})
}
pub struct Analysis {
    pub diagnostics: Vec<Value>,
    pub missing: bool,
    pub memory: Box<Mem>,
}

pub fn analyze(o: &Options, s: &str) -> Analysis {
    let mut mem = Box::new(MEM_INIT);
    let mut chk = Box::new(CHK_INIT);
    let api = if o.inspect() {
        tooling::inspection_api()
    } else if o.build() {
        tooling::build_api()
    } else {
        tooling::api(o.big())
    };
    let mut diagnostics = Vec::new();
    let mut missing = false;
    if o.vm && !o.supports_vm() {
        missing = true;
        diagnostics.push(issue(
            o,
            s,
            SPAN_NONE,
            "D1001",
            "Bytecode unavailable in this profile",
            "The default interpreter is AST.",
            Some("Select a profile built with bytecode or explicitly request ast."),
        ));
    }
    if !check_source(s, &mut mem, &mut chk, api) {
        for &d in &mem.diags[..mem.diag_n] {
            let part = s.get(d.span.lo as usize..).unwrap_or_default();
            let id = part
                .split(|c: char| !(c == '_' || c.is_ascii_alphanumeric()))
                .next()
                .unwrap_or("");
            if !o.inspect()
                && matches!(d.code, E_UNKNOWN_FN | E_UNDEFINED)
                && tooling::inspection_api().fns[tooling::api(true).fns.len()..]
                    .iter()
                    .any(|f| f.name == id)
            {
                missing = true;
                diagnostics.push(issue(o,s,d.span,"D1007",&format!("{id} requires inspection"),"This operation is unavailable on the installed 0.2.0 host.",Some("Choose --profile inspection and a compatible candidate. Preview does not grant file or repository access.")));
                continue;
            }
            if !o.build()
                && matches!(d.code, E_UNKNOWN_FN | E_UNDEFINED)
                && tooling::build_api().fns[tooling::api(true).fns.len()..]
                    .iter()
                    .any(|f| f.name == id)
            {
                missing = true;
                diagnostics.push(issue(o,s,d.span,"D1006",&format!("{id} requires macos-build"),
                    "The stable rustic-auto 0.2.0 host lacks this operation.",
                    Some("Check with --profile macos-build. Use a separate candidate for preview and trusted builds.")));
                continue;
            }
            if !o.big()
                && matches!(d.code, E_UNKNOWN_FN | E_UNKNOWN_TYPE | E_UNDEFINED)
                && (id == "Big"
                    || tooling::api(true).fns[api.fns.len()..]
                        .iter()
                        .any(|f| f.name == id))
            {
                missing = true;
                diagnostics.push(issue(
                    o,
                    s,
                    d.span,
                    "D1002",
                    &format!("{id} requires BigInt"),
                    "This profile omits the optional integer operations.",
                    Some("Use a host built with bigint and select a matching profile."),
                ));
                continue;
            }
            let msg = tooling::message(s, &mem, &chk, api, d);
            let (detail, hint) = match d.code {
                E_UNKNOWN_FN => (
                    "No script or host function matches this call.",
                    Some("Check the spelling and the selected host API."),
                ),
                E_TYPE_MISMATCH => (
                    "The value must match the declared type.",
                    if msg.contains("expected `Text`, found `&str`") {
                        Some("Wrap the string literal in text(...).")
                    } else {
                        None
                    },
                ),
                E_ARG_COUNT => (
                    "Check the number of arguments in the function signature.",
                    None,
                ),
                E_UNDEFINED => (
                    "This name is not in scope.",
                    Some("Declare the value before using it."),
                ),
                E_EXPECTED_TOKEN => ("The parser could not continue at this token.", None),
                E_TOO_MANY_TOKENS | E_TOO_MANY_NODES | E_TOO_DEEP | E_FRAME_TOO_BIG => (
                    "The source exceeds a fixed compiler limit.",
                    Some("Simplify or split the expression or function."),
                ),
                _ => ("Rustic checks a subset of Rust before execution.", None),
            };
            diagnostics.push(issue(
                o,
                s,
                d.span,
                &format!("S{:04X}", d.code),
                &msg,
                detail,
                hint,
            ));
        }
        if mem.diag_lost > 0 || mem.diag_n == 0 {
            diagnostics.push(issue(
                o,
                s,
                SPAN_NONE,
                "D1003",
                "Additional errors omitted",
                "The diagnostic buffer is bounded.",
                Some("Fix the first issue and check again."),
            ))
        }
    } else {
        let fi = fn_find_name(s, &mem, &chk, "main");
        if fi == usize::MAX || chk.fns[fi].param_n != 0 || chk.fns[fi].ret != TY_UNIT {
            let span = if fi == usize::MAX {
                SPAN_NONE
            } else {
                let t = mem.tok(chk.fns[fi].name_tok);
                Span {
                    lo: t.pos,
                    hi: t.pos + t.len as u32,
                }
            };
            diagnostics.push(issue(
                o,
                s,
                span,
                "D1004",
                "Expected fn main() returning unit",
                "The automation CLI passes arguments through arg(), not main parameters.",
                Some("Provide fn main() { ... }."),
            ));
        } else if o.vm && !missing {
            use rustic_script::bytecode::*;
            let mut buf = vec![EMPTY; code_capacity(&mem, &chk)];
            if let Err(e) = compile(&mem, &chk, api, &mut buf) {
                diagnostics.push(issue(
                    o,
                    s,
                    Span { lo: e.lo, hi: e.hi },
                    "D1005",
                    e.reason,
                    "The bytecode compiler rejected this program.",
                    None,
                ));
            }
        }
    }
    Analysis {
        diagnostics,
        missing,
        memory: mem,
    }
}

// Only token pairs from the checked buffer. No project launch or file resolution.
pub fn operations(o: &Options, s: &str, m: &Mem) -> Vec<&'static str> {
    let api = if o.inspect() {
        tooling::inspection_api()
    } else if o.build() {
        tooling::build_api()
    } else {
        tooling::api(o.big())
    };
    let names: std::collections::BTreeSet<_> = m.toks[..m.tok_n]
        .windows(2)
        .filter(|pair| tok_text(s, pair[1]) == "(")
        .map(|p| tok_text(s, p[0]))
        .collect();
    api.fns
        .iter()
        .filter(|f| names.contains(f.name))
        .map(|f| f.name)
        .collect()
}

// Compare the compiler's tokens, comments in token gaps and parsed shape.
// rustfmt can add a trailing comma to a multiline call.
pub fn fingerprint(src: &str, m: &Mem) -> (Vec<String>, Vec<u16>) {
    let toks = &m.toks[..m.tok_n];
    let mut result = Vec::new();
    let mut pos = 0;
    for (i, t) in toks.iter().enumerate() {
        let gap = src[pos..t.pos as usize].trim();
        if !gap.is_empty() {
            result.push(format!("comment:{gap}"))
        }
        let word = tok_text(src, *t);
        if !(word == ","
            && toks
                .get(i + 1)
                .is_some_and(|next| matches!(tok_text(src, *next), ")" | "]" | "}")))
        {
            result.push(word.to_string())
        }
        pos = t.pos as usize + t.len as usize;
    }
    result.push(src[pos..].trim().to_owned());
    (result, m.nodes[..m.node_n].iter().map(|n| n.kind).collect())
}
