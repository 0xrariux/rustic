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
    let prog = match compile(mem, chk, api, &mut code) {
        Ok(p) => p,
        Err(e) => {
            // Keep the accepted corpus pinned. For programs outside the
            // prototype, require an explicit unsupported diagnostic and
            // continue the original AST vs rustc parity check.
            assert_eq!(
                e.reason, "unsupported construct in bytecode engine",
                "{name}: {e:?}"
            );
            assert!(e.hi > e.lo && e.hi as usize <= src.len());
            assert!(
                !matches!(
                    name,
                    "aggregates"
                        | "assign_expr"
                        | "assoc_consts"
                        | "associated_names"
                        | "byte_patterns"
                        | "cast_precedence"
                        | "casts"
                        | "chacha_qr"
                        | "checker_frame_budget"
                        | "const_aggregates"
                        | "const_array_in_fn"
                        | "const_patterns"
                        | "consts"
                        | "control"
                        | "core_architecture"
                        | "dot"
                        | "f32_generated"
                        | "f64_bits"
                        | "flip"
                        | "floats"
                        | "generated"
                        | "index_deref"
                        | "inference"
                        | "inferred_assignment"
                        | "integers"
                        | "loan_end"
                        | "methods"
                        | "methods_nested"
                        | "new_empty"
                        | "point"
                        | "pub"
                        | "pub_fn_impl"
                        | "refs_mut_trap"
                        | "return"
                        | "seed"
                        | "self_type"
                        | "shadowing"
                        | "trap_div"
                        | "trap_oob"
                        | "trap_overflow"
                        | "trap_shift"
                        | "subslice"
                        | "subslice_oob"
                        | "slices"
                        | "slices_mut"
                        | "slices_mut_oob"
                        | "slices_oob"
                        | "str_bytes"
                        | "bytestr"
                        | "empty_slice"
                        | "open_slice"
                        | "reborrow"
                        | "return_borrow"
                        | "let_inference"
                        | "recursive_parser"
                        | "mini_lexer"
                        | "lexer_helpers"
                        | "lexer_strings"
                        | "lexer_suffixes_ops"
                        | "tuples"
                ),
                "{name}: {e:?}"
            );
            return call(src, mem, chk, &mut ast, host, "main", &[], fuel);
        }
    };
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
