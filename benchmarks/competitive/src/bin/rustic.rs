use competitive::*;
use rustic_script::{
    check::{self as ck, StrEntry, TY_I64, TY_UNIT},
    platform::*,
    *,
};
use std::mem::{size_of, size_of_val};
const FUEL: u64 = 100_000_000;
const HOST: HostDef = HostDef {
    structs: &[],
    fns: &[
        HostFnDef {
            name: "h",
            params: &[ht(TY_I64)],
            ret: ht(TY_I64),
        },
        HostFnDef {
            name: "mark",
            params: &[ht(TY_I64)],
            ret: ht(TY_UNIT),
        },
    ],
};
struct Host {
    hvac: bool,
    strings: Vec<StrEntry>,
    bytes: Vec<u8>,
    cmd: [u64; 5],
}
impl Host {
    fn new(chk: &Chk, hvac: bool) -> Self {
        let cmd = if hvac {
            COMMANDS.map(|s| {
                (0..chk.str_n)
                    .find(|&j| chk.str_bytes(j as u32) == s.as_bytes())
                    .unwrap() as u64
            })
        } else {
            [0; 5]
        };
        Self {
            hvac,
            cmd,
            strings: chk.strs[..chk.str_n].to_vec(),
            bytes: chk.str_pool[..chk.pool_n].to_vec(),
        }
    }
    fn text(&self, id: u64) -> &str {
        let s = &self.strings[id as usize];
        std::str::from_utf8(&self.bytes[s.off as usize..(s.off + s.len) as usize]).unwrap()
    }
    fn apply(
        &mut self,
        ids: &[usize],
        i: &Input,
        mut f: impl FnMut(usize, &[u64], &mut Self) -> Out,
    ) -> Out {
        if i.op < 2 {
            f(ids[i.op], &i.a, self)
        } else {
            f(ids[2], &[i.a[0], i.a[1], i.a[2], self.cmd[i.op - 2]], self)
        }
    }
}
impl Platform for Host {
    fn host_call(&mut self, id: u16, a: &[u64], r: &mut [u64]) -> SrErr {
        match (self.hvac, id) {
            (false, 0) => r[0] = h(a[0] as i64) as u64,
            (false, 1) => mark(a[0] as i64),
            (true, 0) => {
                let (v, age, k) = sensor(self.text(a[0]));
                r.copy_from_slice(&[v.to_bits(), age as u64, k as u64]);
            }
            (true, 4) => relay(self.text(a[0]), a[1] as i64, a[2] != 0),
            (true, 6) => log(self.text(a[0])),
            _ => panic!(),
        }
        SR_OK
    }
}
fn decode(k: &str, r: &[u64]) -> Out {
    if k == "decisions" || k == "batch_dec" {
        return one(r[0] as i32 as i64);
    }
    let mut y = [0; 3];
    y[..r.len()].copy_from_slice(r);
    y
}
fn layout(m: &Mem, c: &Chk, host: &Host) {
    macro_rules! used{($($field:ident:$n:ident),*)=>{0 $(+size_of_val(&c.$field[..c.$n]))*}}
    let mem = size_of_val(&m.toks[..m.tok_n])
        + size_of_val(&m.nodes[..m.node_n])
        + size_of_val(&m.diags[..m.diag_n]);
    let chk = used!(structs:struct_n,enums:enum_n,arrs:arr_n,refs:ref_n,slices:slice_n,tuples:tuple_n,consts:const_n,fns:fn_n,vals:val_n,strs:str_n,str_pool:pool_n)
        + size_of_val(&c.ty[..m.node_n])
        + size_of_val(&c.res[..m.node_n]);
    println!(
        "layout mem_active={mem} chk_active={chk} mem={} chk={} ast_instance={} strings={} host={}",
        size_of::<Mem>(),
        size_of::<Chk>(),
        size_of::<Instance>(),
        size_of_val(&host.strings[..]) + host.bytes.len(),
        size_of::<Host>()
    );
}
fn main() {
    let engine = std::env::args().nth(1).unwrap();
    assert!(engine == "ast" || cfg!(feature = "vm") && engine == "vm");
    let p = Plan::load(&engine, "rust");
    let mut time = p.start();
    let hvac = p.kind == "hvac";
    let api = if hvac {
        &apis::HVAC_API
    } else if p.trace || p.kind.starts_with("host") {
        &HOST
    } else {
        &EMPTY_API
    };
    time.initialized();
    let (mut m, mut c) = (Box::new(MEM_INIT), Box::new(CHK_INIT));
    if !check_source(&p.source, &mut m, &mut c, api) {
        for d in &m.diags[..m.diag_n] {
            eprintln!(
                "S{:04x} {}..{} {}",
                d.code,
                d.span.lo,
                d.span.hi,
                &p.source[d.span.lo as usize..d.span.hi as usize]
            );
        }
        panic!("source {}", p.kind);
    }
    let ids: Vec<_> = p
        .names()
        .into_iter()
        .map(|name| ck::fn_find_name(&p.source, &m, &c, name))
        .collect();
    assert!(!ids.contains(&usize::MAX));
    let mut host = Host::new(&c, hvac);
    if p.memory() {
        layout(&m, &c, &host);
    }
    if engine == "ast" {
        let mut instances: Vec<_> = (0..p.instances())
            .map(|_| Box::new(INSTANCE_INIT))
            .collect();
        let n = p.instances();
        let mut idx = 0;
        time.ready(|i| {
            let inst = &mut instances[idx];
            if n > 1 {
                idx = (idx + 1) % 4;
            }
            host.apply(&ids, i, |fi, args, h| {
                let mut status = machine::start(&m, &c, inst, fi, args, FUEL);
                while status == RAN_HOST {
                    let mut r = [0; HOST_RET_MAX];
                    let r = &mut r[..inst.host_ret as usize];
                    assert_eq!(h.host_call(inst.host_id, inst.host_arg_slots(), r), SR_OK);
                    status = machine::resume(&m, &c, inst, r);
                }
                assert_eq!(status, RAN_DONE);
                decode(&p.kind, inst.result())
            })
        });
        return;
    }
    #[cfg(feature = "vm")]
    {
        use rustic_script::bytecode::*;
        assert_eq!(engine, "vm");
        let mut buf = vec![EMPTY; initial_capacity(&m, &c)];
        let mut cap = buf.capacity();
        let program = match compile(&m, &c, api, &mut buf) {
            Err(e) if e.out_of_space() => {
                buf.resize(code_capacity(&m, &c), EMPTY);
                cap = buf.capacity();
                compile(&m, &c, api, &mut buf).unwrap()
            }
            result => result.unwrap(),
        };
        let keep = if p.mode.contains("keep") {
            Some((m, c))
        } else {
            drop((m, c));
            None
        };
        let mut stacks: Vec<_> = (0..p.instances()).map(|_| Box::new(STACKS_INIT)).collect();
        let mut vms: Vec<_> = stacks.iter_mut().map(|s| Vm::new(&program, s)).collect();
        if p.memory() {
            let s = program.storage();
            println!("layout code={} entries={} descriptors={} data={} storage={} capacity={} program={} instance={} keep={}",program.len()*size_of::<Instruction>(),s.entry_bytes,s.descriptor_bytes,s.data_bytes,program.code_bytes(),cap*size_of::<Instruction>(),size_of_val(&program),size_of::<Vm>()+size_of::<Stacks>(),keep.is_some() as u8);
        }
        let n = p.instances();
        let mut idx = 0;
        time.ready(|i| {
            let vm = &mut vms[idx];
            if n > 1 {
                idx = (idx + 1) % 4;
            }
            host.apply(&ids, i, |fi, args, h| {
                assert_eq!(vm.call(fi, args, FUEL, h), SR_OK);
                decode(&p.kind, vm.result())
            })
        });
        std::hint::black_box(keep);
    }
}
