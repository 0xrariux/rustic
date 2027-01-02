//! An empty position has ID zero. An occupied position owns one immutable
//! pinned string. Moving out retires that ID, even if the position is reused.
use super::{Arena, Data, Op, PIN, SLOTS, TABLE_BYTES};
use crate::Fallible;
use std::mem;
const DESCRIPTOR: usize = 96;
fn position(index: u64) -> Fallible<usize> {
    if index >= SLOTS as u64 {
        return Err("cell index out of range".into());
    }
    Ok(index as usize)
}
fn reserve<T>(v: &mut Vec<T>, n: usize) -> Fallible<()> {
    #[cfg(test)]
    if FAIL.with(|f| f.replace(false)) {
        return Err("allocation refused".into());
    }
    v.try_reserve(n).map_err(|_| "allocation refused".into())
}
#[cfg(test)]
thread_local! {static FAIL:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
impl Arena {
    fn reserve_pin(&mut self) -> Fallible<u64> {
        let j = self.bounded.pinned.len() + 1;
        if j >= PIN {
            return Err("cell limit".into());
        }
        reserve(&mut self.bounded.pinned, 1)?;
        Ok(self.tag | (PIN + j) as u64)
    }
    fn pin(&mut self, value: String) {
        self.bounded.pinned.push(Data::Block(value));
        if let Some(p) = &self.probe {
            p.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }
    // Preflight both charges before growing. No fallible work follows a
    // successful resize. Charge reserved positions, including sparse gaps.
    fn prepare_cells(
        &mut self,
        table: usize,
        last: usize,
        extra: usize,
    ) -> Fallible<&mut Vec<u64>> {
        let Data::Cells { entries, .. } = &self.slots[table] else {
            unreachable!()
        };
        let want = (last + 1).next_power_of_two();
        let added = want.saturating_sub(entries.len());
        let bytes = added * mem::size_of::<u64>();
        let total = self
            .bounded
            .accounted
            .checked_add(bytes)
            .and_then(|n| n.checked_add(extra))
            .filter(|&n| n <= TABLE_BYTES)
            .ok_or("table storage limit")?;
        self.charge(bytes)?;
        let Data::Cells { entries, .. } = &mut self.slots[table] else {
            unreachable!()
        };
        if added != 0 {
            entries
                .try_reserve_exact(added)
                .map_err(|_| "allocation refused")?;
            entries.resize(want, 0);
        }
        self.bounded.accounted = total;
        Ok(entries)
    }
    pub(in crate::host) fn cells_op(&mut self, op: Op, a: &[u64]) -> Fallible<u64> {
        use Op::*;
        if !self.bounded.enabled {
            return Err("requires --bounded-output".into());
        }
        if matches!(op, cells_new) {
            if self.window.is_some() {
                return Err("allocate before reader_next".into());
            }
            if self.bounded.accounted > TABLE_BYTES - DESCRIPTOR {
                return Err("table storage limit".into());
            }
            reserve(&mut self.slots, 1)?;
            let empty = self.reserve_pin()?;
            let id = self.store(
                Data::Cells {
                    entries: Vec::new(),
                    empty,
                },
                128,
            )?;
            self.pin(String::new());
            self.bounded.accounted += DESCRIPTOR;
            return Ok(id);
        }
        let table = self.index(a[0])?;
        let Some(Data::Cells { entries, empty }) = self.slots.get(table) else {
            return Err("expected Cells".into());
        };
        let i = position(a[1])?;
        let handle = entries.get(i).copied().unwrap_or(0);
        match op {
            cells_has => Ok(u64::from(handle != 0)),
            cells_view => Ok(if handle == 0 { *empty } else { handle }),
            cells_swap => {
                let j = position(a[2])?;
                if i == j || (handle == 0 && entries.get(j).copied().unwrap_or(0) == 0) {
                    return Ok(0);
                }
                self.prepare_cells(table, i.max(j), 0)?.swap(i, j);
                Ok(0)
            }
            cells_put => {
                if handle != 0 {
                    return Err("occupied cell".into());
                }
                let src = self.index(a[2])?;
                let Some(Data::Text(value)) = self.slots.get(src) else {
                    return Err("expected owned Text".into());
                };
                let len = value.len();
                let cost = DESCRIPTOR
                    .checked_add(value.capacity())
                    .ok_or("table storage limit")?;
                let id = self.reserve_pin()?;
                self.prepare_cells(table, i, cost)?[i] = id;
                let Data::Text(value) = mem::replace(&mut self.slots[src], Data::Moved) else {
                    unreachable!()
                };
                self.pin(value);
                // A block-local allocation must now survive the next advance.
                if let Some(w) = &mut self.window {
                    if src >= w.mark {
                        w.saved -= len;
                    }
                }
                Ok(0)
            }
            cells_take => {
                if handle == 0 {
                    return Err("empty cell".into());
                }
                let src = self.index(handle)? - PIN;
                reserve(&mut self.slots, 1)?;
                let id = self.store(Data::Moved, 0)?;
                let Data::Block(value) = mem::replace(&mut self.bounded.pinned[src], Data::Moved)
                else {
                    unreachable!()
                };
                if let Some(w) = &mut self.window {
                    w.saved += value.len();
                }
                *self.slots.last_mut().unwrap() = Data::Text(value);
                let Data::Cells { entries, .. } = &mut self.slots[table] else {
                    unreachable!()
                };
                entries[i] = 0;
                Ok(id)
            }
            _ => Err("unexpected cell operation".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Op::*, *};
    fn arena() -> Arena {
        let mut a = Arena::new();
        a.bounded.enabled = true;
        a
    }
    #[test]
    fn failed_moves_keep_owner_and_retire_aliases() {
        let mut a = arena();
        let t = a.cells_op(cells_new, &[]).unwrap();
        let x = a.add("long!".repeat(10000)).unwrap();
        let ptr = a.string(x).unwrap().as_ptr();
        let y = a.add(String::new()).unwrap();
        let empty = a.cells_op(cells_view, &[t, 3]).unwrap();
        assert!(a.extend(empty, "x").is_err());
        assert_eq!(a.cells_op(cells_has, &[t, 3]), Ok(0));
        let budget = a.bounded.accounted;
        for i in [SLOTS as u64, u64::MAX] {
            assert!(a.cells_op(cells_put, &[t, i, x]).is_err());
        }
        FAIL.with(|f| f.set(true));
        assert!(a.cells_op(cells_put, &[t, 3, x]).is_err());
        assert_eq!(budget, a.bounded.accounted);
        a.bounded.accounted = TABLE_BYTES - 5;
        assert!(a.cells_op(cells_put, &[t, 3, x]).is_err());
        assert_eq!(a.string(x).unwrap().as_ptr(), ptr);
        a.bounded.accounted = budget;
        a.cells_op(cells_put, &[t, 3, x]).unwrap();
        assert!(a.string(x).is_err());
        assert!(a.cells_op(cells_put, &[t, 2, x]).is_err());
        assert!(a.cells_op(cells_put, &[t, 3, y]).is_err());
        let alias = a.cells_op(cells_view, &[t, 3]).unwrap();
        assert_eq!(a.string(alias).unwrap().as_ptr(), ptr);
        assert!(a.cells_op(cells_put, &[t, 2, alias]).is_err());
        assert!(a.extend(alias, "x").is_err());
        a.cells_op(cells_swap, &[t, 3, 3]).unwrap();
        assert!(a.cells_op(cells_swap, &[t, 3, SLOTS as u64]).is_err());
        a.cells_op(cells_swap, &[t, 3, 4]).unwrap();
        assert_eq!(a.cells_op(cells_view, &[t, 4]), Ok(alias));
        FAIL.with(|f| f.set(true));
        assert!(a.cells_op(cells_take, &[t, 4]).is_err());
        let limit = a.slot_limit;
        a.slot_limit = a.slots.len();
        assert!(a.cells_op(cells_take, &[t, 4]).is_err());
        assert_eq!(a.cells_op(cells_view, &[t, 4]), Ok(alias));
        a.slot_limit = limit;
        let z = a.cells_op(cells_take, &[t, 4]).unwrap();
        assert_eq!(a.string(z).unwrap().as_ptr(), ptr);
        assert!(a.cells_op(cells_take, &[t, 4]).is_err());
        a.cells_op(cells_put, &[t, 4, y]).unwrap();
        assert_eq!(a.cells_op(cells_has, &[t, 4]), Ok(1));
        assert!(a.string(alias).is_err());
        assert!(a.string(x).is_err());
        a.extend(z, "another").unwrap();
    }
    #[test]
    fn repeated_transfers_cannot_reset_capacity_or_work() {
        let mut a = arena();
        let t = a.cells_op(cells_new, &[]).unwrap();
        let remaining = a.storage;
        let mut s = String::with_capacity(1 << 20);
        s.push('a');
        a.begin_block(2);
        let x = a.add(s).unwrap();
        a.cells_op(cells_put, &[t, 0, x]).unwrap();
        let first = a.cells_op(cells_view, &[t, 0]).unwrap();
        a.end_block();
        let mut cycles = 0;
        loop {
            a.begin_block(1);
            let z = a.cells_op(cells_take, &[t, 0]).unwrap();
            assert!(a.string(x).is_err());
            assert!(a.string(first).is_err());
            if a.cells_op(cells_put, &[t, 0, z]).is_err() {
                assert_eq!(a.string(z).unwrap(), "a");
                a.end_block();
                break;
            }
            a.end_block();
            cycles += 1;
            assert_eq!(a.storage, remaining - 1);
            assert!(cycles < 32);
        }
        assert!(cycles > 0);
        assert_eq!(a.storage, remaining);
        let y = a.add(String::new()).unwrap();
        a.bounded.accounted = 0;
        a.work.set(0);
        assert!(a.cells_op(cells_put, &[t, 1024, y]).is_err());
        assert!(a.string(y).is_ok());
    }
    #[test]
    fn session_drop_full_or_aborted() {
        let probe = crate::ResourceProbe::default();
        for i in 0..10000 {
            let mut a = arena();
            a.slot_limit = SLOTS;
            a.storage = super::super::STORAGE;
            a.work.set(1 << 30);
            a.probe = Some(probe.clone());
            let t = a.cells_op(cells_new, &[]).unwrap();
            let last = if i == 0 { SLOTS } else { 4 };
            for j in 0..last {
                a.begin_block(3);
                let v = a.add("abc".into()).unwrap();
                a.cells_op(cells_put, &[t, j as u64, v]).unwrap();
                a.end_block();
            }
            if i % 2 == 1 {
                assert!(a.cells_op(cells_take, &[t, 5]).is_err());
            }
            assert!(probe.live() > 0);
            drop(a);
            assert_eq!(probe.live(), 0);
        }
    }
}
