//! Explicit inspection profile. All tables and pinned cells belong to one invocation.
mod cells;
use super::{Arena, Data, Op};
use crate::{files::LIMIT, Fallible};
use std::collections::BTreeMap;
use std::io::{self, Write};

pub(super) const PIN: usize = 1 << 19;
pub(super) const SLOTS: usize = 1 << 18;
pub(super) const STORAGE: usize = 64 * LIMIT;
pub(super) const OUTPUT: usize = 16 * LIMIT;
const CHUNK: usize = 64 * 1024;
const TABLE_BYTES: usize = 32 * LIMIT;
const SPOOL_BYTES: usize = 48 * LIMIT;

#[derive(Default)]
pub(super) struct Table {
    cells: BTreeMap<(u64, u64), u64>,
    numbers: BTreeMap<(u64, u64), u64>,
    keys: BTreeMap<String, u64>,
}

#[derive(Default)]
pub(super) struct State {
    pub(super) pinned: Vec<Data>,
    accounted: usize,
    reserved: usize,
    pub(super) enabled: bool,
    pub(super) stats: bool,
    pub(super) stdout: Spool,
}

#[derive(Default, PartialEq)]
pub(super) struct Spool {
    pub(super) len: usize,
    chunks: Vec<Vec<u8>>,
}
impl Spool {
    pub(super) fn append(&mut self, mut bytes: &[u8]) {
        self.len += bytes.len();
        while !bytes.is_empty() {
            if self.len_unused() == 0 {
                self.chunks.push(Vec::with_capacity(CHUNK));
            }
            let n = bytes.len().min(self.len_unused());
            self.chunks
                .last_mut()
                .unwrap()
                .extend_from_slice(&bytes[..n]);
            bytes = &bytes[n..];
        }
    }
    fn len_unused(&self) -> usize {
        self.chunks.last().map_or(0, |v| CHUNK - v.len())
    }
    pub(super) fn write_to(&self, w: &mut impl Write) -> io::Result<()> {
        for piece in &self.chunks {
            w.write_all(piece)?;
        }
        Ok(())
    }
}
impl State {
    pub(super) fn report(&self, remaining: usize) {
        if self.stats {
            eprintln!(
                "bounded table={} cells={} spool={} stdout={} arena={}",
                self.accounted,
                self.pinned.len(),
                self.reserved,
                self.stdout.len,
                STORAGE - remaining
            );
        }
    }
    pub(super) fn account(&mut self, n: usize) -> Fallible<()> {
        self.accounted = self
            .accounted
            .checked_add(n)
            .filter(|x| *x <= TABLE_BYTES)
            .ok_or("table storage limit")?;
        Ok(())
    }
}

