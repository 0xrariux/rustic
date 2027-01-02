use rustic_auto::tooling::api;
use rustic_script::{check::*, platform::*};
use serde_json::{json, Value};

fn label(t: HostTy) -> &'static str {
    match t.kind {
        HT_STRUCT => t.sname,
        TY_STR => "&str",
        TY_I64 => "i64",
        TY_F64 => "f64",
        TY_USIZE => "usize",
        TY_BOOL => "bool",
        TY_UNIT => "()",
        TY_I128 => "i128",
        TY_U128 => "u128",
        _ => panic!("undocumented host type"),
    }
}

fn describe(name: &str) -> (&'static str, &'static str) {
    match name {
        "build_preview" => ("Test whether the host is presenting a plan only.", ""),
        "toml_object" => ("Decode TOML into a typed data tree.", "Invalid TOML or unsupported value"),
        "object_keys" => ("Return object keys as rows.", "Expected an object"),
        "object_has" => ("Check for a literal key.", "Expected an object"),
        "object_get" => ("Read a key supplied as text.", "Expected an object and an existing key"),
        "dec_round"=>("Quantize finite text to 0 through 28 places with half-even ties.", "Invalid scale, precision or decimal"),
        "dec_ceil"=>("Round finite text toward positive infinity to an integer value.", "Invalid decimal or coefficient limit"),
        "dec_cmp"=>("Compare finite decimal values exactly. Return -1, 0 or 1.", "Invalid decimal"),
        "dec_add"|"dec_mul"|"dec_sub"|"dec_div"=>("Calculate using 28 significant decimal digits and half-even rounding. Both arguments and the result are Text.", "Invalid decimal, exponent limit or division by zero"),
        "tree_list"=>("List matching regular files in a granted directory by suffix, sorted by name.", "Invalid path, link or directory limit"),
        "tree_read"=>("Read a UTF-8 file under a granted root.", "Invalid path, link, encoding or byte limit"),
        "tree_file"=>("Check a regular file. Missing paths fail the operation.", "Missing path, denied tree or link"),
        "sha256_lines"=>("Return a row containing a SHA-256 digest and a line count.", "Missing file, link or byte limit"),
        "byte_matches"=>("Count non-overlapping byte pattern matches in a file.", "Pattern, match or file limit"),
        "captures"=>("Match a literal regex pattern against text. Column zero contains the whole match.", "Invalid pattern or capture limit"),
        "repo_head"=>("Resolve HEAD or a fully qualified local branch using Git.", "Invalid branch, timeout or Git failure"),
        "repo_changes"=>("Count porcelain status codes and lines starting with a literal prefix.", "Timeout, output limit or Git failure"),
        "json_equal"=>("Compare JSON structures recursively without converting numbers to floats.", "Invalid handle"),
        "replace_text"=>("Replace literal nonempty substrings.", "Invalid pattern or result size"),
        "separated"=>("Read tabular data including the header using a one-byte delimiter.", "Invalid table or delimiter"),
        "cargo_sources" => ("Inspect locked offline Cargo metadata.", "Invalid lockfile, unavailable packages or Cargo failure"),
        "checkout_clean" => ("Check the resolved package checkout at the requested parent depth.", "Missing package, bad path, revision or Git failure"),
        "git_revision" => ("Read the project HEAD.", "Git failure or malformed revision"),
        "cargo_tests" => ("Run two named integration suites in the locked offline release profile. Return their stdout.", "Invalid names, assembly mode, test failure or output limit"),
        "cargo_binary" => ("Build a named binary for a deployment target (true selects debug) and read its release info. Assembly skips compilation.", "Invalid target, Cargo failure or invalid release info"),
        "bundle_begin" => ("Stage a new app on the output volume.", "Invalid name, missing executable or existing stage"),
        "plist_text" => ("Set a string property in the staged Info.plist.", "Missing stage or duplicate key"),
        "plist_bool" => ("Set a boolean property in the staged Info.plist.", "Missing stage or duplicate key"),
        "bundle_field" => ("Extend the staged build metadata with a string.", "Missing stage or duplicate key"),
        "bundle_copy" => ("Copy one granted file to a new resource name.", "Ungranted path, link, collision or copy failure"),
        "bundle_icon" => ("Create an icon from a granted image with sips and iconutil.", "Invalid image, path, collision or tool failure"),
        "bundle_seal" => ("Check typed bundle metadata and arm64, sign ad hoc and verify. Commit follows successful script completion.", "Invalid bundle, tool failure or output collision"),
        "arg_count" => ("Count arguments after --.", ""),
        "arg" => ("Read one zero-based argument as text.", "Missing argument"),
        "stdin_text" => (
            "Read standard input as UTF-8 once.",
            "Already consumed, invalid UTF-8 or input limit",
        ),
        "writer_open" => ("Lock the private working directory and stage one granted file on macOS.", "Grant, type, metadata, lock or I/O error"),
        "writer_spool" => ("Write a spool to the exclusive temporary.", "Invalid writer, seal, budget or I/O error"),
        "writer_commit" => ("Seal for publication on successful evaluation. Check for visible changes on sync errors.", "Invalid or sealed writer"),
        "cells_new" => ("Allocate optional Text cells before the first block. Requires collections-v1.", "Active block"),
        "cells_has" => ("Test occupancy, including an empty string.", "Invalid index"),
        "cells_view" => ("Borrow read-only Text, empty on absence. A take expires its aliases.", "Invalid index"),
        "cells_put" => ("Move owned Text into an empty cell. All old aliases expire.", "Invalid index, occupied cell or borrowed Text"),
        "cells_take" => ("Vacate the cell and return a fresh writable owner.", "Invalid index or empty cell"),
        "cells_swap" => ("Exchange positions without copying payloads. Equal indices are valid.", "Invalid index"),
        "table_new" => ("Allocate a sparse table before the first block.", "Active block"),
        "table_cell" => ("Get or create persistent mutable Text at row and column.", "Invalid table or storage limit"),
        "table_set" => ("Set a numeric cell in the separate integer plane.", "Invalid table or storage limit"),
        "table_get" => ("Read a numeric cell, defaulting to zero.", "Invalid table"),
        "table_index" => ("Return the first number for an exact Text key. Zero requests lookup only.", "Invalid table or storage limit"),
        "spool_new" => ("Allocate a staged UTF-8 output before reading.", "Active block"),
        "spool_push" => ("Append a literal to the spool.", "Spool limit"),
        "spool_append" => ("Append Text in chunks to the spool.", "Spool limit"),
        "spool_copy" => ("Append another spool in order.", "Self-copy or spool limit"),
        "spool_equal" => ("Compare two spools byte for byte.", "Invalid spool"),
        "spool_emit" => ("Queue the spool for stdout on success.", "Output limit"),
        "reader_open" => ("Open one granted stream with strict or replace UTF-8 decoding.", "Missing stream grant, unsafe path, invalid policy or busy reader"),
        "reader_next" => ("Expire block-local resources and read the next block. 0 EOF, 1 complete lines, 2 continuation, 3 unterminated final tail.", "Closed handle, I/O, quota or strict UTF-8 error with byte offset"),
        "reader_block" => ("Borrow the current read-only Text until the next advance or close.", "No current block or closed handle"),
        "reader_close" => ("Release the reader and all resources created in the current block.", "Closed handle"),
        "read_file" => (
            "Read a granted UTF-8 file in the working directory.",
            "Missing grant, unsafe path, invalid UTF-8 or input limit",
        ),
        "write_file" => (
            "Stage a file for publication on success.",
            "Missing grant, duplicate output, I/O or output limit",
        ),
        "stdout" => ("Append text to standard output on success.", "Output limit"),
        "stderr" => ("Append text to the diagnostic stream.", "Output limit"),
        "status" => (
            "Set the exit status. Use return to stop.",
            "Expected 0 through 255",
        ),
        "text" => ("Create a Text buffer from a string literal.", ""),
        "append" => ("Append the second Text to the first buffer.", ""),
        "push" => ("Append a string literal to a Text buffer.", ""),
        "same" => ("Compare text with a literal.", ""),
        "starts" => ("Test whether the text starts with a literal.", ""),
        "equal" => ("Compare two Text values exactly.", ""),
        "trim" => ("Copy text without leading and trailing whitespace.", ""),
        "byte_len" => ("Count UTF-8 bytes.", ""),
        "char_len" => ("Count Unicode scalar values.", ""),
        "char_at" => (
            "Read the Unicode scalar at a zero-based index.",
            "Index out of bounds",
        ),
        "substr" => (
            "Copy the half-open character range [start, end).",
            "Invalid range",
        ),
        "integer" => (
            "Parse a signed 64-bit integer.",
            "Invalid or out-of-range integer",
        ),
        "valid_int" => ("Test whether text represents an integer.", ""),
        "decimal" => ("Format a signed integer as decimal text.", ""),
        "rounded" => (
            "Round a number to the requested decimal places.",
            "Unsupported precision or non-finite value",
        ),
        "float_text" => (
            "Format a floating-point number as text.",
            "Non-finite value",
        ),
        "lines" => ("Split text into rows with a single field.", "Row limit"),
        "csv_rows" => (
            "Parse CSV records, including quoted fields.",
            "Invalid quoting or field limit",
        ),
        "row_count" => ("Count records.", ""),
        "columns" => ("Count fields in the selected row.", "Invalid row"),
        "field" => (
            "Read a field by zero-based row and column.",
            "Invalid row or column",
        ),
        "toml_string" => (
            "Require a string in a named TOML table.",
            "Invalid TOML, missing table or key, wrong type",
        ),
        "json_quote" => ("Escape text as a JSON string including quotes.", ""),
        "json_parse" => ("Parse a JSON document.", "Invalid JSON or nesting limit"),
        "json_key" => (
            "Require a named property of a JSON object.",
            "Missing key or wrong JSON type",
        ),
        "json_item" => (
            "Read a JSON array element by index.",
            "Invalid index or wrong JSON type",
        ),
        "json_count" => ("Count items in a JSON array.", "Expected array"),
        "json_i64" => ("Read a signed 64-bit JSON integer.", "Invalid integer"),
        "json_float" => ("Read a JSON number as f64.", "Expected a finite number"),
        "json_fractional" => (
            "Test for a fractional number representation.",
            "Expected a number",
        ),
        "json_string" => ("Read a JSON string as Text.", "Expected string"),
        "json_bool" => ("Read a JSON boolean.", "Expected boolean"),
        "json_null" => ("Test for JSON null.", ""),
        "big_parse" | "big_json" => ("Parse an exact integer.", "Invalid integer or BigInt limit"),
        "big_div" | "big_rem" => (
            "Compute the exact integer quotient or remainder.",
            "Zero divisor or BigInt limit",
        ),
        "big_cmp" => ("Compare two exact integers.", "BigInt limit"),
        "big_add" | "big_sub" | "big_mul" => (
            "Compute exact integer arithmetic.",
            "BigInt work or size limit",
        ),
        _ if name.starts_with("big_") => {
            ("Convert an exact integer.", "Out of range or BigInt limit")
        }
        _ => ("Host operation.", "Check the host contract"),
    }
}

