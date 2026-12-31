//! Run from the repository root with cargo run --release --example embed.
//! The application supplies occupancy. The .rs file decides how much to heat.
use rustic_script::check::{fn_find_name, TY_BOOL};
use rustic_script::platform::{ht, HostFnDef};
use rustic_script::{
    check_source, machine, HostDef, CHK_INIT, INSTANCE_INIT, MEM_INIT, RAN_DONE, RAN_HOST,
};

const API: HostDef = HostDef {
    structs: &[],
    fns: &[HostFnDef {
        name: "occupied",
        params: &[],
        ret: ht(TY_BOOL),
    }],
};
const BUDGET: u64 = 10_000;

fn main() -> std::io::Result<()> {
    // Reuse the standalone decision script, including its original main.
    let mut source = std::fs::read_to_string("tests/data/decisions.rs")?;
    source.push_str("\nfn tick(temp: i32) -> i32 { adjust(temp, occupied()) }\n");
    let mut mem = Box::new(MEM_INIT);
    let mut chk = Box::new(CHK_INIT);
    assert!(check_source(&source, &mut mem, &mut chk, &API));
    let entry = fn_find_name(&source, &mem, &chk, "tick");
    assert_ne!(entry, usize::MAX);

    let mut instance = Box::new(INSTANCE_INIT);
    for (occupied, expected) in [(true, 7), (false, 0)] {
        let status = machine::start(&mem, &chk, &mut instance, entry, &[12], BUDGET);
        assert_eq!(status, RAN_HOST);
        // Function zero in API is occupied() -> bool. No arguments, one return slot.
        assert_eq!(instance.host_id, 0);
        assert!(instance.host_arg_slots().is_empty());
        assert_eq!(instance.host_ret, 1);
        let done = machine::resume(&mem, &chk, &mut instance, &[u64::from(occupied)]);
        assert_eq!(done, RAN_DONE);
        assert_eq!(instance.result(), &[expected]);
        println!("occupied={occupied} adjustment={expected}");
    }
    Ok(())
}
