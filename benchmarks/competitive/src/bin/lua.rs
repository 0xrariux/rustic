use competitive::*;
use mlua::{Function, Lua, Result};
fn main() -> Result<()> {
    let p = Plan::load("lua", "lua");
    let mut time = p.start();
    let lua = Lua::new();
    let g = lua.globals();
    if p.kind.starts_with("host") {
        g.set("h", lua.create_function(|_, x: i64| Ok(h(x)))?)?;
    }
    if p.trace {
        g.set("mark", lua.create_function(|_, x: i64| Ok(mark(x)))?)?;
    }
    if p.kind == "hvac" {
        g.set(
            "sensor",
            lua.create_function(|_, s: mlua::LuaString| Ok(sensor(&s.to_str()?)))?,
        )?;
        g.set(
            "relay_send",
            lua.create_function(|_, (s, c, b): (mlua::LuaString, i64, bool)| {
                Ok(relay(&s.to_str()?, c, b))
            })?,
        )?;
        g.set(
            "log",
            lua.create_function(|_, s: mlua::LuaString| Ok(log(&s.to_str()?)))?,
        )?;
    }
    time.initialized();
    let chunk = lua.load(&p.source);
    if p.kind == "hvac" {
        let (tick, init, cmd): (Function, Function, Function) = chunk.eval()?;
        time.ready(|i| {
            state(
                match i.op {
                    0 => tick.call(i.tick()),
                    1 => init.call(()),
                    _ => cmd.call(i.command()),
                }
                .unwrap(),
            )
        });
    } else {
        let f: Function = chunk.eval()?;
        let k = p.kind.as_str();
        time.ready(|i| match k {
            "physics" => real(f.call(i.x()).unwrap()),
            "decisions" => one(f.call((i.i(), i.a[1] != 0)).unwrap()),
            "cache32" | "cache256" => two(f.call(i.i()).unwrap()),
            "report" | "copy32" | "copy256" => {
                let (n, w) = i.a.split_last().unwrap();
                two(f
                    .call((lua.create_sequence_from(w.iter().copied()).unwrap(), *n))
                    .unwrap())
            }
            "batch_fp" => real(
                f.call(
                    lua.create_sequence_from(i.a.iter().map(|&x| f64::from_bits(x)))
                        .unwrap(),
                )
                .unwrap(),
            ),
            "batch_int" | "batch_dec" => one(f
                .call(lua.create_sequence_from(i.a.iter().copied()).unwrap())
                .unwrap()),
            _ => one(f.call(i.i()).unwrap()),
        });
    }
    Ok(())
}
