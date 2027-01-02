//! The worker owns the borrowed code buffer, VM and mutable stacks together.
//! Joining it drops the whole graph without self-references in the public API.
use crate::{
    cli_diag,
    engine::{Runner, Symbols},
    files::LIMIT,
    host, Fallible, Grants,
};
#[cfg(feature = "bytecode")]
use rustic_script::bytecode as bc;
use rustic_script::{check::*, diag::*, machine, platform::*, *};
use std::{
    mem::size_of,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc::{sync_channel, Receiver, SyncSender},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
};

const MAX_FUEL: u64 = 10_000_000;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Engine {
    #[default]
    Ast,
    /// Explicit selection. Preparation fails if the feature is missing.
    Bytecode,
}

/// Optional live handle gauge. Pass a clone in calls you want to observe.
#[derive(Clone, Default)]
pub struct ResourceProbe(pub(crate) Arc<AtomicUsize>);
impl ResourceProbe {
    pub fn live(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}

/// Inputs are moved into one invocation. File grants default to none.
/// Numeric arguments are flattened in the core ABI (low word first).
pub struct Call {
    pub slots: Vec<u64>,
    pub args: Vec<String>,
    pub stdin: String,
    pub grants: Grants,
    pub probe: Option<ResourceProbe>,
    pub fuel: u64,
    #[cfg(feature = "bigint")]
    pub integers: crate::IntegerLimits,
}
impl Default for Call {
    fn default() -> Self {
        Self {
            slots: vec![],
            args: vec![],
            stdin: String::new(),
            grants: Grants::default(),
            probe: None,
            fuel: MAX_FUEL,
            #[cfg(feature = "bigint")]
            integers: crate::IntegerLimits::default(),
        }
    }
}
#[derive(Debug)]
pub struct Completed {
    pub version: u64,
    pub code: u8,
    pub stdout: String,
    pub stderr: String,
    pub values: Vec<u64>,
    /// Engine-specific units.
    pub steps: u64,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ticket(u64);
#[derive(Debug)]
pub struct Request {
    pub ticket: Ticket,
    pub function: u16,
    pub arguments: Vec<u64>,
    pub reply_slots: usize,
    pub version: u64,
}
#[derive(Debug)]
pub enum Event {
    Host(Request),
    Done(Completed),
}

/// Byte counts cover the major live buffers. They exclude the thread stack,
/// allocator overhead, temporary diagnostics and caller-owned data.
#[derive(Clone, Copy, Default, Debug)]
pub struct Stats {
    pub version: u64,
    pub checks: u64,
    pub generations: u64,
    pub compiler_bytes: usize,
    pub retained_compiler_bytes: usize,
    pub code_bytes: usize,
    pub runtime_bytes: usize,
    pub source_bytes: usize,
    pub suspended: bool,
}
impl Stats {
    pub fn retained_bytes(&self) -> usize {
        self.retained_compiler_bytes + self.code_bytes + self.runtime_bytes + self.source_bytes
    }
}
enum Action {
    Call(Call),
    Start(Vec<u64>, u64),
    Reply(Vec<u64>),
    Cancel,
}
type Response = Fallible<Event>;
struct Worker {
    tx: Option<SyncSender<Action>>,
    rx: Receiver<Response>,
    thread: Option<JoinHandle<()>>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(worker) = self.thread.take() {
            let _ = worker.join();
        }
    }
}
/// One active program. No disk cache, ambient stdin or implicit engine switch.
/// Use `prepare` with the automation API or `with_host` for explicit suspensions.
pub struct Session {
    worker: Worker,
    engine: Engine,
    entry: String,
    external: Option<&'static HostDef>,
    stats: Stats,
    ticket: Option<Ticket>,
}
impl Session {
    pub fn prepare(source: &str, entry: &str, engine: Engine) -> Fallible<Self> {
        Self::open(source, entry, engine, None, 1)
    }
    /// Use a fixed custom host definition with numeric parameters and replies.
    pub fn with_host(
        source: &str,
        entry: &str,
        engine: Engine,
        api: &'static HostDef,
    ) -> Fallible<Self> {
        Self::open(source, entry, engine, Some(api), 1)
    }
    fn open(
        source: &str,
        entry: &str,
        engine: Engine,
        external: Option<&'static HostDef>,
        version: u64,
    ) -> Fallible<Self> {
        if engine == Engine::Bytecode && !cfg!(feature = "bytecode") {
            return Err("bytecode requires --features bytecode".into());
        }
        if source.len() > LIMIT || entry.is_empty() || entry.len() > LIMIT {
            return Err("invalid entry or source size".into());
        }
        if let Some(api) = external {
            if !api.structs.is_empty()
                || api.fns.iter().any(|f| {
                    f.params.iter().any(|p| !scalar(p.kind))
                        || !(scalar(f.ret.kind) || f.ret.kind == TY_UNIT)
                })
            {
                return Err("custom hosts require numeric signatures".into());
            }
        }
        let (send, commands) = sync_channel(1);
        let (responses, rx) = sync_channel(1);
        let (ready, init) = sync_channel(1);
        let name = entry.to_owned();
        let text = source.to_owned();
        let thread = thread::Builder::new()
            .name("rustic-session".into())
            .stack_size(32 * 1024 * 1024)
            .spawn(move || {
                let channel = Channel {
                    commands,
                    responses,
                    ready,
                    version,
                    external,
                };
                if let Err(e) = prepare(&channel, &text, &name, engine) {
                    let _ = channel.ready.send(Err(e));
                }
            })
            .map_err(|e| e.to_string())?;
        let worker = Worker {
            tx: Some(send),
            rx,
            thread: Some(thread),
        };
        let stats = init.recv().map_err(|_| "preparation worker stopped")??;
        Ok(Self {
            worker,
            engine,
            entry: entry.to_owned(),
            external,
            stats,
            ticket: None,
        })
    }
    pub fn engine(&self) -> Engine {
        self.engine
    }
    pub fn stats(&self) -> Stats {
        self.stats
    }
    fn idle(&self) -> Fallible<()> {
        if self.ticket.is_some() {
            Err("a host request is pending".into())
        } else {
            Ok(())
        }
    }
    /// The old worker remains available until its replacement is ready.
    pub fn reload(&mut self, source: &str) -> Fallible<u64> {
        self.idle()?;
        let version = self
            .stats
            .version
            .checked_add(1)
            .ok_or("version exhausted")?;
        let mut next = Self::open(source, &self.entry, self.engine, self.external, version)?;
        next.stats.checks += self.stats.checks;
        next.stats.generations += self.stats.generations;
        *self = next;
        Ok(version)
    }
    fn send(&mut self, cmd: Action) -> Response {
        let error = "session worker stopped";
        self.worker
            .tx
            .as_ref()
            .ok_or(error)?
            .send(cmd)
            .map_err(|_| error)?;
        let result = self.worker.rx.recv().map_err(|_| error)?;
        self.ticket = match &result {
            Ok(Event::Host(r)) => Some(r.ticket),
            _ => None,
        };
        self.stats.suspended = self.ticket.is_some();
        result
    }
    pub fn call(&mut self, call: Call) -> Fallible<Completed> {
        self.idle()?;
        if self.external.is_some() {
            return Err("use start for a custom host".into());
        }
        if call.args.len() > 128
            || call.args.iter().map(String::len).sum::<usize>() > LIMIT
            || call.stdin.len() > LIMIT
        {
            return Err("input or argument limit exceeded".into());
        }
        match self.send(Action::Call(call))? {
            Event::Done(out) => Ok(out),
            Event::Host(_) => unreachable!(),
        }
    }
    pub fn start(&mut self, slots: &[u64], fuel: u64) -> Fallible<Event> {
        self.idle()?;
        if self.external.is_none() {
            return Err("use call for the automation host".into());
        }
        if slots.len() > FRAME_MAX as usize {
            return Err("too many entry slots".into());
        }
        self.send(Action::Start(slots.to_vec(), fuel))
    }
    fn current(&self, id: Ticket) -> Fallible<()> {
        if self.ticket == Some(id) {
            Ok(())
        } else {
            Err("stale host request".into())
        }
    }
    /// Replies are single-use. A malformed reply ends the invocation.
    pub fn resume(&mut self, id: Ticket, reply: &[u64]) -> Fallible<Event> {
        self.current(id)?;
        if reply.len() > HOST_RET_MAX {
            self.cancel(id)?;
            return Err("too many reply slots".into());
        }
        self.send(Action::Reply(reply.to_vec()))
    }
    pub fn cancel(&mut self, id: Ticket) -> Fallible<()> {
        self.current(id)?;
        self.send(Action::Cancel).map(|_| ())
    }
}
struct Channel {
    commands: Receiver<Action>,
    responses: SyncSender<Response>,
    ready: SyncSender<Fallible<Stats>>,
    version: u64,
    external: Option<&'static HostDef>,
}
fn scalar(t: u16) -> bool {
    matches!(t, TY_BOOL..=TY_F64 | TY_F32)
}
fn valid(types: &[u16], mut args: &[u64]) -> bool {
    for &t in types {
        let n = if ty_is_128(t) { 2 } else { 1 };
        if args.len() < n {
            return false;
        }
        let v = args[0];
        if !match t {
            TY_BOOL => v <= 1,
            TY_F32 => v <= u32::MAX as u64,
            TY_F64 | TY_I128 | TY_U128 => true,
            _ => mask_to(v, t) == v,
        } {
            return false;
        }
        args = &args[n..];
    }
    args.is_empty()
}
fn diagnostic(src: &str, code: u16, pos: u32, reason: &str) -> String {
    let (line, col, _) = cli_diag::locate(src, pos);
    format!("error[S{code:04X}] at {line}:{col}: {reason}")
}

fn prepare(ch: &Channel, source: &str, name: &str, engine: Engine) -> Fallible<()> {
    let mut mem = Box::new(MEM_INIT);
    let mut chk = Box::new(CHK_INIT);
    let api = ch.external.unwrap_or(&host::API);
    let mut stats = Stats {
        version: ch.version,
        compiler_bytes: size_of::<Mem>() + size_of::<Chk>(),
        source_bytes: source.len() + name.len(),
        ..Stats::default()
    };
    stats.checks += 1;
    if !check_source(source, &mut mem, &mut chk, api) {
        let Some(&d) = mem.diags[..mem.diag_n].first() else {
            return Err("invalid source".into());
        };
        #[cfg(not(feature = "bigint"))]
        if ch.external.is_none() && crate::missing_bigint(source, &mem) {
            return Err(diagnostic(
                source,
                d.code,
                d.span.lo,
                "exact integers require --features bigint",
            ));
        }
        return Err(diagnostic(
            source,
            d.code,
            d.span.lo,
            &cli_diag::message(source, d),
        ));
    }
    let fi = fn_find_name(source, &mem, &chk, name);
    if fi == usize::MAX {
        return Err(format!("missing entry {name}"));
    }
    let mut params = Vec::new();
    let mut p = chk.fns[fi].first_param;
    while p != NODE_NIL {
        let t = chk.ty[p as usize];
        if !scalar(t) {
            return Err("entry parameters must be numeric or bool".into());
        }
        params.push(t);
        p = mem.node(p).link;
    }
    let context = Entry {
        ch,
        source,
        name,
        fi,
        params,
    };
    match engine {
        Engine::Ast => {
            stats.retained_compiler_bytes = stats.compiler_bytes;
            stats.runtime_bytes = size_of::<Instance>();
            let mut instance = Box::new(INSTANCE_INIT);
            context.serve(Symbols::Ast(&mem, &chk), Runner::Ast(&mut instance), stats);
        }
        #[cfg(feature = "bytecode")]
        Engine::Bytecode => {
            let mut code = vec![bc::EMPTY; bc::code_capacity(&mem, &chk)];
            let reserved = code.capacity() * size_of::<bc::Instruction>();
            let program = bc::compile(&mem, &chk, api, &mut code).map_err(|e| {
                let (l, c, _) = cli_diag::locate(source, e.lo);
                format!("bytecode at {l}:{c}: {}", e.reason)
            })?;
            stats.generations += 1;
            let mut entries = vec![STR_NONE; chk.str_n];
            let mut bytes = vec![0; chk.pool_n];
            stats.code_bytes = reserved + entries.len() * size_of::<StrEntry>() + bytes.len();
            let strings = bc::Strings::copy_from(&chk, &mut entries, &mut bytes)
                .ok_or("string table capacity")?;
            drop((mem, chk));
            let mut stacks = Box::new(bc::STACKS_INIT);
            stats.runtime_bytes = size_of::<bc::Stacks>() + size_of::<bc::Vm>();
            context.serve(
                Symbols::Detached(&[], strings),
                Runner::Bytecode(bc::Vm::new(&program, &mut stacks)),
                stats,
            );
        }
        #[cfg(not(feature = "bytecode"))]
        Engine::Bytecode => return Err("bytecode unavailable".into()),
    }
    Ok(())
}
struct Entry<'a> {
    ch: &'a Channel,
    source: &'a str,
    name: &'a str,
    fi: usize,
    params: Vec<u16>,
}
impl Entry<'_> {
    fn serve(&self, symbols: Symbols<'_>, mut runner: Runner<'_>, stats: Stats) {
        if self.ch.ready.send(Ok(stats)).is_err() {
            return;
        }
        let mut fuel = 0;
        let mut pending = None;
        while let Ok(action) = self.ch.commands.recv() {
            let result = match action {
                Action::Call(call) => self.invoke(&symbols, &mut runner, call),
                Action::Start(slots, budget) => {
                    fuel = budget;
                    self.check(&slots, budget).and_then(|_| {
                        let state = match &mut runner {
                            Runner::Ast(inst) => {
                                let (mem, chk) = ast(&symbols);
                                machine::start(mem, chk, inst, self.fi, &slots, fuel)
                            }
                            #[cfg(feature = "bytecode")]
                            Runner::Bytecode(vm) => vm.start(self.fi, &slots, fuel),
                        };
                        self.event(&symbols, &runner, state, fuel, &mut pending)
                    })
                }
                Action::Reply(slots) => {
                    let ty = pending.take().expect("checked ticket");
                    let layout = if ty == TY_UNIT {
                        &[][..]
                    } else {
                        std::slice::from_ref(&ty)
                    };
                    if !valid(layout, &slots) {
                        Err("invalid host reply".into())
                    } else {
                        let state = match &mut runner {
                            Runner::Ast(inst) => {
                                let (mem, chk) = ast(&symbols);
                                machine::resume(mem, chk, inst, &slots)
                            }
                            #[cfg(feature = "bytecode")]
                            Runner::Bytecode(vm) => vm.resume(&slots),
                        };
                        self.event(&symbols, &runner, state, fuel, &mut pending)
                    }
                }
                Action::Cancel => {
                    pending = None;
                    Ok(Event::Done(self.done(vec![], 0)))
                }
            };
            if self.ch.responses.send(result).is_err() {
                return;
            }
        }
    }
    fn check(&self, args: &[u64], fuel: u64) -> Fallible<()> {
        if fuel > MAX_FUEL {
            return Err("execution budget exceeds limit".into());
        }
        if !valid(&self.params, args) {
            return Err("invalid entry arguments".into());
        }
        Ok(())
    }
    fn done(&self, values: Vec<u64>, steps: u64) -> Completed {
        Completed {
            version: self.ch.version,
            steps,
            values,
            code: 0,
            stdout: String::new(),
            stderr: String::new(),
        }
    }
    fn invoke(&self, symbols: &Symbols<'_>, runner: &mut Runner<'_>, call: Call) -> Response {
        self.check(&call.slots, call.fuel)?;
        let mut host = host::Host::new(symbols, call.grants, call.args);
        host.input = Some(call.stdin);
        host.observe(call.probe);
        #[cfg(feature = "bigint")]
        {
            host.numbers = host::bigint::Budget::new(call.integers);
        }
        let status = match runner {
            Runner::Ast(inst) => {
                let (mem, chk) = ast(symbols);
                rustic_script::call(
                    self.source,
                    mem,
                    chk,
                    inst,
                    &mut host,
                    self.name,
                    &call.slots,
                    call.fuel,
                )
            }
            #[cfg(feature = "bytecode")]
            Runner::Bytecode(vm) => vm.call(self.fi, &call.slots, call.fuel, &mut host),
        };
        if status != SR_OK {
            return Err(self.trap(symbols, runner, host.failure.as_deref()));
        }
        let (code, stdout, stderr) = host.capture()?;
        let mut result = self.done(runner.result().to_vec(), call.fuel - remaining(runner));
        result.code = code;
        result.stdout = stdout;
        result.stderr = stderr;
        Ok(Event::Done(result))
    }
    fn event(
        &self,
        symbols: &Symbols<'_>,
        runner: &Runner<'_>,
        state: u16,
        fuel: u64,
        pending: &mut Option<u16>,
    ) -> Response {
        match state {
            RAN_DONE => Ok(Event::Done(
                self.done(runner.result().to_vec(), fuel - remaining(runner)),
            )),
            RAN_HOST => {
                let (function, args, n) = match runner {
                    Runner::Ast(i) => (i.host_id, i.host_arg_slots(), i.host_ret as usize),
                    #[cfg(feature = "bytecode")]
                    Runner::Bytecode(vm) => vm.request().ok_or("missing request")?,
                };
                static NEXT: Mutex<u64> = Mutex::new(0);
                let id = {
                    let mut n = NEXT.lock().map_err(|_| "ticket lock poisoned")?;
                    *n = n.checked_add(1).ok_or("ticket space exhausted")?;
                    *n
                };
                *pending = Some(
                    self.ch.external.expect("custom host").fns[function as usize]
                        .ret
                        .kind,
                );
                Ok(Event::Host(Request {
                    function,
                    arguments: args.to_vec(),
                    reply_slots: n,
                    ticket: Ticket(id),
                    version: self.ch.version,
                }))
            }
            _ => Err(self.trap(symbols, runner, None)),
        }
    }
    fn trap(&self, symbols: &Symbols<'_>, runner: &Runner<'_>, failure: Option<&str>) -> String {
        let (code, lo, msg) = match runner {
            Runner::Ast(i) => (i.trap_code, i.trap_lo, i.trap_msg),
            #[cfg(feature = "bytecode")]
            Runner::Bytecode(vm) => (vm.trap.code, vm.trap.span.lo, vm.trap_msg),
        };
        let mut text = diagnostic(
            self.source,
            code,
            lo,
            failure.unwrap_or_else(|| diag_text(code)),
        );
        if code == E_T_ASSERT && msg != NODE_NIL {
            text.push_str(": ");
            text.push_str(&String::from_utf8_lossy(symbols.bytes(msg)));
        }
        text
    }
}
fn ast<'a>(symbols: &Symbols<'a>) -> (&'a Mem, &'a Chk) {
    match symbols {
        Symbols::Ast(m, c) => (m, c),
        #[cfg(feature = "bytecode")]
        Symbols::Detached(..) => unreachable!(),
    }
}
fn remaining(runner: &Runner<'_>) -> u64 {
    match runner {
        Runner::Ast(i) => i.fuel,
        #[cfg(feature = "bytecode")]
        Runner::Bytecode(vm) => vm.remaining(),
    }
}
