//! Stagger preparation across independent sessions to bound transient memory.
#![forbid(unsafe_code)]
use rustic_auto::{Call, Engine, Session};
use std::sync::Mutex;

fn main() -> Result<(), String> {
    let gate = Mutex::new(());
    let mut group = (0..8)
        .map(|_| Session::prepare("fn value()->u64{1}", "value", Engine::default()))
        .collect::<Result<Vec<_>, _>>()?;
    std::thread::scope(|scope| {
        let jobs: Vec<_> = group
            .iter_mut()
            .map(|session| {
                scope.spawn(|| -> Result<(), String> {
                    // Only the replacement needs the gate. Keep normal calls independent.
                    {
                        let _permit = gate.lock().map_err(|_| "reload gate poisoned")?;
                        session.reload("fn value()->u64{2}")?;
                    }
                    let out = session.call(Call::default())?;
                    assert_eq!((out.version, out.values.as_slice()), (2, &[2][..]));
                    Ok(())
                })
            })
            .collect();
        for job in jobs {
            job.join().map_err(|_| "session driver stopped")??;
        }
        Ok(())
    })
}
