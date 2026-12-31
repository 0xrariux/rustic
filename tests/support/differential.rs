//! Test-only tandem execution. The real test host is invoked once per event.
//! The VM must request the same function and slots and receives the same reply.
use rustic_script::{bytecode::*, check::fn_find_name, platform::SR_E_TRAP, *};

struct Tandem<'a, 'b> {
    vm: &'a mut Vm<'b>,
    host: &'a mut dyn Platform,
    state: u16,
    failed: bool,
}

impl Platform for Tandem<'_, '_> {
    fn host_call(&mut self, id: u16, args: &[u64], ret: &mut [u64]) -> SrErr {
        assert_eq!(self.state, RAN_HOST);
        assert_eq!(self.vm.request(), Some((id, args, ret.len())));
        let e = self.host.host_call(id, args, ret);
        if e == SR_OK {
            self.state = self.vm.resume(ret);
        } else {
            self.failed = true;
        }
        e
    }
}

pub fn compare(
    name: &str,
    src: &str,
    mem: &Mem,
    chk: &Chk,
    api: &HostDef,
    host: &mut dyn Platform,
    fuel: u64,
) -> SrErr {
    let mut ast = Box::new(INSTANCE_INIT);
    let mut code = vec![EMPTY; code_capacity(mem, chk)];
    // Every accepted source in this corpus must execute in both engines.
    let prog = compile(mem, chk, api, &mut code).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let mut stack = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&prog, &mut stack);
    let state = vm.start(fn_find_name(src, mem, chk, "main"), &[], fuel);
    let mut pair = Tandem {
        vm: &mut vm,
        host,
        state,
        failed: false,
    };
    let e = call(src, mem, chk, &mut ast, &mut pair, "main", &[], fuel);
    if !pair.failed {
        if e == SR_OK {
            assert_eq!(pair.state, RAN_DONE, "{name}");
            assert_eq!(vm.result(), ast.result(), "{name}");
        } else {
            assert_eq!(e, SR_E_TRAP);
            assert_eq!(pair.state, RAN_TRAP, "{name}");
            assert_eq!(
                (ast.trap_code, ast.trap_lo, ast.trap_hi),
                (vm.trap.code, vm.trap.span.lo, vm.trap.span.hi),
                "{name}"
            );
        }
    }
    e
}
