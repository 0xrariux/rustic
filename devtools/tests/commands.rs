use serde_json::Value;
use std::io::Write;
use std::process::{Command, Output, Stdio};
use std::{env, fs};
const DEV: &str = env!("CARGO_BIN_EXE_rustic-dev");

fn input(args: &[&str], bytes: &[u8], code: i32) -> Output {
    let mut child = Command::new(DEV)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(bytes).unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    out
}
fn json(args: &[&str], text: &str, status: i32) -> Value {
    let o = input(args, text.as_bytes(), status);
    let response: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(response["schema"], 1);
    response
}

#[test]
fn utf16_range_and_unsaved_correction() {
    let source = "fn main() {\r\n    let s = text(\"été 🍊\"); stdout(\"bad\");\r\n}\r\n";
    let args = ["check", "--json", "--stdin", "never saved.rs"];
    let result = json(&args, source, 1);
    let d = &result["diagnostics"][0];
    assert_eq!(d["file"], "never saved.rs");
    assert_eq!(d["code"], "S0306");
    assert!(d["suggestion"].as_str().unwrap().contains("text("));
    let offset = source.find("\"bad\"").unwrap();
    let start = &d["range"]["start"];
    assert_eq!(start["byte"], offset);
    assert_eq!(start["line"], 1);
    assert_eq!(
        start["character"],
        source[..offset]
            .split('\n')
            .next_back()
            .unwrap()
            .encode_utf16()
            .count()
    );
    assert_eq!(d["range"]["end"]["byte"], offset + 5);
    assert_eq!(
        json(&args, &source.replace("\"bad\"", "s"), 0)["diagnostics"],
        serde_json::json!([])
    );
}
#[test]
fn profile_and_command_failures() {
    let big = "fn main(){stdout(big_text(big_from_u128(42u128)));}";
    for (profile, allow_big, allow_vm) in [
        ("full", true, true),
        ("bigint", true, false),
        ("minimal", false, false),
        ("bytecode", false, true),
    ] {
        let args = ["check", "--stdin", "--json", "x.rs", "--profile", profile];
        json(&args, big, if allow_big { 0 } else { 3 });
        let mut vm = args.to_vec();
        vm.extend(["--engine", "bytecode"]);
        json(&vm, "fn main() {}", if allow_vm { 0 } else { 3 });
        let api = json(&["api", "--profile", profile, "--json"], "", 0);
        let all = api["operations"].as_array().unwrap();
        assert_eq!(all.len(), rustic_auto::tooling::api(true).fns.len());
        for (op, def) in all.iter().zip(rustic_auto::tooling::api(true).fns) {
            assert_eq!(op["name"], def.name);
            assert_eq!(op["parameters"].as_array().unwrap().len(), def.params.len());
            assert_eq!(op["available"], allow_big || op["feature"].is_null());
            assert_ne!(op["documentation"], "Host operation.");
            assert!(
                op["returns"].is_string()
                    && op["capabilities"].is_array()
                    && op["errors"].is_array()
            );
        }
    }
    assert_eq!(
        json(&["check", "--json", "--profile", "unknown", "x.rs"], "", 2)["kind"],
        "usage"
    );
    let report = Command::new(DEV)
        .args(["doctor", "--json"])
        .env("RUSTIC_AUTO_BIN", "/definitely/missing")
        .output()
        .unwrap();
    assert_eq!(report.status.code(), Some(3));
    let data: Value = serde_json::from_slice(&report.stdout).unwrap();
    assert_eq!(data["capabilities"], "unknown");
    assert_eq!(data["compatible"], false);
}
#[test]
fn input_and_compiler_limits() {
    let args = ["check", "--json", "--stdin", "x.rs"];
    input(&args, &[255], 4);
    input(&args, &vec![b' '; rustic_auto::tooling::LIMIT + 1], 4);
    json(
        &args,
        &format!("fn main(){{ {} }}", "stdout(text(\"x\"));".repeat(9000)),
        1,
    );
    for code in [
        "fn broken(",
        "fn main(x: usize) {}",
        "fn main()->bool{true}",
        "fn main(){no_such_host();}",
    ] {
        let result = json(&args, code, 1);
        assert!(result["diagnostics"][0]["message"].is_string());
    }
}
#[test]
fn witness_and_formatting() {
    let dir = env::temp_dir().join(format!("rustic-editor-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let file = dir.join("file.rs");
    let text = "// café 🍊\r\nfn main(){write_file(\"witness\",text(\"hello 🦀\"));}\r\n";
    fs::write(&file, text).unwrap();
    let run = |cmd: &[&str]| {
        Command::new(DEV)
            .args(cmd)
            .arg("file.rs")
            .current_dir(&dir)
            .output()
            .unwrap()
    };
    for engine in ["ast", "bytecode"] {
        assert!(run(&["check", "--engine", engine]).status.success());
    }
    assert_eq!(run(&["fmt", "--check"]).status.code(), Some(1));
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
    let formatted = run(&["fmt"]);
    assert!(formatted.status.success(), "{formatted:?}");
    let body = fs::read_to_string(&file).unwrap();
    assert!(body.contains("// café 🍊\r\n") && body.contains("\"hello 🦀\""));
    assert!(!body.replace("\r\n", "").contains('\n'));
    assert!(run(&["fmt", "--check"]).status.success());
    assert!(run(&["fmt"]).status.success());
    assert_eq!(fs::read_to_string(&file).unwrap(), body);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    let bad = "fn main(){\r\nstdout(text(\"hi\"));\n}";
    fs::write(&file, bad).unwrap();
    assert_eq!(run(&["fmt"]).status.code(), Some(4));
    assert_eq!(fs::read_to_string(&file).unwrap(), bad);
    fs::write(&file, text).unwrap();
    assert_eq!(
        Command::new(DEV)
            .arg("fmt")
            .arg(&file)
            .env("RUSTIC_RUSTFMT", "/missing")
            .output()
            .unwrap()
            .status
            .code(),
        Some(4)
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), text);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn build_profile_is_explicit_and_never_grants_build_authority() {
    let source = "fn main() { if build_preview() { return; } let pkgs = cargo_sources(); }";
    let args = ["check", "--json", "--stdin", "untrusted.rs"];
    let result = json(&args, source, 3);
    assert_eq!(result["diagnostics"][0]["code"], "D1006");
    assert!(result["diagnostics"][0]["explanation"]
        .as_str()
        .unwrap()
        .contains("stable"));
    for engine in ["ast", "bytecode"] {
        let mut a = args.to_vec();
        a.extend(["--profile", "macos-build", "--engine", engine]);
        json(&a, source, 0);
    }
    let catalog = json(&["api", "--profile", "macos-build", "--json"], "", 0);
    let list = catalog["operations"].as_array().unwrap();
    let defs = rustic_auto::tooling::build_api().fns;
    assert_eq!(list.len(), defs.len());
    for (op, def) in list
        .iter()
        .zip(defs)
        .skip(rustic_auto::tooling::api(true).fns.len())
    {
        assert_eq!(op["name"], def.name);
        assert_eq!(op["parameters"].as_array().unwrap().len(), def.params.len());
        assert_eq!(op["feature"], "macos-build");
        assert_eq!(op["stableAvailable"], false);
        assert_eq!(op["available"], true);
        assert_ne!(op["documentation"], "Host operation.");
        assert!(!op["capabilities"].as_array().unwrap().is_empty());
        assert!(!op["errors"].as_array().unwrap().is_empty());
    }
}

#[test]
fn inspection_is_static_and_separate() {
    let src = r#"fn main(){stdout(dec_round(tree_read("data",text("missing")),2));}"#;
    let plain = json(&["check", "--json", "--stdin", "example.rs"], src, 3);
    assert_eq!(plain["diagnostics"][0]["code"], "D1007");
    let preview = json(
        &[
            "preview",
            "--json",
            "--stdin",
            "--profile",
            "inspection",
            "example.rs",
        ],
        src,
        0,
    );
    assert_eq!(preview["executed"], false);
    assert!(preview["operations"]
        .as_array()
        .unwrap()
        .iter()
        .any(|op| op == "tree_read"));
    let catalog = json(&["api", "--profile", "inspection", "--json"], "", 0);
    let items = catalog["operations"].as_array().unwrap();
    let defs = rustic_auto::tooling::inspection_api().fns;
    assert_eq!(items.len(), defs.len());
    for (op, def) in items
        .iter()
        .zip(defs)
        .skip(rustic_auto::tooling::api(true).fns.len())
    {
        assert_eq!(op["name"], def.name);
        assert_eq!(op["parameters"].as_array().unwrap().len(), def.params.len());
        assert_eq!(op["feature"], "inspection");
        assert_ne!(op["documentation"], "Host operation.");
        if def.name.starts_with("spool_") || def.name.starts_with("table_") {
            assert_eq!(op["capabilities"], serde_json::json!(["--bounded-output"]));
            assert_eq!(op["stableAvailable"], false);
        }
        if def.name.starts_with("cells_") {
            assert_eq!(op["stableAvailable"], false);
            assert_eq!(op["requiresHostProfile"], "collections-v1");
            assert_eq!(op["capabilities"][1], "--collections");
        }
        if def.name.starts_with("writer_") {
            assert_eq!(
                op["capabilities"],
                serde_json::json!(["--bounded-output", "--replace NAME or --create NAME"])
            );
            assert_eq!(op["stableAvailable"], false);
        }
        assert_ne!(op["name"], "cargo_sources");
    }
}

#[test]
fn stream_grant_and_lifetime_are_discoverable() {
    let source = include_str!("../../examples/automation/stream/count.rs");
    for profile in ["minimal", "inspection"] {
        let api = json(&["api", "--profile", profile, "--json"], "", 0);
        let readers: Vec<_> = api["operations"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|op| op["name"].as_str().unwrap().starts_with("reader_"))
            .collect();
        assert_eq!(readers.len(), 4);
        assert!(readers.iter().all(|op| op["available"] == true
            && op["stableAvailable"] == true
            && op["requiresHostProfile"] == "stream-reader-v1"));
        assert_eq!(readers[0]["capabilities"][0], "--stream NAME");
        let preview = json(
            &[
                "preview",
                "--profile",
                profile,
                "--stdin",
                "count.rs",
                "--json",
            ],
            source,
            0,
        );
        assert_eq!(preview["executed"], false);
        assert!(preview["operations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|op| op == "reader_open"));
    }
}

#[test]
fn cells_are_typed_and_static() {
    let snippet =
        r#"fn main(){let t=cells_new();cells_put(t,2,text("ok"));stdout(cells_take(t,2));}"#;
    let valid = json(
        &[
            "preview",
            "--json",
            "--stdin",
            "--profile",
            "inspection",
            "check.rs",
        ],
        snippet,
        0,
    );
    assert_eq!(valid["executed"], false);
    assert!(valid["operations"]
        .as_array()
        .unwrap()
        .iter()
        .any(|op| op == "cells_take"));
    for src in [
        snippet.replace("text(\"ok\")", "42usize"),
        snippet.replace("cells_new", "table_new"),
    ] {
        let err = json(
            &[
                "check",
                "--json",
                "--stdin",
                "--profile",
                "inspection",
                "check.rs",
            ],
            &src,
            1,
        );
        assert!(!err["diagnostics"].as_array().unwrap().is_empty());
    }
    let missing = json(&["check", "--json", "--stdin", "check.rs"], snippet, 3);
    assert_eq!(missing["diagnostics"][0]["code"], "D1007");
}
