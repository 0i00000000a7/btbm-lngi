//! Direct translation between relative standard strong words and epsilon numbers.

use super::ordinal_y as oy;
use super::strong as st;
use super::wy::{self, Column, Table, Word};
use crate::Big;

fn l_addr() -> wy::Addr {
    wy::extend(&wy::bottom(), 0, 0).unwrap()
}

fn b_addr() -> wy::Addr {
    wy::extend(&wy::bottom(), 1, 0).unwrap()
}

pub fn project(t: &[Big], check: bool) -> Result<(Word, usize, bool), String> {
    if check && !st::standard(t) {
        return Err("need a relative standard strong word".to_string());
    }
    if t == st::base_word().as_slice() {
        return Ok((t.to_vec(), t.len(), true));
    }
    let a = wy::encode(t, false).map_err(|e| e.to_string())?;
    let l = l_addr();
    let mut table: Table = vec![Vec::new()];
    for (idx, c) in a[2..].iter().enumerate() {
        let j = idx + 2;
        if t[j] == Big::from_u64(4) {
            let v = wy::decode(&table, false).map_err(|e| e.to_string())?;
            return Ok((v, j, false));
        }
        let p = c
            .iter()
            .enumerate()
            .filter(|(_, h)| !h.is_empty())
            .map(|(i, _)| i)
            .max()
            .unwrap();
        if c[p] == l {
            let v = wy::decode(&table, false).map_err(|e| e.to_string())?;
            let extra = v[p - 1].add_u64(1);
            let mut out = v;
            out.push(extra);
            return Ok((
                out,
                j,
                j + 1 == t.len() && t[j] == t[p].add_u64(1),
            ));
        }
        let col: Column = c[1..].iter().map(|h| wy::moved(h, 1, -1)).collect();
        table.push(col);
    }
    let last = &a[a.len() - 1];
    let v = wy::decode(&table, false).map_err(|e| e.to_string())?;
    Ok((v, t.len(), wy::peak(last) > b_addr()))
}

pub fn crown(t: &[Big], check: bool) -> Result<Word, String> {
    let (p, _, full) = project(t, check)?;
    if full {
        Ok(p)
    } else {
        let mut out = p;
        out.extend_from_slice(&t[1..]);
        Ok(out)
    }
}

pub fn open_crown(y: &[Big], check: bool) -> Result<Word, String> {
    if y.is_empty() || (check && !wy::standard(y)) {
        return Err("need a standard epsilon number".to_string());
    }
    let t = if let Some(idx) = y.iter().position(|x| *x == Big::from_u64(2)) {
        let mut v = vec![Big::one()];
        v.extend_from_slice(&y[idx..]);
        v
    } else {
        oy::thin(y)?
    };
    if check && (!st::standard(&t) || crown(&t, false)? != y.to_vec()) {
        return Err("not an epsilon number or the agreed base".to_string());
    }
    Ok(t)
}
