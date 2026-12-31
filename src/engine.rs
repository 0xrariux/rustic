//! CLI dispatch. Selection and compilation both finish before any host call.
use super::*;
#[cfg(feature = "bytecode")]
use rustic_script::bytecode as bc;

#[derive(Clone, Copy)]
pub enum Engine {
    Ast,
    #[cfg(feature = "bytecode")]
    Bytecode,
}

fn engine_arg(s: &str) -> bool {
    s == "--engine" || s.starts_with("--engine=")
}

#[cfg(not(feature = "bytecode"))]
pub fn select(args: &mut [String]) -> Engine {
    if args.iter().any(|a| engine_arg(a)) {
        eprintln!("--engine requires a build with --features bytecode");
        exit(2);
    }
    Engine::Ast
}

#[cfg(feature = "bytecode")]
pub fn select(args: &mut Vec<String>) -> Engine {
    let Some(pos) = args.iter().position(|s| engine_arg(s)) else {
        return Engine::Ast;
    };
    if args.iter().filter(|s| engine_arg(s)).count() != 1 {
        eprintln!("expected a single --engine ast or --engine bytecode");
        exit(2);
    }
    let (value, count) = match args[pos].strip_prefix("--engine=") {
        Some(s) => (s, 1),
        None => (args.get(pos + 1).map(String::as_str).unwrap_or(""), 2),
    };
    let engine = match value {
        "ast" => Engine::Ast,
        "bytecode" => Engine::Bytecode,
        _ => {
            eprintln!("expected --engine ast or --engine bytecode");
            exit(2);
        }
    };
    args.drain(pos..pos + count);
    if !matches!(args.get(1).map(String::as_str), Some("run" | "bench")) {
        eprintln!("--engine is only valid for run and bench");
        exit(2);
    }
    engine
}

pub struct Checked<'a> {
    pub path: &'a str,
    pub src: &'a str,
    pub mem: &'a Mem,
    pub chk: &'a Chk,
    pub api: &'a HostDef,
}

pub struct Outcome {
    pub status: SrErr,
    pub steps: u64,
    pub trap: Diag,
    pub message: u32,
}

pub enum Runner<'a> {
    Ast(&'a mut Instance),
    #[cfg(feature = "bytecode")]
    Bytecode(bc::Vm<'a>),
}

impl Runner<'_> {
    pub fn result(&self) -> &[u64] {
        match self {
            Self::Ast(inst) => inst.result(),
            #[cfg(feature = "bytecode")]
            Self::Bytecode(vm) => vm.result(),
        }
    }
}

impl Checked<'_> {
    pub fn with_runner(&self, engine: Engine, bench: bool, run: impl FnOnce(&mut Runner<'_>)) {
        match engine {
            Engine::Ast => {
                let mut inst = Box::new(INSTANCE_INIT);
                if bench && cfg!(feature = "bytecode") {
                    println!("instance_bytes={}", std::mem::size_of::<Instance>());
                }
                run(&mut Runner::Ast(&mut inst));
            }
            #[cfg(feature = "bytecode")]
            Engine::Bytecode => {
                let start = std::time::Instant::now();
                let mut capacity = bc::initial_capacity(self.mem, self.chk);
                let mut instructions = vec![bc::EMPTY; capacity];
                let alloc = start.elapsed();
                let start = std::time::Instant::now();
                let program = match bc::compile(self.mem, self.chk, self.api, &mut instructions) {
                    Err(e) if e.out_of_space() => {
                        capacity = bc::code_capacity(self.mem, self.chk);
                        instructions.resize(capacity, bc::EMPTY);
                        capacity = instructions.capacity();
                        bc::compile(self.mem, self.chk, self.api, &mut instructions)
                    }
                    result => result,
                }
                .unwrap_or_else(|e| {
                    let (line, col, text) = locate(self.src, e.lo);
                    eprintln!("{}:{line}:{col}: bytecode: {}\n{text}", self.path, e.reason);
                    exit(1);
                });
                let generation = start.elapsed();
                let mut stacks = Box::new(bc::STACKS_INIT);
                let mut vm = Runner::Bytecode(bc::Vm::new(&program, &mut stacks));
                if bench {
                    println!("alloc_ns={} generation_ns={} instructions={} code_bytes={} program_bytes={} reserved_bytes={} instance_bytes={}",
                        alloc.as_nanos(), generation.as_nanos(), program.len(), program.code_bytes(),
                        std::mem::size_of_val(&program),
                        capacity * std::mem::size_of::<bc::Instruction>(),
                        std::mem::size_of::<bc::Stacks>() + std::mem::size_of::<bc::Vm>());
                }
                run(&mut vm);
                if bench {
                    // Inspect the code only after completing both timers.
                    let s = program.storage();
                    println!("record_bytes={} entry_bytes={} descriptor_bytes={} data_bytes={} immediate_bytes={} span_bytes={} strings_bytes={} retained_bytes={}",
                        std::mem::size_of::<bc::Instruction>(), s.entry_bytes, s.descriptor_bytes, s.data_bytes,
                        s.immediate_bytes, s.span_bytes,
                        self.chk.str_n * std::mem::size_of::<StrEntry>() + self.chk.pool_n,
                        std::mem::size_of_val(self.chk) + std::mem::size_of_val(self.mem));
                }
            }
        }
    }

    pub fn execute(
        &self,
        runner: &mut Runner<'_>,
        host: &mut dyn Platform,
        entry: &str,
        args: &[u64],
        fuel: u64,
    ) -> Outcome {
        match runner {
            Runner::Ast(inst) => {
                let status = rustic_script::call(
                    self.src, self.mem, self.chk, inst, host, entry, args, fuel,
                );
                std::hint::black_box(inst.result());
                Outcome {
                    status,
                    steps: fuel.saturating_sub(inst.fuel),
                    trap: Diag {
                        code: inst.trap_code,
                        span: Span {
                            lo: inst.trap_lo,
                            hi: inst.trap_hi,
                        },
                        a: 0,
                        b: 0,
                    },
                    message: inst.trap_msg,
                }
            }
            #[cfg(feature = "bytecode")]
            Runner::Bytecode(vm) => {
                let fi = fn_find_name(self.src, self.mem, self.chk, entry);
                let status = vm.call(fi, args, fuel, host);
                std::hint::black_box(vm.result());
                Outcome {
                    status,
                    steps: fuel - vm.remaining(),
                    trap: vm.trap,
                    message: vm.trap_msg,
                }
            }
        }
    }

    pub fn require_success(&self, result: Outcome) -> u64 {
        if result.status != SR_OK {
            let mut d = result.trap;
            if d.code == 0 {
                d.code = E_T_NO_ENTRY;
            }
            render_one(self.path, self.src, self.mem, d, Some((self.chk, self.api)));
            if d.code == E_T_ASSERT && result.message != NODE_NIL {
                eprintln!(
                    "  message: {}",
                    String::from_utf8_lossy(self.chk.str_bytes(result.message))
                );
            }
            exit(1);
        }
        result.steps
    }
}