impl Arena {
    fn table_ref(&self, id: u64) -> Fallible<&Table> {
        match self.get(id)? {
            Data::Table(t) => Ok(t),
            _ => Err("expected Table".into()),
        }
    }
    fn table_mut(&mut self, id: u64) -> Fallible<&mut Table> {
        let i = self.index(id)?;
        match &mut self.slots[i] {
            Data::Table(t) => Ok(t),
            _ => Err("expected Table".into()),
        }
    }
    pub(super) fn spool_ref(&self, id: u64) -> Fallible<&Spool> {
        match self.get(id)? {
            Data::Spool(t) => Ok(t),
            _ => Err("expected Spool".into()),
        }
    }
    fn reserve(&mut self, id: u64, n: usize) -> Fallible<usize> {
        let d = self.spool_ref(id)?;
        let extra = n.saturating_sub(d.len_unused()).div_ceil(CHUNK) * CHUNK;
        if d.len + n > OUTPUT || self.bounded.reserved + extra > SPOOL_BYTES {
            return Err("spool limit".into());
        }
        self.charge(n)?;
        self.bounded.reserved += extra;
        self.index(id)
    }
    fn add_piece(&mut self, id: u64, bytes: &[u8]) -> Fallible<()> {
        let i = self.reserve(id, bytes.len())?;
        let Data::Spool(s) = &mut self.slots[i] else {
            unreachable!()
        };
        s.append(bytes);
        Ok(())
    }
    pub(super) fn bounded_op(
        &mut self,
        op: Op,
        a: &[u64],
        literal: &str,
        left: &mut usize,
    ) -> Fallible<u64> {
        use Op::*;
        if !self.bounded.enabled {
            return Err("requires --bounded-output".into());
        }
        if matches!(op, table_new | spool_new) {
            if self.window.is_some() {
                return Err("allocate before reader_next".into());
            }
            return self.store(
                if matches!(op, table_new) {
                    Data::Table(Box::default())
                } else {
                    Data::Spool(Spool::default())
                },
                128,
            );
        }
        let id = a[0];
        match op {
            table_cell | table_set => {
                // One tree descent. The budget belongs to the arena, outside the table.
                use std::collections::btree_map::Entry;
                let i = self.index(id)?;
                let Some(Data::Table(t)) = self.slots.get_mut(i) else {
                    return Err("expected Table".into());
                };
                let k = (a[1], a[2]);
                if matches!(op, table_set) {
                    match t.numbers.entry(k) {
                        Entry::Occupied(mut e) => {
                            e.insert(a[3]);
                        }
                        Entry::Vacant(e) => {
                            self.bounded.account(80)?;
                            e.insert(a[3]);
                        }
                    }
                    return Ok(0);
                }
                let vacant = match t.cells.entry(k) {
                    Entry::Occupied(e) => return Ok(*e.get()),
                    Entry::Vacant(e) => e,
                };
                let j = self.bounded.pinned.len() + 1;
                if j >= PIN {
                    return Err("cell limit".into());
                }
                self.bounded.account(160)?;
                self.bounded.pinned.push(Data::Text(String::new()));
                if let Some(p) = &self.probe {
                    p.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
                let v = self.tag | (PIN + j) as u64;
                vacant.insert(v);
                Ok(v)
            }
            table_get => Ok(*self.table_ref(id)?.numbers.get(&(a[1], a[2])).unwrap_or(&0)),
            table_index => {
                let key = self.string(a[1])?;
                if let Some(&v) = self.table_ref(id)?.keys.get(key) {
                    return Ok(v);
                }
                if a[2] != 0 {
                    let key = key.to_owned();
                    self.bounded.account(key.len() + 96)?;
                    self.table_mut(id)?.keys.insert(key, a[2]);
                }
                Ok(a[2])
            }
            spool_push => {
                self.add_piece(id, literal.as_bytes())?;
                Ok(0)
            }
            spool_append => {
                let n = self.string(a[1])?.len();
                let dst = self.reserve(id, n)?;
                let j = self.index(a[1])?;
                let (from, to) = if j >= PIN {
                    (&self.bounded.pinned[j - PIN], &mut self.slots[dst])
                } else if j < dst {
                    let (l, r) = self.slots.split_at_mut(dst);
                    (&l[j], &mut r[0])
                } else {
                    let (l, r) = self.slots.split_at_mut(j);
                    (&r[0], &mut l[dst])
                };
                let (Data::Text(s) | Data::Block(s), Data::Spool(out)) = (from, to) else {
                    unreachable!()
                };
                out.append(s.as_bytes());
                Ok(0)
            }
            spool_copy => {
                if id == a[1] {
                    return Err("cannot append spool to itself".into());
                }
                let n = self.spool_ref(a[1])?.len;
                let dst = self.reserve(id, n)?;
                let src = self.index(a[1])?;
                let (x, y) = if dst < src {
                    let (l, r) = self.slots.split_at_mut(src);
                    (&mut l[dst], &r[0])
                } else {
                    let (l, r) = self.slots.split_at_mut(dst);
                    (&mut r[0], &l[src])
                };
                let (Data::Spool(to), Data::Spool(from)) = (x, y) else {
                    unreachable!()
                };
                for part in &from.chunks {
                    to.append(part);
                }
                Ok(0)
            }
            spool_equal => {
                let x = self.spool_ref(id)?;
                let y = self.spool_ref(a[1])?;
                self.charge(x.len.min(y.len))?;
                Ok((x == y) as u64)
            }
            spool_emit => {
                let n = self.spool_ref(id)?.len;
                self.charge(n)?;
                *left = left.checked_sub(n).ok_or("output byte limit exceeded")?;
                let Data::Spool(q) = &self.slots[self.index(id)?] else {
                    unreachable!()
                };
                for s in &q.chunks {
                    self.bounded.stdout.append(s);
                }
                Ok(0)
            }
            _ => Err("unexpected collection operation".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_frame_drops_permanent_cells_and_chunks() {
        let p = crate::ResourceProbe::default();
        for _ in 0..50 {
            let mut a = Arena::new();
            a.bounded.enabled = true;
            a.probe = Some(p.clone());
            let mut left = OUTPUT;
            let t = a.bounded_op(Op::table_new, &[], "", &mut left).unwrap();
            let s = a.bounded_op(Op::spool_new, &[], "", &mut left).unwrap();
            a.begin_block(2);
            let c = a
                .bounded_op(Op::table_cell, &[t, 42, 1], "", &mut left)
                .unwrap();
            a.extend(c, "é").unwrap();
            let transient = a.add("!".into()).unwrap();
            a.end_block();
            assert_eq!(a.string(c).unwrap(), "é");
            assert!(a.get(transient).is_err());
            assert_eq!(p.live(), 3);
            a.add_piece(s, &vec![0; CHUNK + 1]).unwrap();
            assert_eq!(a.bounded.reserved, 2 * CHUNK);
            assert!(a.reserve(s, OUTPUT).is_err());
            assert!(a.bounded.account(TABLE_BYTES).is_err());
            assert!(a
                .bounded_op(Op::spool_copy, &[s, s], "", &mut left)
                .is_err());
            drop(a);
            assert_eq!(p.live(), 0);
        }
    }
}
