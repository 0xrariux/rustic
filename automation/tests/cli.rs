#![forbid(unsafe_code)]
use std::{
    fs,
    io::Write,
    os::unix::fs::symlink,
    path::PathBuf,
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};

const REPORT: &str = include_str!("../../examples/automation/report.rs");
const INPUT: &[u8] = include_bytes!("../../examples/automation/readings.csv");
const EXPECTED: &[u8] = include_bytes!("../../examples/automation/expected.json");
static ID: AtomicUsize = AtomicUsize::new(0);
struct Dir(PathBuf);
impl Dir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "rustic-auto-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn put(&self, file: &str, data: impl AsRef<[u8]>) {
        fs::write(self.0.join(file), data).unwrap();
    }
    fn run(&self, src: &str, opts: &[&str], input: &[u8]) -> Output {
        self.put("script.rs", src);
        let mut child = Command::new(env!("CARGO_BIN_EXE_rustic-auto"))
            .env_clear()
            .current_dir(&self.0)
            .args(["run", "script.rs"])
            .args(opts)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input).unwrap();
        child.wait_with_output().unwrap()
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn engines() -> Vec<Vec<&'static str>> {
    #[cfg(feature = "bytecode")]
    {
        vec![
            vec![],
            vec!["--engine", "ast"],
            vec!["--engine", "bytecode"],
        ]
    }
    #[cfg(not(feature = "bytecode"))]
    {
        vec![vec![]]
    }
}
fn success(o: Output, expected: &[u8]) {
    assert!(
        o.status.success(),
        "{:?}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(o.stderr.is_empty());
    assert_eq!(o.stdout, expected);
}
fn fails(o: Output, part: &str) {
    assert!(!o.status.success());
    assert!(o.stdout.is_empty());
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains(part), "{e:?} should contain {part}");
    assert!(!e.contains("panicked"), "{e}");
}

#[test]
fn shared_report() {
    let d = Dir::new();
    for flags in engines() {
        success(d.run(REPORT, &flags, INPUT), EXPECTED);
        success(d.run(REPORT, &flags, b""), b"{\"count\":0,\"total\":0}\n");
        success(
            d.run(REPORT, &flags, b"\"a\"\"b\r\nc\",12\r\nx,11\r\n"),
            b"{\"count\":2,\"total\":23}\n",
        );
        success(
            d.run(
                &REPORT.replace("reading >= threshold", "reading > threshold"),
                &flags,
                INPUT,
            ),
            b"{\"count\":1,\"total\":17}\n",
        );
        success(
            d.run(REPORT, &[flags.as_slice(), &["--", "17"]].concat(), INPUT),
            b"{\"count\":1,\"total\":17}\n",
        );
        for invalid in [
            b"bad".as_slice(),
            b"a,99999999999999999999",
            include_bytes!("../../examples/automation/invalid.csv"),
        ] {
            let o = d.run(REPORT, &flags, invalid);
            assert_eq!(o.status.code(), Some(2));
            assert!(o.stdout.is_empty());
            assert_eq!(o.stderr, b"expected station,integer\n");
        }
        fails(d.run(REPORT, &flags, b"\"unclosed,1"), "unterminated CSV");
        fails(d.run(REPORT, &flags, b"bad\"a,1"), "CSV quotation");
        fails(
            d.run(REPORT, &flags, b"A,9223372036854775807\nB,11"),
            "overflow",
        );
    }
}

#[test]
fn options_and_text() {
    let d = Dir::new();
    for flags in engines() {
        let src = r#"fn main(){ assert!(same(arg(0),"--engine"),"argv"); let s=arg(1); assert!(byte_len(s)==6 && char_len(s)==2,"utf"); stdout(substr(s,1,2)); }"#;
        success(
            d.run(
                src,
                &[flags.as_slice(), &["--", "--engine", "é🦀"]].concat(),
                b"",
            ),
            "🦀".as_bytes(),
        );
        fails(
            d.run("fn main(){stdout(arg(0));}", &flags, b""),
            "missing argument",
        );
        fails(
            d.run("fn main(){stdout(stdin_text());}", &flags, &[0xff]),
            "invalid UTF-8",
        );
        fails(
            d.run(
                "fn main(){stdout(stdin_text());}",
                &flags,
                &vec![b'a'; (1 << 20) + 1],
            ),
            "input byte limit",
        );
        success(
            d.run(
                r#"fn main(){let r=lines(stdin_text()); stdout(field(r,1,0));}"#,
                &flags,
                "a\r\nété\rb".as_bytes(),
            ),
            "été".as_bytes(),
        );
    }
    fails(d.run(REPORT, &["--engine", "other"], b""), "engine");
    #[cfg(not(feature = "bytecode"))]
    fails(
        d.run(REPORT, &["--engine", "bytecode"], b""),
        "requires a build",
    );
}

