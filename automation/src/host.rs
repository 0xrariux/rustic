//! Run-scoped resources. Only the current invocation can resolve a handle.
use crate::{
    engine::Symbols,
    files::{self, Grants, LIMIT},
    formats, Fallible,
};
use rustic_script::{check::*, platform::*};
use serde_json::Value;
use std::{
    cell::Cell,
    collections::BTreeMap,
    hash::{BuildHasher, RandomState},
    io::{self, Write},
};

#[cfg(feature = "inspection")]
mod bounded;
const SHIFT: u32 = 20;
const MASK: u64 = (1 << SHIFT) - 1;
#[cfg(feature = "inspection")]
const CELLS: HostTy = ht_struct("Cells");
#[cfg(feature = "inspection")]
const TABLE: HostTy = ht_struct("Table");
#[cfg(feature = "inspection")]
const SPOOL: HostTy = ht_struct("Spool");
#[cfg(feature = "inspection")]
const WRITER: HostTy = ht_struct("Writer");
const MAX_SLOTS: usize = 32768;
const MAX_STORAGE: usize = 8 * LIMIT;
const WORK: usize = 32 * LIMIT;

const fn resource(name: &'static str) -> HostStructDef {
    const FIELDS: &[HostField] = &[HostField {
        name: "token",
        ty: ht(TY_U64),
    }];
    HostStructDef {
        name,
        fields: FIELDS,
    }
}
const READER: HostTy = ht_struct("Reader");
const TEXT: HostTy = ht_struct("Text");
const ROWS: HostTy = ht_struct("Rows");
const JSON: HostTy = ht_struct("Json");
const INT: HostTy = ht(TY_I64);
const SIZE: HostTy = ht(TY_USIZE);
const FLOAT: HostTy = ht(TY_F64);
const STR: HostTy = ht(TY_STR);
const BOOL: HostTy = ht(TY_BOOL);
const UNIT: HostTy = ht(TY_UNIT);

#[cfg(feature = "bigint")]
pub mod bigint;
#[cfg(feature = "bigint")]
const BIG: HostTy = ht_struct("Big");
#[cfg(feature = "bigint")]
const WIDE: HostTy = ht(TY_I128);
#[cfg(feature = "bigint")]
const UNSIGNED: HostTy = ht(TY_U128);