pub fn catalog(big: bool, build: bool, inspect: bool) -> Value {
    let required = api(false).fns.len();
    let normal = api(true).fns.len();
    let defs = if inspect {
        rustic_auto::tooling::inspection_api()
    } else if build {
        rustic_auto::tooling::build_api()
    } else {
        api(true)
    };
    let ops: Vec<_> = defs
        .fns
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let optional = i >= required && i < normal;
            let extra = i >= normal;
            let params = f.params.iter().copied().map(label).collect::<Vec<_>>();
            let (doc, error) = describe(f.name);
            let mut errors = vec!["Resource budget exceeded"];
            if !error.is_empty() {
                errors.push(error);
            }
            let capabilities = match f.name {
                "tree_read"|"tree_list"|"tree_file"|"sha256_lines"|"byte_matches"=>vec!["--tree LABEL ROOT","read access"],
                "repo_head"|"repo_changes"=>vec!["--repo DIR","Git read access"],
                name if name.starts_with("cells_")=>vec!["--bounded-output","--collections","--collections-profile = collections-v1"],
                name if name.starts_with("writer_")=>vec!["--bounded-output","--replace NAME or --create NAME"],
                name if name.starts_with("table_")||name.starts_with("spool_")=>vec!["--bounded-output"],
                _ if extra && inspect=>vec!["inspection · memory only"],
                "build_preview" | "toml_object" | "object_keys" | "object_has" | "object_get" => {
                    vec!["preview or build · memory only"]
                }
                "cargo_sources" | "cargo_tests" | "cargo_binary" => vec![
                    "--trust-project",
                    "--tools DIR",
                    "--target DIR",
                    "Cargo and trusted project code",
                ],
                "git_revision" | "checkout_clean" => vec!["--trust-project", "Git read access"],
                "bundle_copy" | "bundle_icon" => {
                    vec!["--trust-project", "--output DIR", "--resource FILE"]
                }
                "bundle_seal" => vec!["--trust-project", "--output DIR", "local ad hoc signing"],
                _ if extra => vec!["--trust-project", "--output DIR"],
                "reader_open" => vec!["--stream NAME"],
                "read_file" => vec!["--read NAME"],
                "write_file" => vec!["--write NAME"],
                "stdin_text" => vec!["stdin"],
                "stdout" => vec!["stdout"],
                "stderr" => vec!["stderr"],
                "arg" | "arg_count" => vec!["argv"],
                _ => vec![],
            };
            json!({
                "name": f.name,
                "parameters": params,
                "returns": label(f.ret),
                "documentation": doc,
                "errors": errors,
                "capabilities": capabilities,
                "feature": if extra { Some(if inspect {"inspection"} else {"macos-build"}) } else { optional.then_some("bigint") },
                "requiresHostProfile": if f.name.starts_with("reader_") {Some("stream-reader-v1")} else {f.name.starts_with("cells_").then_some("collections-v1")},
                "stableAvailable": !extra,
                "available": big || !optional
            })
        })
        .collect();
    json!({"schema":1,"host":rustic_auto::tooling::VERSION,"operations":ops})
}