#[test]
fn failed_host_call_points_to_the_expression() {
    let d = Dir::new();
    for flags in engines() {
        let o = d.run("fn main(){\n    stdout(arg(0));\n}", &flags, b"");
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains("error[S0405]"), "{err}");
        assert!(err.contains("script.rs:2:12"), "{err}");
        fails(o, "missing argument");
    }
}

#[test]
fn encode_a_setting_and_reject_missing_keys() {
    let d = Dir::new();
    let src = r#"fn main() {
        let v = toml_string(stdin_text(), "report", "label");
        stdout(json_quote(v));
    }"#;
    for flags in engines() {
        success(
            d.run(src, &flags, b"[report]\nlabel = 'A \"line\"'\n"),
            br#""A \"line\"""#,
        );
        fails(
            d.run(src, &flags, b"[report]"),
            "missing TOML key \"report.label\"",
        );
        fails(
            d.run(src, &flags, b"[other]"),
            "missing TOML table \"report\"",
        );
        fails(d.run(src, &flags, b"report = 1"), "expected a TOML table");
        fails(
            d.run(src, &flags, b"[report]\nlabel = 1"),
            "expected a TOML string",
        );
        fails(d.run(src, &flags, b"["), "invalid TOML");
    }
}

#[test]
fn formats_and_limits() {
    let d = Dir::new();
    for flags in engines() {
        let src = r#"fn main(){let a=json_item(json_key(json_parse(stdin_text()),"a"),0); if json_null(a){status(3);}else{stdout(decimal(json_i64(a)));}}"#;
        success(
            d.run(src, &flags, br#"{"a":[-9223372036854775808]}"#),
            b"-9223372036854775808",
        );
        assert_eq!(
            d.run(src, &flags, br#"{"a":[null]}"#).status.code(),
            Some(3)
        );
        for (input, cause) in [
            ("{}", "missing JSON key"),
            ("", "invalid JSON"),
            ("{", "invalid JSON"),
            (r#"{"a":[1.25]}"#, "expected JSON i64"),
            (r#"{"a":[9223372036854775808]}"#, "expected JSON i64"),
            (r#"{"a":[]}"#, "index out of range"),
        ] {
            fails(d.run(src, &flags, input.as_bytes()), cause);
        }
        fails(
            d.run(
                "fn main(){stdout(float_text(json_float(json_parse(stdin_text()))));}",
                &flags,
                b"9007199254740993",
            ),
            "lossy",
        );
        fails(
            d.run("fn main(){stdout(json_parse(stdin_text()));}", &flags, b""),
            "type mismatch",
        );
        fails(
            d.run(
                r#"fn main(){let mut n=0usize;while n<40000{text("");n+=1;}}"#,
                &flags,
                b"",
            ),
            "resource count",
        );
        fails(
            d.run(
                "fn main(){let s=stdin_text();stdout(s);stdout(s);}",
                &flags,
                &vec![b'a'; 700000],
            ),
            "output byte limit",
        );
        fails(
            d.run(
                "fn main(){let s=stdin_text();while byte_len(s)>0{}}",
                &flags,
                &vec![b'a'; 100000],
            ),
            "host work limit",
        );
        fails(
            d.run(
                "fn main(){let s=stdin_text();stdout(stdin_text());}",
                &flags,
                b"",
            ),
            "stdin already",
        );
    }
}

#[test]
fn file_capabilities_and_rollback() {
    let d = Dir::new();
    let copy = r#"fn main(){write_file("out",read_file("in"));}"#;
    for opts in engines() {
        let flags = |xs: &[&'static str]| [opts.as_slice(), xs].concat();
        d.put("in", "hi");
        d.put("out", "old");
        for bad in ["/tmp/out", "../out", "sub/file", "./file", ".", "..", ""] {
            fails(
                d.run(copy, &[opts.as_slice(), &["--write", bad]].concat(), b""),
                "grant",
            );
        }
        fails(d.run(copy, &opts, b""), "read denied");
        fails(d.run(copy, &flags(&["--read", "in"]), b""), "write denied");
        fails(
            d.run(copy, &flags(&["--read", "in", "--write", "in"]), b""),
            "duplicate grant",
        );
        let w = flags(&["--write", "out"]);
        for abort in [
            "status(1);",
            "assert!(false, \"stop\");",
            "while true {}",
            "write_file(\"not_granted\",text(\"x\"));",
        ] {
            let o=d.run(&format!("fn main(){{write_file(\"out\",text(\"new\"));stdout(text(\"hidden\"));{abort}}}"),&w,b"");
            assert!(!o.status.success());
            assert!(o.stdout.is_empty());
            assert_eq!(fs::read(d.0.join("out")).unwrap(), b"old");
        }
        success(
            d.run(copy, &flags(&["--read", "in", "--write", "out"]), b""),
            b"",
        );
        assert_eq!(fs::read(d.0.join("out")).unwrap(), b"hi");
        assert_eq!(fs::read_dir(&d.0).unwrap().count(), 3);
    }
    let outside = Dir::new();
    outside.put("kept", "unchanged");
    symlink(outside.0.join("kept"), d.0.join("link")).unwrap();
    fails(
        d.run(
            r#"fn main(){stdout(read_file("link"));}"#,
            &["--read", "link"],
            b"",
        ),
        "regular file",
    );
    fails(
        d.run(
            r#"fn main(){write_file("link",text("x"));}"#,
            &["--write", "link"],
            b"",
        ),
        "regular file",
    );
    assert_eq!(fs::read(outside.0.join("kept")).unwrap(), b"unchanged");
}

const INCREMENT: &str = include_str!("../../examples/automation/exact/increment.rs");
const MAX_JSON: &[u8] = include_bytes!("../../examples/automation/exact/input.json");

#[test]
fn exact_json_or_a_load_time_diagnostic() {
    let d = Dir::new();
    for flags in engines() {
        #[cfg(feature = "bigint")]
        {
            success(
                d.run(INCREMENT, &flags, MAX_JSON),
                include_bytes!("../../examples/automation/exact/expected.json"),
            );
            success(
                d.run(INCREMENT, &flags, b"9007199254740992"),
                b"9007199254740993\n",
            );
            fails(
                d.run(INCREMENT, &flags, br#""123""#),
                "expected JSON integer",
            );
            fails(d.run(INCREMENT, &flags, b"1.0"), "signed decimal digits");
            fails(d.run(INCREMENT, &flags, b"1e40"), "signed decimal digits");
        }
        #[cfg(not(feature = "bigint"))]
        {
            let src = INCREMENT.replace(
                "fn main() {",
                r#"fn main() {write_file("a",text("x"));stdout(text("x"));"#,
            );
            let opts = [flags.as_slice(), &["--write", "a"]].concat();
            let o = d.run(&src, &opts, MAX_JSON);
            assert!(String::from_utf8_lossy(&o.stderr).contains("S0304"));
            fails(o, "--features bigint");
            assert!(!d.0.join("a").exists());
        }
    }
}

#[cfg(feature = "bigint")]
#[test]
fn exact_signed_arithmetic_and_checked_slots() {
    let d = Dir::new();
    let src = r#"
    fn print(n:Big) { stdout(big_text(n));stdout(text("\n")); }
    fn main() {
        let a=big_parse(text("-7"));
        let b=big_parse(text("+003"));
        assert!(big_cmp(a,b)==-1 && big_cmp(a,a)==0 && big_cmp(b,a)==1,"order");
        print(big_div(a,b)); print(big_rem(a,b));
        let c=big_parse(text("7"));
        let d=big_parse(text("-3"));
        print(big_div(c,d)); print(big_rem(c,d));
        let high=big_from_u128(u128::MAX);
        assert!(big_u128(high)==u128::MAX,"max");
        let low=big_parse(text("-170141183460469231731687303715884105728"));
        assert!(big_cmp(low,big_from_i128(big_i128(low)))==0,"min");
        print(big_sub(low,big_from_i128(1i128)));
        print(big_mul(big_parse(text("1208925819614629174706176")),big_parse(text("1152921504606846976"))));
        let large=big_add(high,big_from_u128(1u128));
        print(big_sub(large,large));
    }"#;
    for flags in engines() {
        success(d.run(src,&flags,b""),b"-2\n-1\n-2\n1\n-170141183460469231731687303715884105729\n1393796574908163946345982392040522594123776\n0\n");
        for (expr, msg) in [
            ("big_i128(a)", "outside i128"),
            ("big_u128(a)", "outside u128"),
            ("big_u128(big_parse(text(\"-1\")))", "outside u128"),
            ("big_div(a,b)", "division by zero"),
            ("big_rem(a,b)", "division by zero"),
            ("big_add(a,text(\"1\"))", "type mismatch"),
        ] {
            let script = format!(
                r#"fn main(){{let a=big_parse(text("340282366920938463463374607431768211456"));let b=big_parse(text("0"));{expr};}}"#
            );
            fails(d.run(&script, &flags, b""), msg);
        }
    }
}

#[cfg(feature = "bigint")]
#[test]
fn exact_limits_are_checked_before_publishing() {
    let d = Dir::new();
    d.put("out", "keep");
    let s = r#"fn main(){
        write_file("out",text("replaced"));
        let x=big_parse(stdin_text());
        stdout(big_text(big_mul(x,x)));
    }"#;
    for flags in engines() {
        for (opt, n, data, reason) in [
            ("--big-input", "2", "000", "input digit limit"),
            ("--big-digits", "3", "32", "value limit"),
            ("--big-count", "1", "2", "resource limit"),
            ("--big-output", "1", "4", "output limit"),
            ("--big-work", "1", "5", "work limit"),
            ("--big-work", "0", "5", "requires"),
            ("--big-digits", "4097", "0", "requires"),
        ] {
            let opts = [flags.as_slice(), &["--write", "out", opt, n]].concat();
            fails(d.run(s, &opts, data.as_bytes()), reason);
            assert_eq!(fs::read(d.0.join("out")).unwrap(), b"keep");
        }
        for invalid in ["", "-", "+", " 1", "1.1", "1e3", "0xff", "١", "1_2", "--2"] {
            fails(
                d.run(
                    "fn main(){big_parse(stdin_text());}",
                    &flags,
                    invalid.as_bytes(),
                ),
                "signed decimal digits",
            );
        }
        success(
            d.run(
                "fn main(){stdout(big_text(big_parse(stdin_text())));}",
                &flags,
                b"-000",
            ),
            b"0",
        );
    }
}

#[cfg(not(feature = "bytecode"))]
#[test]
fn no_effect_before_engine_selection() {
    let d = Dir::new();
    let output = d.run(
        r#"fn main(){write_file("flag",text("x"));stdout(text("x"));}"#,
        &["--write", "flag", "--engine", "bytecode"],
        b"",
    );
    fails(output, "requires a build");
    assert!(!d.0.join("flag").exists());
}

#[test]
fn reports_host_version_without_a_script() {
    let out = Command::new(env!("CARGO_BIN_EXE_rustic-auto"))
        .env_clear()
        .arg("--version")
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        out.stdout,
        concat!("rustic-auto ", env!("CARGO_PKG_VERSION"), "\n").as_bytes()
    );
}

#[test]
fn help_and_probes_describe_this_build_only() {
    let probe = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_rustic-auto"))
            .env_clear()
            .args(args)
            .output()
            .unwrap()
    };
    let out = probe(&["--help"]);
    assert!(out.status.success() && out.stderr.is_empty());
    let help = String::from_utf8(out.stdout).unwrap();
    for (option, compiled) in [
        ("--stream", true),
        ("--engine", cfg!(feature = "bytecode")),
        ("--big-work", cfg!(feature = "bigint")),
        ("--collections", cfg!(feature = "inspection")),
        ("--replace", cfg!(feature = "inspection")),
        ("--build-profile", cfg!(feature = "macos-build")),
    ] {
        assert_eq!(help.contains(option), compiled, "{option}");
    }
    assert_eq!(probe(&["--reader-profile"]).stdout, b"stream-reader-v1\n");
    assert_eq!(
        probe(&["--reader-profile", "--", "ignored"]).status.code(),
        Some(2)
    );
}

#[test]
fn script_arguments_never_authorize_experimental_effects() {
    let d = Dir::new();
    d.put("data", "original");
    for call in ["cells_new()", "table_new()", "writer_open(\"data\")"] {
        let source = format!(
            r#"fn main() {{
            stdout(text("leak"));
            stderr(text("secret marker"));
            write_file("witness", text("changed"));
            let handle = {call};
        }}"#
        );
        for verb in ["run", "inspect"] {
            d.put("script.rs", &source);
            let out = Command::new(env!("CARGO_BIN_EXE_rustic-auto"))
                .env_clear()
                .current_dir(&d.0)
                .args([
                    verb,
                    "script.rs",
                    "--write",
                    "witness",
                    "--",
                    "--bounded-output",
                    "--collections",
                    "--replace",
                    "data",
                ])
                .output()
                .unwrap();
            assert!(!out.status.success() && out.stdout.is_empty(), "{out:?}");
            assert!(!out.stderr.starts_with(b"secret marker"));
            assert!(!d.0.join("witness").exists());
            assert_eq!(fs::read(d.0.join("data")).unwrap(), b"original");
            assert_eq!(fs::read_dir(&d.0).unwrap().count(), 2);
        }
    }
}
