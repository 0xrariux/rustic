use rustic_auto::{Call, Completed, Engine, Fallible};
use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};

const MAX_REQUEST: usize = 65_536;
const MAX_RESPONSE: usize = 1 << 20;

fn request(frame: &[u8], previous: u64) -> Fallible<(u64, Call)> {
    let v: Value = serde_json::from_slice(frame).map_err(|_| "invalid JSON")?;
    let obj = v.as_object().ok_or("expected an object")?;
    if obj.len() != 3 {
        return Err("expected exactly id, args and stdin".into());
    }
    let id = v["id"]
        .as_u64()
        .filter(|n| *n > previous && *n < (1 << 53))
        .ok_or("invalid or reused id")?;
    let args = v["args"]
        .as_array()
        .filter(|a| a.len() <= 128)
        .ok_or("expected up to 128 arguments")?
        .iter()
        .map(|x| {
            x.as_str()
                .map(str::to_owned)
                .ok_or("expected string arguments")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let stdin = v["stdin"].as_str().ok_or("expected stdin text")?.to_owned();
    Ok((
        id,
        Call {
            args,
            stdin,
            ..Call::default()
        },
    ))
}
fn send(w: &mut impl Write, mut data: Value, engine: Engine) -> io::Result<()> {
    data["engine"] = json!(match engine {
        Engine::Ast => "ast",
        Engine::Bytecode => "bytecode",
    });
    let mut bytes = serde_json::to_vec(&data)?;
    if bytes.len() > MAX_RESPONSE {
        bytes = serde_json::to_vec(
            &json!({"id":data["id"],"engine":data["engine"],"status":"error","diagnostic":"response too large"}),
        )?;
    }
    w.write_all(&bytes)?;
    w.write_all(b"\n")?;
    w.flush()
}
pub fn serve(
    mut r: impl BufRead,
    mut w: impl Write,
    engine: Engine,
    mut invoke: impl FnMut(Call) -> Fallible<Completed>,
) -> io::Result<()> {
    let mut frame = Vec::new();
    let mut previous = 0;
    loop {
        frame.clear();
        let n = (&mut r)
            .take((MAX_REQUEST + 1) as u64)
            .read_until(b'\n', &mut frame)?;
        if n == 0 {
            return Ok(());
        }
        if frame.pop() != Some(b'\n') {
            let msg = if n > MAX_REQUEST {
                "request too large"
            } else {
                "incomplete frame"
            };
            return send(
                &mut w,
                json!({"id":null,"status":"protocol","diagnostic":msg}),
                engine,
            );
        }
        let (id, call) = match request(&frame, previous) {
            Ok(q) => q,
            Err(e) => {
                send(
                    &mut w,
                    json!({"id":null,"status":"protocol","diagnostic":e}),
                    engine,
                )?;
                continue;
            }
        };
        previous = id;
        let reply = match invoke(call) {
            Ok(out) => {
                json!({"id":id,"version":out.version,"status":if out.code==0{"ok"}else{"exit"},
                "code":out.code,"stdout":out.stdout,"stderr":out.stderr})
            }
            Err(e) => json!({"id":id,"status":"error","diagnostic":e}),
        };
        send(&mut w, reply, engine)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_control_in_data_and_replays() {
        let mut bytes = vec![];
        let mut ran = 0;
        let input = br#"{"id":1,"args":[],"stdin":"line\nbreak"}
{"id":1,"args":[],"stdin":""}
{"id":2,"args":[],"stdin":"","path":"other"}
{"id":3"#;
        serve(&input[..], &mut bytes, Engine::default(), |call| {
            ran += 1;
            assert_eq!(call.stdin, "line\nbreak");
            Err("trap\nwith newlines".into())
        })
        .unwrap();
        assert_eq!(ran, 1);
        let data = String::from_utf8(bytes).unwrap();
        let rows: Vec<Value> = data
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0]["id"], 1);
        assert_eq!(rows[0]["status"], "error");
        for r in &rows[1..] {
            assert_eq!(r["status"], "protocol");
        }
    }
}
