//! Source diagnostics shared by both command-line hosts.
use rustic_script::ast::*;
use rustic_script::check::*;
use rustic_script::diag::*;
use rustic_script::lex::tok_label;
use rustic_script::platform::HostDef;

pub(crate) fn render_diags_ck(path: &str, src: &str, mem: &Mem, ck: Option<(&Chk, &HostDef)>) {
    for i in 0..mem.diag_n {
        let d = mem.diags[i];
        render_one(path, src, mem, d, ck);
    }
    if mem.diag_lost > 0 {
        eprintln!("... and {} more errors not shown", mem.diag_lost);
    }
}

fn render_one(path: &str, src: &str, mem: &Mem, d: Diag, ck: Option<(&Chk, &HostDef)>) {
    let msg = match ck {
        Some((chk, api)) => message_ck(src, mem, chk, api, d),
        None => message(src, d),
    };
    render_message(path, src, d, msg);
}

pub(crate) fn render_message(path: &str, src: &str, d: Diag, msg: String) {
    let (line, col, line_text) = locate(src, d.span.lo);
    eprintln!("error[S{:04X}]: {}", d.code, msg);
    eprintln!("  --> {path}:{line}:{col}");
    let ln = format!("{line}");
    let pad = " ".repeat(ln.len());
    eprintln!("{pad} |");
    eprintln!("{ln} | {line_text}");
    let width = (d.span.hi.saturating_sub(d.span.lo)).max(1) as usize;
    let width = width.min(line_text.len().saturating_sub(col - 1).max(1));
    eprintln!("{pad} | {}{}", " ".repeat(col - 1), "^".repeat(width));
}

/// 1-based line/col and the line's text for a byte offset.
pub(crate) fn locate(src: &str, pos: u32) -> (usize, usize, String) {
    let pos = (pos as usize).min(src.len());
    let before = &src[..pos];
    let line = before.bytes().filter(|&b| b == b'\n').count() + 1;
    let line_start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    let col = pos - line_start + 1;
    let line_end = src[pos..].find('\n').map(|i| pos + i).unwrap_or(src.len());
    (line, col, src[line_start..line_end].to_string())
}

/// Compose the message: base text plus expected/found token labels where the
/// code carries them.
pub(crate) fn message(src: &str, d: Diag) -> String {
    match d.code {
        E_EXPECTED_TOKEN => format!(
            "expected {}, found {}",
            tok_label(d.a as u16),
            tok_label(d.b as u16)
        ),
        E_EXPECTED_ITEM => format!(
            "expected an item (`fn`, `struct`, `const` or `use`), found {}",
            tok_label(d.b as u16)
        ),
        E_EXPECTED_EXPR => format!("expected an expression, found {}", tok_label(d.b as u16)),
        E_EXPECTED_TYPE => format!("expected a type, found {}", tok_label(d.b as u16)),
        E_EXPECTED_PATTERN => format!(
            "expected a pattern (integer, string, `true`, `false` or `_`), found {}",
            tok_label(d.b as u16)
        ),
        E_RESERVED_KEYWORD => {
            let lo = d.span.lo as usize;
            let hi = (d.span.hi as usize).min(src.len());
            let word = if lo < hi { &src[lo..hi] } else { "?" };
            format!("`{word}` is a reserved Rust keyword and not in the Rustic subset")
        }
        _ => diag_text(d.code).to_string(),
    }
}

/// Check-phase messages, with type names rendered from the checker tables.
pub(crate) fn message_ck(src: &str, mem: &Mem, chk: &Chk, api: &HostDef, d: Diag) -> String {
    let tl = |t: u32| ty_label(src, mem, chk, api, t as u16);
    match d.code {
        E_BORROW_CONFLICT if d.b > d.a => {
            let (line, col, _) = locate(src, d.a);
            format!("{} (borrowed at {line}:{col})", diag_text(d.code))
        }
        E_DUP_NAME | E_DUP_FIELD if d.b > d.a => {
            let (line, col, _) = locate(src, d.a);
            format!("{} (first declared at {line}:{col})", diag_text(d.code))
        }
        E_TRY_ERROR => format!(
            "{} (expected {}, found {})",
            diag_text(d.code),
            tl(d.a),
            tl(d.b)
        ),
        E_TYPE_MISMATCH => format!("type mismatch: expected `{}`, found `{}`", tl(d.a), tl(d.b)),
        E_ARG_COUNT => format!("wrong number of arguments: expected {}, found {}", d.a, d.b),
        E_BAD_CAST => format!("cannot cast `{}` to `{}`", tl(d.a), tl(d.b)),
        E_NOT_A_STRUCT => format!("field access on non-struct value of type `{}`", tl(d.b)),
        E_NOT_AN_ARRAY => format!("indexing a non-array value of type `{}`", tl(d.b)),
        E_BAD_OPERAND => format!(
            "operator `{}` not supported for type `{}`",
            op_name(d.a as u16),
            tl(d.b)
        ),
        E_MISSING_FIELD => format!(
            "struct literal is missing fields: expected {}, found {}",
            d.a, d.b
        ),
        E_PATTERN_TYPE => format!(
            "pattern type does not match: the value being matched is `{}`",
            tl(d.a)
        ),
        _ => message(src, d),
    }
}

fn ty_label(src: &str, mem: &Mem, chk: &Chk, api: &HostDef, t: u16) -> String {
    match t {
        TY_ERR => "{error}".to_string(),
        TY_UNIT => "()".to_string(),
        TY_BOOL => "bool".to_string(),
        TY_I8 => "i8".to_string(),
        TY_U8 => "u8".to_string(),
        TY_I16 => "i16".to_string(),
        TY_U16 => "u16".to_string(),
        TY_ISIZE => "isize".to_string(),
        TY_I32 => "i32".to_string(),
        TY_U32 => "u32".to_string(),
        TY_I64 => "i64".to_string(),
        TY_U64 => "u64".to_string(),
        TY_I128 => "i128".to_string(),
        TY_U128 => "u128".to_string(),
        TY_USIZE => "usize".to_string(),
        TY_F32 => "f32".to_string(),
        TY_F64 => "f64".to_string(),
        TY_STR => "&str".to_string(),
        TY_INTLIT => "{integer}".to_string(),
        _ => {
            if ty_is_struct(t) {
                let s = chk.sinfo(t);
                if s.host > 0 {
                    return api.structs[(s.host - 1) as usize].name.to_string();
                }
                return tok_text(src, mem.tok(s.name_tok)).to_string();
            }
            if ty_is_arr(t) {
                let a = chk.ainfo(t);
                return format!("[{}; {}]", ty_label(src, mem, chk, api, a.elem), a.len);
            }
            if ty_is_enum(t) {
                let info = chk.einfo(t);
                let label = |t| ty_label(src, mem, chk, api, t);
                return match info.family {
                    1 => format!("Option<{}>", label(info.success)),
                    2 => format!("Result<{}, {}>", label(info.success), label(info.error)),
                    _ => tok_text(src, mem.tok(info.name_tok)).to_string(),
                };
            }
            format!("ty#{t:04x}")
        }
    }
}