// Keep feature-gated names and signatures in the same order as the dispatch keys.
macro_rules! api {
    ($($name:ident($($arg:ident),*) -> $ret:ident;)*
     @bigint $($num:ident($($param:ident),*) -> $result:ident;)*
     @inspect $($extra:ident($($key:ident),*) -> $val:ident;)*
     @shared $($map:ident($($id:ident),*) -> $ty:ident;)*
     @build $($act:ident($($input:ident),*) -> $output:ident;)*) => {
        #[allow(non_camel_case_types)]
        #[derive(Clone,Copy)]
        enum Op { $(#[cfg(feature="inspection")] $extra,)* $($name,)* $(#[cfg(feature="bigint")] $num,)* $(#[cfg(any(feature="macos-build",feature="inspection"))] $map,)* $(#[cfg(feature="macos-build")] $act,)* }
        const OPS:&[Op]=&[$(Op::$name,)* $(#[cfg(feature="bigint")] Op::$num,)* $(#[cfg(feature="macos-build")] Op::$map,)* $(#[cfg(feature="macos-build")] Op::$act,)*];
        #[cfg(feature="inspection")]
        const INSPECT_OPS:&[Op]=&[$(Op::$name,)* $(Op::$num,)* $(Op::$map,)* $(Op::$extra,)*];
        #[cfg(feature="inspection")]
        pub static INSPECT_API:HostDef=HostDef{
            structs:&[resource("Text"),resource("Rows"),resource("Json"),resource("Reader"),resource("Big"),resource("Table"),resource("Spool"),resource("Writer"),resource("Cells")],
            fns:&[$(HostFnDef{name:stringify!($name),params:&[$($arg,)*],ret:$ret},)*
                  $(HostFnDef{name:stringify!($num),params:&[$($param,)*],ret:$result},)*
                  $(HostFnDef{name:stringify!($map),params:&[$($id,)*],ret:$ty},)*
                  $(HostFnDef{name:stringify!($extra),params:&[$($key,)*],ret:$val},)*],
        };
        #[cfg(not(feature="bigint"))]
        pub const OPTIONAL_NAMES: &[&str] = &["Big", $(stringify!($num),)*];
        #[cfg(feature="devtools")]
        pub static BASIC:HostDef=HostDef{
            structs:&[resource("Text"),resource("Rows"),resource("Json"),resource("Reader")],
            fns:&[$(HostFnDef{name:stringify!($name),params:&[$($arg,)*],ret:$ret},)*],
        };
        pub static API:HostDef=HostDef{
            structs:&[resource("Text"),resource("Rows"),resource("Json"),resource("Reader"),
                      #[cfg(feature="bigint")] resource("Big")],
            fns:&[$(HostFnDef{name:stringify!($name),params:&[$($arg,)*],ret:$ret},)*
                  $(#[cfg(feature="bigint")] HostFnDef{name:stringify!($num),params:&[$($param,)*],ret:$result},)*],
        };
        #[cfg(feature="macos-build")]
        pub static BUILD_API:HostDef=HostDef{
            structs:&[resource("Text"),resource("Rows"),resource("Json"),resource("Reader"),
                      #[cfg(feature="bigint")] resource("Big")],
            fns:&[$(HostFnDef{name:stringify!($name),params:&[$($arg,)*],ret:$ret},)*
                  $(#[cfg(feature="bigint")] HostFnDef{name:stringify!($num),params:&[$($param,)*],ret:$result},)*
                  $(HostFnDef{name:stringify!($map),params:&[$($id,)*],ret:$ty},)*
                  $(HostFnDef{name:stringify!($act),params:&[$($input,)*],ret:$output},)*],
        };
    }
}
api! {
    arg_count()->SIZE;
    arg(SIZE)->TEXT;
    stdin_text()->TEXT;
    read_file(STR)->TEXT;
    write_file(STR,TEXT)->UNIT;
    stdout(TEXT)->UNIT;
    stderr(TEXT)->UNIT;
    status(SIZE)->UNIT;
    text(STR)->TEXT;
    push(TEXT,STR)->UNIT;
    append(TEXT,TEXT)->UNIT;
    same(TEXT,STR)->BOOL;
    starts(TEXT,STR)->BOOL;
    equal(TEXT,TEXT)->BOOL;
    trim(TEXT)->TEXT;
    byte_len(TEXT)->SIZE;
    char_len(TEXT)->SIZE;
    char_at(TEXT,SIZE)->SIZE;
    substr(TEXT,SIZE,SIZE)->TEXT;
    valid_int(TEXT)->BOOL;
    integer(TEXT)->INT;
    decimal(INT)->TEXT;
    rounded(FLOAT,SIZE)->TEXT;
    float_text(FLOAT)->TEXT;
    lines(TEXT)->ROWS;
    csv_rows(TEXT)->ROWS;
    row_count(ROWS)->SIZE;
    columns(ROWS,SIZE)->SIZE;
    field(ROWS,SIZE,SIZE)->TEXT;
    toml_string(TEXT,STR,STR)->TEXT;
    json_quote(TEXT)->TEXT;
    json_parse(TEXT)->JSON;
    json_key(JSON,STR)->JSON;
    json_item(JSON,SIZE)->JSON;
    json_count(JSON)->SIZE;
    json_i64(JSON)->INT;
    json_float(JSON)->FLOAT;
    json_fractional(JSON)->BOOL;
    json_string(JSON)->TEXT;
    json_bool(JSON)->BOOL;
    json_null(JSON)->BOOL;
    reader_open(STR,STR)->READER;
    reader_next(READER)->SIZE;
    reader_block(READER)->TEXT;
    reader_close(READER)->UNIT;
    @bigint
    big_parse(TEXT)->BIG;
    big_json(JSON)->BIG;
    big_text(BIG)->TEXT;
    big_from_i128(WIDE)->BIG;
    big_from_u128(UNSIGNED)->BIG;
    big_i128(BIG)->WIDE;
    big_u128(BIG)->UNSIGNED;
    big_cmp(BIG,BIG)->INT;
    big_add(BIG,BIG)->BIG;
    big_sub(BIG,BIG)->BIG;
    big_mul(BIG,BIG)->BIG;
    big_div(BIG,BIG)->BIG;
    big_rem(BIG,BIG)->BIG;
    @inspect
    dec_add(TEXT,TEXT)->TEXT;
    dec_sub(TEXT,TEXT)->TEXT;
    dec_mul(TEXT,TEXT)->TEXT;
    dec_div(TEXT,TEXT)->TEXT;
    dec_cmp(TEXT,TEXT)->INT;
    dec_round(TEXT,SIZE)->TEXT;
    dec_ceil(TEXT)->TEXT;
    json_equal(JSON,JSON)->BOOL;
    tree_read(STR,TEXT)->TEXT;
    tree_list(STR,STR,STR)->ROWS;
    tree_file(STR,TEXT)->BOOL;
    sha256_lines(STR,TEXT)->ROWS;
    byte_matches(STR,TEXT,STR)->SIZE;
    captures(TEXT,STR)->ROWS;
    repo_head(STR)->TEXT;
    repo_changes(STR)->JSON;
    replace_text(TEXT,STR,STR)->TEXT;
    separated(TEXT,STR)->ROWS;
    table_new()->TABLE;
    table_cell(TABLE,SIZE,SIZE)->TEXT;
    table_get(TABLE,SIZE,SIZE)->SIZE;
    table_set(TABLE,SIZE,SIZE,SIZE)->UNIT;
    table_index(TABLE,TEXT,SIZE)->SIZE;
    spool_new()->SPOOL;
    spool_push(SPOOL,STR)->UNIT;
    spool_append(SPOOL,TEXT)->UNIT;
    spool_copy(SPOOL,SPOOL)->UNIT;
    spool_equal(SPOOL,SPOOL)->BOOL;
    spool_emit(SPOOL)->UNIT;
    writer_open(STR)->WRITER;
    writer_spool(WRITER,SPOOL)->UNIT;
    writer_commit(WRITER)->UNIT;
    cells_new()->CELLS;
    cells_has(CELLS,SIZE)->BOOL;
    cells_view(CELLS,SIZE)->TEXT;
    cells_put(CELLS,SIZE,TEXT)->UNIT;
    cells_take(CELLS,SIZE)->TEXT;
    cells_swap(CELLS,SIZE,SIZE)->UNIT;
    @shared
    object_keys(JSON)->ROWS;
    object_get(JSON,TEXT)->JSON;
    object_has(JSON,STR)->BOOL;
    @build
    build_preview()->BOOL;
    toml_object(TEXT)->JSON;
    cargo_sources()->ROWS;
    checkout_clean(STR,SIZE,TEXT)->BOOL;
    git_revision()->TEXT;
    cargo_tests(STR,TEXT,STR,STR)->TEXT;
    cargo_binary(STR,TEXT,BOOL)->JSON;
    bundle_begin(STR)->UNIT;
    plist_text(STR,TEXT)->UNIT;
    plist_bool(STR,BOOL)->UNIT;
    bundle_field(STR,TEXT)->UNIT;
    bundle_copy(STR,STR)->UNIT;
    bundle_icon(STR,STR)->UNIT;
    bundle_seal()->UNIT;
}

// Find UTF-8 boundaries without accumulating a growing String. An owned
// result then reserves only its actual length, including for large slices.
fn character_range(s: &str, begin: usize, end: usize) -> Fallible<&str> {
    if begin > end || end > s.len() {
        return Err("substring out of range".into());
    }
    let mut chars = s.chars();
    if begin > 0 && chars.nth(begin - 1).is_none() {
        return Err("substring out of range".into());
    }
    let tail = chars.as_str();
    if end > begin && chars.nth(end - begin - 1).is_none() {
        return Err("substring out of range".into());
    }
    Ok(&tail[..tail.len() - chars.as_str().len()])
}

enum Data {
    #[cfg(feature = "inspection")]
    Table(Box<bounded::Table>),
    #[cfg(feature = "inspection")]
    Cells {
        entries: Vec<u64>,
        empty: u64,
    },
    #[cfg(feature = "inspection")]
    Moved,
    #[cfg(feature = "inspection")]
    Spool(bounded::Spool),
    #[cfg(feature = "inspection")]
    Writer,
    #[cfg(feature = "bigint")]
    Big(num_bigint::BigInt),
    Reader,
    Block(String),
    Text(String),
    Rows(Vec<Vec<String>>),
    Object(BTreeMap<String, u64>),
    Array(Vec<u64>),
    Scalar(Value),
}

// Values allocated while processing one block expire together. Objects created
// before the first advance (including output accumulators) keep their identity.
struct Window {
    mark: usize,
    tag: u64,
    saved: usize,
    work: Cell<usize>,
}
struct Cursor {
    id: u64,
    stream: crate::reader::Reader<std::fs::File>,
    current: Option<u64>,
}
struct Arena {
    #[cfg(feature = "inspection")]
    bounded: bounded::State,
    slot_limit: usize,
    window: Option<Window>,
    generation: u64,
    stream_work: Cell<usize>,
    probe: Option<crate::ResourceProbe>,
    tag: u64,
    slots: Vec<Data>,
    work: Cell<usize>,
    storage: usize,
}
impl Drop for Arena {
    fn drop(&mut self) {
        if let Some(p) = &self.probe {
            let count = self.slots.len();
            #[cfg(feature = "inspection")]
            let count = count + self.bounded.pinned.len();
            p.0.fetch_sub(count, std::sync::atomic::Ordering::Relaxed);
        }
    }
}
impl Arena {
    fn new() -> Self {
        // Each run, including a new process, gets a fresh arena namespace.
        let id = RandomState::new().hash_one("rustic-auto");
        Self {
            tag: id << SHIFT,
            #[cfg(feature = "inspection")]
            bounded: Default::default(),
            slot_limit: MAX_SLOTS,
            generation: 0,
            window: None,
            stream_work: Cell::new(512 * LIMIT),
            probe: None,
            slots: Vec::new(),
            work: Cell::new(WORK),
            storage: MAX_STORAGE,
        }
    }
    fn begin_block(&mut self, len: usize) {
        self.generation += 1;
        self.window = Some(Window {
            tag: self.tag ^ (self.generation << SHIFT),
            mark: self.slots.len(),
            saved: self.storage,
            work: Cell::new((len * 64 + 8192).min(2 * LIMIT)),
        });
    }
    fn end_block(&mut self) {
        if let Some(w) = self.window.take() {
            if let Some(p) = &self.probe {
                p.0.fetch_sub(
                    self.slots.len() - w.mark,
                    std::sync::atomic::Ordering::Relaxed,
                );
            }
            self.slots.truncate(w.mark);
            self.storage = w.saved;
        }
    }
    fn tag_for(&self, index: usize) -> u64 {
        match &self.window {
            Some(w) if index >= w.mark => w.tag,
            _ => self.tag,
        }
    }
    fn charge(&self, mut n: usize) -> Fallible<()> {
        if let Some(w) = &self.window {
            let from_block = n.min(w.work.get()).min(self.stream_work.get());
            w.work.set(w.work.get() - from_block);
            self.stream_work.set(self.stream_work.get() - from_block);
            n -= from_block;
        }
        self.work.set(
            self.work
                .get()
                .checked_sub(n)
                .ok_or("host work limit exceeded")?,
        );
        Ok(())
    }
    fn store(&mut self, d: Data, bytes: usize) -> Fallible<u64> {
        if self.slots.len() >= self.slot_limit {
            return Err("resource count exceeded".into());
        }
        self.storage = self
            .storage
            .checked_sub(bytes)
            .ok_or("resource storage exceeded")?;
        self.slots.push(d);
        if let Some(p) = &self.probe {
            p.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        Ok(self.tag_for(self.slots.len() - 1) | self.slots.len() as u64)
    }
    fn add(&mut self, s: String) -> Fallible<u64> {
        let len = s.len();
        self.charge(len)?;
        self.store(Data::Text(s), len)
    }
    fn index(&self, id: u64) -> Fallible<usize> {
        let index = (id & MASK) as usize;
        #[cfg(feature = "inspection")]
        if index > bounded::PIN
            && index <= bounded::PIN + self.bounded.pinned.len()
            && id & !MASK == self.tag
        {
            if matches!(self.bounded.pinned[index - bounded::PIN - 1], Data::Moved) {
                return Err("expired Text".into());
            }
            return Ok(index - 1);
        }
        if index == 0 || index > self.slots.len() || id & !MASK != self.tag_for(index - 1) {
            return Err("invalid or expired handle".into());
        }
        #[cfg(feature = "inspection")]
        if matches!(self.slots[index - 1], Data::Moved) {
            return Err("expired Text".into());
        }
        Ok(index - 1)
    }
    fn get(&self, id: u64) -> Fallible<&Data> {
        let i = self.index(id)?;
        #[cfg(feature = "inspection")]
        if i >= bounded::PIN {
            return Ok(&self.bounded.pinned[i - bounded::PIN]);
        }
        Ok(&self.slots[i])
    }
    fn string(&self, id: u64) -> Fallible<&str> {
        match self.get(id)? {
            Data::Text(s) | Data::Block(s) => {
                self.charge(s.len())?;
                Ok(s)
            }
            _ => Err("expected Text".into()),
        }
    }
    fn extend(&mut self, id: u64, s: &str) -> Fallible<()> {
        let index = self.index(id)?;
        #[cfg(feature = "inspection")]
        if index >= bounded::PIN
            && !matches!(self.bounded.pinned[index - bounded::PIN], Data::Text(_))
        {
            return Err("read-only Text".into());
        }
        self.charge(s.len())?;
        self.storage = self
            .storage
            .checked_sub(s.len())
            .ok_or("resource storage exceeded")?;
        #[cfg(feature = "inspection")]
        if index >= bounded::PIN {
            self.bounded.account(s.len())?;
            if let Some(w) = &mut self.window {
                w.saved -= s.len();
            }
            let Data::Text(t) = &mut self.bounded.pinned[index - bounded::PIN] else {
                unreachable!()
            };
            t.push_str(s);
            return Ok(());
        }
        match &mut self.slots[index] {
            Data::Text(t) => {
                if let Some(w) = &mut self.window {
                    if index < w.mark {
                        w.saved -= s.len();
                    }
                }
                t.push_str(s);
                Ok(())
            }
            _ => Err("expected Text".into()),
        }
    }
    fn rows(&self, id: u64) -> Fallible<&[Vec<String>]> {
        match self.get(id)? {
            Data::Rows(t) => Ok(t),
            _ => Err("expected Rows".into()),
        }
    }
    fn row(&self, id: u64, r: usize) -> Fallible<&[String]> {
        Ok(self.rows(id)?.get(r).ok_or("row out of range")?)
    }
    fn json(&mut self, v: Value) -> Fallible<u64> {
        // Flatten once. Indexing never clones a subtree.
        let d = match v {
            Value::Object(m) => {
                let mut out = BTreeMap::new();
                for (k, v) in m {
                    out.insert(k, self.json(v)?);
                }
                Data::Object(out)
            }
            Value::Array(a) => {
                let mut out = Vec::new();
                for v in a {
                    out.push(self.json(v)?)
                }
                Data::Array(out)
            }
            v => Data::Scalar(v),
        };
        self.store(d, 32)
    }
    #[cfg(feature = "inspection")]
    fn json_equal(&self, a: u64, b: u64) -> Fallible<bool> {
        self.charge(32)?;
        Ok(match (self.get(a)?, self.get(b)?) {
            (Data::Scalar(x), Data::Scalar(y)) => x == y,
            (Data::Array(x), Data::Array(y)) if x.len() == y.len() => {
                for (u, v) in x.iter().zip(y) {
                    if !self.json_equal(*u, *v)? {
                        return Ok(false);
                    }
                }
                true
            }
            (Data::Object(x), Data::Object(y)) if x.len() == y.len() => {
                for (k, v) in x {
                    let Some(z) = y.get(k) else { return Ok(false) };
                    if !self.json_equal(*v, *z)? {
                        return Ok(false);
                    }
                }
                true
            }
            _ => false,
        })
    }
    fn scalar(&self, id: u64) -> Fallible<&Value> {
        match self.get(id)? {
            Data::Scalar(s) => Ok(s),
            _ => Err("expected a JSON scalar".into()),
        }
    }
}

pub struct Host<'a> {
    symbols: &'a Symbols<'a>,
    grants: Grants,
    cursor: Option<Cursor>,
    budget: crate::reader::Budget,
    args: Vec<String>,
    arena: Arena,
    #[cfg(feature = "bigint")]
    pub numbers: bigint::Budget,
    input_left: usize,
    output_left: usize,
    input_used: bool,
    pub(crate) input: Option<String>,
    pending: BTreeMap<String, String>,
    output: String,
    errors: String,
    code: u8,
    #[cfg(feature = "macos-build")]
    pub build: Option<crate::build::Build>,
    #[cfg(feature = "inspection")]
    pub inspection: Option<crate::inspect::Access>,
    #[cfg(feature = "inspection")]
    writer: Option<(u64, crate::replace::Transaction)>,
    pub failure: Option<String>,
}
impl<'a> Host<'a> {
    pub fn new(symbols: &'a Symbols<'a>, grants: Grants, args: Vec<String>) -> Self {
        Self {
            symbols,
            grants,
            cursor: None,
            budget: Default::default(),
            args,
            arena: Arena::new(),
            #[cfg(feature = "bigint")]
            numbers: bigint::Budget::default(),
            input_left: LIMIT,
            output_left: LIMIT,
            input_used: false,
            input: None,
            pending: BTreeMap::new(),
            output: String::new(),
            errors: String::new(),
            code: 0,
            #[cfg(feature = "macos-build")]
            build: None,
            #[cfg(feature = "inspection")]
            inspection: None,
            #[cfg(feature = "inspection")]
            writer: None,
            failure: None,
        }
    }

    pub(crate) fn observe(&mut self, probe: Option<crate::ResourceProbe>) {
        self.arena.probe = probe;
    }

    pub(crate) fn capture(self) -> Fallible<(u8, String, String)> {
        if self.code == 0 {
            files::publish(self.pending, || Ok(()))?;
            Ok((0, self.output, self.errors))
        } else {
            Ok((self.code, String::new(), self.errors))
        }
    }

    #[cfg(feature = "inspection")]
    pub(crate) fn enable_bounded(&mut self, stats: bool) {
        self.arena.bounded.enabled = true;
        self.arena.bounded.stats = stats;
        self.arena.slot_limit = bounded::SLOTS;
        self.arena.storage = bounded::STORAGE;
        self.arena.work.set(1024 * LIMIT);
        self.output_left = bounded::OUTPUT;
    }

    pub fn finish(self) -> Fallible<u8> {
        #[cfg(feature = "inspection")]
        self.arena.bounded.report(self.arena.storage);
        io::stderr()
            .write_all(self.errors.as_bytes())
            .map_err(|e| e.to_string())?;
        if self.code == 0 {
            #[cfg(feature = "inspection")]
            let state = if let Some((_, w)) = self.writer {
                let state = w.finish()?;
                if self.arena.bounded.stats {
                    eprintln!("writer={state}");
                }
                Some(state)
            } else {
                None
            };
            #[cfg(not(feature = "inspection"))]
            let state: Option<&str> = None;
            files::publish(self.pending, || {
                let mut out = io::stdout().lock();
                #[cfg(feature = "inspection")]
                self.arena.bounded.stdout.write_to(&mut out)?;
                out.write_all(self.output.as_bytes())
                    .and_then(|_| out.flush())
            })
            .map_err(|e| {
                if let Some(s) = state {
                    format!("writer={s}, stdout failed: {e}")
                } else {
                    e
                }
            })?;
        }
        #[cfg(feature = "macos-build")]
        if self.code == 0 {
            if let Some(build) = self.build {
                build.commit()?;
            }
        }
        Ok(self.code)
    }

    fn perform(&mut self, op: Op, a: &[u64], _ret: &mut [u64]) -> Fallible<u64> {
        use Op::*;
        let pool = &mut self.arena;
        pool.charge(128)?;
        let lit = |i: usize| {
            std::str::from_utf8(self.symbols.bytes(a[i] as u32))
                .map_err(|_| "invalid UTF-8 literal")
        };
        let idx = |i: usize| usize::try_from(a[i]).map_err(|_| "index out of range");
        #[cfg(feature = "macos-build")]
        macro_rules! authority {
            () => {
                self.build.as_mut().ok_or("no build authority")?
            };
        }
        #[cfg(feature = "inspection")]
        macro_rules! access {
            () => {
                self.inspection.as_mut().ok_or("no inspection authority")?
            };
        }
        let value = match op {
            arg_count => self.args.len() as u64,
            arg => pool.add(self.args.get(idx(0)?).ok_or("missing argument")?.clone())?,
            stdin_text => {
                if self.input_used {
                    return Err("stdin already consumed".into());
                }
                self.input_used = true;
                if let Some(s) = self.input.take() {
                    self.input_left = self
                        .input_left
                        .checked_sub(s.len())
                        .ok_or("input byte limit exceeded")?;
                    pool.add(s)?
                } else {
                    pool.add(files::bounded(io::stdin().lock(), &mut self.input_left)?)?
                }
            }
            read_file => pool.add(self.grants.read(lit(0)?, &mut self.input_left)?)?,
            reader_open => {
                if self.cursor.is_some() {
                    return Err("reader already open".into());
                }
                let mode = crate::reader::Policy::parse(lit(1)?)?;
                let name = lit(0)?;
                #[cfg(feature = "inspection")]
                let source = if self
                    .inspection
                    .as_ref()
                    .and_then(|s| s.destination.as_ref())
                    .is_some_and(|(target, _)| target == name)
                {
                    self.writer
                        .as_mut()
                        .ok_or("open writer before reading its destination")?
                        .1
                        .reader()?
                } else {
                    self.grants.stream(name)?
                };
                #[cfg(not(feature = "inspection"))]
                let source = self.grants.stream(name)?;
                let stream = crate::reader::Reader::new(source, mode);
                let id = pool.store(Data::Reader, 0)?;
                self.cursor = Some(Cursor {
                    id,
                    stream,
                    current: None,
                });
                id
            }
            reader_next | reader_block | reader_close => {
                let cursor = self
                    .cursor
                    .as_mut()
                    .filter(|c| c.id == a[0])
                    .ok_or("invalid or closed reader")?;
                if matches!(op, reader_block) {
                    cursor.current.ok_or("no current block")?
                } else {
                    pool.end_block();
                    if matches!(op, reader_close) {
                        self.cursor = None;
                        0
                    } else {
                        cursor.current = None;
                        let (kind, data) = cursor.stream.next(&mut self.budget)?;
                        if kind != 0 {
                            let n = data.len();
                            pool.begin_block(n);
                            cursor.current = Some(pool.store(Data::Block(data), n)?);
                        }
                        kind
                    }
                }
            }
            write_file | stdout | stderr => {
                let s = pool.string(a[a.len() - 1])?;
                self.output_left = self
                    .output_left
                    .checked_sub(s.len())
                    .ok_or("output byte limit exceeded")?;
                if matches!(op, write_file) {
                    let name = lit(0)?;
                    self.grants.writable(name)?;
                    if self.pending.insert(name.to_owned(), s.to_owned()).is_some() {
                        return Err("duplicate output".into());
                    }
                } else if matches!(op, stdout) {
                    #[cfg(feature = "inspection")]
                    if pool.bounded.enabled {
                        let j = pool.index(a[0])?;
                        let value = if j >= bounded::PIN {
                            &pool.bounded.pinned[j - bounded::PIN]
                        } else {
                            &pool.slots[j]
                        };
                        let (Data::Text(bytes) | Data::Block(bytes)) = value else {
                            unreachable!()
                        };
                        pool.bounded.stdout.append(bytes.as_bytes());
                        return Ok(0);
                    }
                    self.output.push_str(s)
                } else {
                    self.errors.push_str(s)
                }
                0
            }
            status => {
                self.code = u8::try_from(a[0]).map_err(|_| "expected exit code 0..255")?;
                0
            }
            text => pool.add(lit(0)?.to_owned())?,
            append => {
                let s = pool.string(a[1])?.to_owned();
                pool.extend(a[0], &s)?;
                0
            }
            push => {
                pool.extend(a[0], lit(1)?)?;
                0
            }
            same | starts => {
                let s = pool.string(a[0])?;
                let needle = lit(1)?;
                (if matches!(op, same) {
                    s == needle
                } else {
                    s.starts_with(needle)
                }) as u64
            }
            equal => (pool.string(a[0])? == pool.string(a[1])?) as u64,
            trim => pool.add(pool.string(a[0])?.trim().to_owned())?,
            byte_len => pool.string(a[0])?.len() as u64,
            char_len => pool.string(a[0])?.chars().count() as u64,
            char_at => pool
                .string(a[0])?
                .chars()
                .nth(idx(1)?)
                .ok_or("character index out of range")? as u64,
            substr => {
                let s = pool.string(a[0])?;
                let (begin, end) = (idx(1)?, idx(2)?);
                pool.add(character_range(s, begin, end)?.to_owned())?
            }
            valid_int => pool.string(a[0])?.parse::<i64>().is_ok() as u64,
            integer => pool
                .string(a[0])?
                .parse::<i64>()
                .map_err(|_| "expected i64")? as u64,
            decimal => pool.add((a[0] as i64).to_string())?,
            rounded => pool.add(formats::rounded(f64::from_bits(a[0]), idx(1)?)?)?,
            float_text => {
                let x = f64::from_bits(a[0]);
                if !x.is_finite() {
                    return Err("non-finite float".into());
                }
                pool.add(formats::float_text(x))?
            }
            lines | csv_rows => {
                let s = pool.string(a[0])?;
                let rows = if matches!(op, lines) {
                    formats::lines(s)?
                } else {
                    formats::csv(s)?
                };
                let cost = s.len() + 24 * rows.iter().map(|r| 1 + r.len()).sum::<usize>();
                pool.charge(cost)?;
                pool.store(Data::Rows(rows), cost)?
            }
            row_count => pool.rows(a[0])?.len() as u64,
            columns => pool.row(a[0], idx(1)?)?.len() as u64,
            field => pool.add(
                pool.row(a[0], idx(1)?)?
                    .get(idx(2)?)
                    .ok_or("column out of range")?
                    .clone(),
            )?,
            toml_string => {
                let s = pool.string(a[0])?;
                pool.charge(s.len() * 8)?;
                let t = s.parse::<toml::Table>().map_err(|_| "invalid TOML")?;
                let section = lit(1)?;
                let key = lit(2)?;
                let table = t
                    .get(section)
                    .ok_or_else(|| format!("missing TOML table {section:?}"))?
                    .as_table()
                    .ok_or("expected a TOML table")?;
                let setting = table
                    .get(key)
                    .ok_or_else(|| format!("missing TOML key \"{section}.{key}\""))?;
                pool.add(setting.as_str().ok_or("expected a TOML string")?.to_owned())?
            }
            json_quote => {
                pool.add(serde_json::to_string(pool.string(a[0])?).map_err(|e| e.to_string())?)?
            }
            json_parse => {
                let s = pool.string(a[0])?;
                pool.charge(s.len() * 4)?;
                let v =
                    serde_json::from_str::<Value>(s).map_err(|e| format!("invalid JSON: {e}"))?;
                pool.storage = pool
                    .storage
                    .checked_sub(s.len())
                    .ok_or("resource storage exceeded")?;
                pool.json(v)?
            }
            json_key => match pool.get(a[0])? {
                Data::Object(map) => *map
                    .get(lit(1)?)
                    .ok_or_else(|| format!("missing JSON key {:?}", lit(1).unwrap_or_default()))?,
                _ => return Err("expected JSON object".into()),
            },
            json_count | json_item => match pool.get(a[0])? {
                Data::Array(v) => {
                    if matches!(op, json_count) {
                        v.len() as u64
                    } else {
                        *v.get(idx(1)?).ok_or("array index out of range")?
                    }
                }
                _ => return Err("expected JSON array".into()),
            },
            json_i64 => pool.scalar(a[0])?.as_i64().ok_or("expected JSON i64")? as u64,
            json_float => {
                let v = pool.scalar(a[0])?;
                if let Some(n) = v.as_i64() {
                    if n.unsigned_abs() > 1 << 53 {
                        return Err("lossy integer conversion".into());
                    }
                } else if !v.is_f64() {
                    return Err("expected JSON float".into());
                }
                v.as_f64().ok_or("expected JSON float")?.to_bits()
            }
            json_fractional => pool.scalar(a[0])?.is_f64() as u64,
            json_string => pool.add(
                pool.scalar(a[0])?
                    .as_str()
                    .ok_or("expected JSON string")?
                    .to_owned(),
            )?,
            json_bool => pool
                .scalar(a[0])?
                .as_bool()
                .ok_or("expected JSON boolean")? as u64,
            json_null => match pool.get(a[0])? {
                Data::Scalar(v) => v.is_null() as u64,
                Data::Array(_) | Data::Object(_) => 0,
                _ => return Err("expected Json".into()),
            },
            #[cfg(feature = "inspection")]
            dec_add | dec_sub | dec_mul | dec_div => {
                use crate::decimal::Arithmetic::*;
                let kind = match op {
                    dec_add => Add,
                    dec_sub => Sub,
                    dec_mul => Mul,
                    _ => Div,
                };
                pool.charge(1024)?;
                pool.add(crate::decimal::apply(
                    kind,
                    pool.string(a[0])?,
                    pool.string(a[1])?,
                )?)?
            }
            #[cfg(feature = "inspection")]
            dec_cmp => crate::decimal::cmp(pool.string(a[0])?, pool.string(a[1])?)? as u64,
            #[cfg(feature = "inspection")]
            dec_round => pool.add(crate::decimal::quantize(
                pool.string(a[0])?,
                idx(1)?,
                false,
            )?)?,
            #[cfg(feature = "inspection")]
            dec_ceil => pool.add(crate::decimal::quantize(pool.string(a[0])?, 0, true)?)?,
            #[cfg(feature = "inspection")]
            writer_open => {
                let name = lit(0)?;
                let (_, create) = access!()
                    .destination
                    .as_ref()
                    .filter(|(p, _)| p == name)
                    .ok_or("writer denied")?;
                if self.writer.is_some() || self.cursor.is_some() {
                    return Err("open one writer outside a reader".into());
                }
                let tx = crate::replace::Transaction::begin(name, *create)?;
                let id = pool.store(Data::Writer, 0)?;
                self.writer = Some((id, tx));
                id
            }
            #[cfg(feature = "inspection")]
            writer_spool | writer_commit => {
                let (_, w) = self
                    .writer
                    .as_mut()
                    .filter(|(id, _)| *id == a[0])
                    .ok_or("invalid writer")?;
                if w.sealed() {
                    return Err("writer already sealed".into());
                }
                if matches!(op, writer_commit) {
                    w.seal()?;
                } else {
                    let data = pool.spool_ref(a[1])?;
                    self.output_left = self
                        .output_left
                        .checked_sub(data.len)
                        .ok_or("output byte limit exceeded")?;
                    pool.charge(data.len)?;
                    data.write_to(w).map_err(|e| e.to_string())?;
                }
                0
            }
            #[cfg(feature = "inspection")]
            cells_new | cells_has | cells_view | cells_put | cells_take | cells_swap => {
                if !self.inspection.as_ref().is_some_and(|s| s.collections) {
                    return Err("requires --collections".into());
                }
                pool.cells_op(op, a)?
            }
            #[cfg(feature = "inspection")]
            table_new | table_cell | table_get | table_set | table_index | spool_new
            | spool_push | spool_append | spool_copy | spool_equal | spool_emit => {
                let literal = if matches!(op, spool_push) {
                    lit(1)?
                } else {
                    ""
                };
                pool.bounded_op(op, a, literal, &mut self.output_left)?
            }
            #[cfg(feature = "inspection")]
            json_equal => pool.json_equal(a[0], a[1])? as u64,
            #[cfg(feature = "inspection")]
            tree_read => pool.add(
                String::from_utf8(access!().bytes(lit(0)?, pool.string(a[1])?)?)
                    .map_err(|_| "invalid UTF-8")?,
            )?,
            #[cfg(feature = "inspection")]
            tree_file => access!().regular(lit(0)?, pool.string(a[1])?)? as u64,
            #[cfg(feature = "inspection")]
            byte_matches => access!().binary_count(lit(0)?, pool.string(a[1])?, lit(2)?)? as u64,
            #[cfg(feature = "inspection")]
            repo_head => pool.add(access!().revision(lit(0)?)?)?,
            #[cfg(feature = "inspection")]
            repo_changes => pool.json(access!().changes(lit(0)?)?)?,
            #[cfg(feature = "inspection")]
            replace_text => {
                let s = pool.string(a[0])?;
                let from = lit(1)?;
                let to = lit(2)?;
                if from.is_empty()
                    || s.len()
                        .saturating_add(s.matches(from).count().saturating_mul(to.len()))
                        > LIMIT
                {
                    return Err("replacement limit".into());
                }
                pool.add(s.replace(from, to))?
            }
            #[cfg(feature = "inspection")]
            tree_list | sha256_lines | captures | separated => {
                let rows = match op {
                    tree_list => access!().list(lit(0)?, lit(1)?, lit(2)?)?,
                    sha256_lines => access!().digest(lit(0)?, pool.string(a[1])?)?,
                    captures => access!().captures(pool.string(a[0])?, lit(1)?)?,
                    _ => {
                        let [delim] = lit(1)?.as_bytes() else {
                            return Err("one byte delimiter required".into());
                        };
                        let s = pool.string(a[0])?;
                        if s.bytes().filter(|b| *b == *delim || *b == b'\n').count() > 32768 {
                            return Err("table limit".into());
                        }
                        csv::ReaderBuilder::new()
                            .delimiter(*delim)
                            .has_headers(false)
                            .from_reader(s.as_bytes())
                            .records()
                            .map(|r| {
                                r.map(|row| row.iter().map(str::to_owned).collect())
                                    .map_err(|e| e.to_string())
                            })
                            .collect::<Fallible<_>>()?
                    }
                };
                let size = rows.iter().flatten().map(|s| 32 + s.len()).sum();
                pool.charge(size)?;
                pool.store(Data::Rows(rows), size)?
            }
            #[cfg(feature = "macos-build")]
            build_preview => self.build.is_none() as u64,
            #[cfg(feature = "macos-build")]
            toml_object => {
                let value = toml::from_str::<Value>(pool.string(a[0])?)
                    .map_err(|_| "invalid build manifest")?;
                pool.json(value)?
            }
            #[cfg(any(feature = "inspection", feature = "macos-build"))]
            object_keys => {
                let Data::Object(m) = pool.get(a[0])? else {
                    return Err("expected object".into());
                };
                let rows = m.keys().map(|k| vec![k.clone()]).collect();
                pool.store(Data::Rows(rows), m.keys().map(|k| k.len() + 32).sum())?
            }
            #[cfg(any(feature = "inspection", feature = "macos-build"))]
            object_get => {
                let Data::Object(m) = pool.get(a[0])? else {
                    return Err("expected object".into());
                };
                *m.get(pool.string(a[1])?).ok_or("missing object key")?
            }
            #[cfg(any(feature = "inspection", feature = "macos-build"))]
            object_has => {
                let Data::Object(m) = pool.get(a[0])? else {
                    return Err("expected object".into());
                };
                m.contains_key(lit(1)?) as u64
            }
            #[cfg(feature = "macos-build")]
            cargo_sources => {
                let rows = authority!().sources()?;
                let size = rows.iter().flatten().map(|s| s.len() + 32).sum();
                pool.store(Data::Rows(rows), size)?
            }
            #[cfg(feature = "macos-build")]
            checkout_clean => authority!().checkout(lit(0)?, idx(1)?, pool.string(a[2])?)? as u64,
            #[cfg(feature = "macos-build")]
            git_revision => pool.add(authority!().revision()?)?,
            #[cfg(feature = "macos-build")]
            cargo_tests => {
                pool.add(authority!().tests(lit(0)?, pool.string(a[1])?, lit(2)?, lit(3)?)?)?
            }
            #[cfg(feature = "macos-build")]
            cargo_binary => {
                let info = authority!().binary(lit(0)?, pool.string(a[1])?, a[2] != 0)?;
                pool.json(info)?
            }
            #[cfg(feature = "macos-build")]
            bundle_begin => {
                authority!().begin(lit(0)?)?;
                0
            }
            #[cfg(feature = "macos-build")]
            plist_text => {
                authority!().property(lit(0)?, pool.string(a[1])?.into())?;
                0
            }
            #[cfg(feature = "macos-build")]
            plist_bool => {
                authority!().property(lit(0)?, Value::Bool(a[1] != 0))?;
                0
            }
            #[cfg(feature = "macos-build")]
            bundle_field => {
                authority!().field(lit(0)?, pool.string(a[1])?)?;
                0
            }
            #[cfg(feature = "macos-build")]
            bundle_copy => {
                authority!().copy(lit(0)?, lit(1)?)?;
                0
            }
            #[cfg(feature = "macos-build")]
            bundle_icon => {
                authority!().icon(lit(0)?, lit(1)?)?;
                0
            }
            #[cfg(feature = "macos-build")]
            bundle_seal => {
                authority!().seal()?;
                0
            }
            #[cfg(feature = "bigint")]
            numeric => return self.numbers.perform(pool, numeric, a, _ret),
        };
        Ok(value)
    }
}
impl Platform for Host<'_> {
    fn host_call(&mut self, id: u16, args: &[u64], ret: &mut [u64]) -> SrErr {
        #[cfg(feature = "macos-build")]
        let defs = &BUILD_API;
        #[cfg(not(feature = "macos-build"))]
        let defs = &API;
        let ops = OPS;
        #[cfg(feature = "inspection")]
        let (ops, defs) = if self.inspection.is_some() {
            (INSPECT_OPS, &INSPECT_API)
        } else {
            (ops, defs)
        };
        let Some(&op) = ops.get(id as usize) else {
            return SR_E_HOST;
        };
        let spec = &defs.fns[id as usize];
        fn slots(t: &HostTy) -> usize {
            match t.kind {
                TY_UNIT => 0,
                TY_I128 | TY_U128 => 2,
                _ => 1,
            }
        }
        if args.len() != spec.params.iter().map(slots).sum::<usize>()
            || ret.len() != slots(&spec.ret)
        {
            return SR_E_HOST;
        }
        match self.perform(op, args, ret) {
            Ok(value) => {
                if let Some(slot) = ret.first_mut() {
                    *slot = value
                }
                SR_OK
            }
            Err(e) => {
                self.failure = Some(format!("{}: {e}", spec.name));
                SR_E_HOST
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn handles_are_local_and_typed() {
        let mut a = Arena::new();
        let other = Arena::new();
        let id = a.add("first".into()).unwrap();
        assert!(other.string(id).is_err());
        let mut b = other;
        b.add("second".into()).unwrap();
        assert!(b.string(id).is_err());
        assert!(a.rows(id).is_err());
        let json = a.json(Value::Null).unwrap();
        assert!(a.string(json).is_err());
        assert!(a.get(a.tag).is_err());
        assert!(a.get(a.tag | 60000).is_err());
        assert_eq!(a.string(id).unwrap(), "first");
    }

    #[test]
    fn exact_substring_capacity_and_boundaries() {
        for s in ["", "abcd", "😀éa\u{301}水"] {
            for begin in 0..=s.len() + 1 {
                for end in 0..=s.len() + 1 {
                    let v = super::character_range(s, begin, end);
                    if begin > end || end > s.chars().count() {
                        assert!(v.is_err());
                    } else {
                        assert_eq!(
                            v.unwrap(),
                            s.chars().skip(begin).take(end - begin).collect::<String>()
                        );
                    }
                }
            }
        }
        let s = "y".repeat(32768);
        let payload = super::character_range(&s, 7, 32768).unwrap().to_owned();
        assert_eq!(payload.capacity(), payload.len());
    }

    #[test]
    fn host_limits_are_independent() {
        let mut a = Arena::new();
        a.storage = 3;
        assert!(a.add("1234".into()).is_err());
        assert!(a.charge(WORK + 1).is_err());
        let mut b = Arena::new();
        for _ in 0..MAX_SLOTS {
            b.add(String::new()).unwrap();
        }
        assert!(b.add(String::new()).is_err());
    }
}
