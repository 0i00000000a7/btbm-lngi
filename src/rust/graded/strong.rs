//! Relative strong words and ε-number standard forms.

use super::bt::{cmp_rev, BtForest};
use super::blocks;
use super::cross;
use super::normal_y;
use super::ordinal_y as oy;
use super::wy::{self, Addr, Column, Profile, Table, Word};
use crate::Big;
use std::cmp::Ordering;

pub const BASE: [u64; 2] = [1, 2];

pub fn base_word() -> Word {
    vec![Big::from_u64(1), Big::from_u64(2)]
}

pub fn legal(r: &[Big]) -> bool {
    r.len() >= 2
        && r[0] == Big::one()
        && r[1] == Big::from_u64(2)
        && r[2..].iter().all(|n| *n >= Big::from_u64(4))
}

fn table_root(A: &Table, m: usize) -> usize {
    for a in (0..m).rev() {
        if A[m][..a] == A[a][..] {
            return a;
        }
    }
    panic!("root not found");
}

pub fn scan(r: &[Big]) -> bool {
    if r.len() < 4 {
        return true;
    }
    let Ok((table, p)) = wy::packed(r, false) else {
        return false;
    };
    let mut a = 1usize;
    let mut m = 2usize;
    for j in 3..r.len() {
        let w = m - a;
        let bound = wy::copy_col(&p, &table, &table[j - w], a, w).unwrap();
        if table[j] == bound {
            continue;
        }
        if cmp_rev(&table[j], &bound) == Ordering::Greater {
            return false;
        }
        a = table_root(&table, j);
        m = j;
        if a < 1 {
            panic!("strong word return root below 1");
        }
    }
    true
}

pub fn standard(r: &[Big]) -> bool {
    legal(r) && scan(r)
}

pub fn strong_form(u: &[Big]) -> Result<Word, String> {
    let mut u = u.to_vec();
    loop {
        let idx = u
            .iter()
            .rposition(|x| *x == Big::from_u64(2))
            .ok_or_else(|| "missing 2 in epsilon number".to_string())?;
        let mut next = vec![Big::one()];
        next.extend_from_slice(&u[idx..]);
        u = next;
        if !u.iter().any(|x| *x == Big::from_u64(3)) {
            if u.len() < 3 {
                return Err("epsilon number left only a base".to_string());
            }
            return Ok(u);
        }
        let j = u
            .iter()
            .position(|x| *x == Big::from_u64(3))
            .unwrap();
        let mut next = vec![Big::one()];
        for k in &u[j..] {
            next.push(k.sub_u64(1));
        }
        u = next;
    }
}

pub fn descend(y: &[Big]) -> Result<Word, String> {
    let mut t = vec![
        Big::one(),
        Big::from_u64(2),
        y[1].add_u64(3),
    ];
    loop {
        let u = normal_y::normalize(&t).map_err(|e| e.to_string())?;
        if u.as_slice() == y {
            return Ok(t);
        }
        if u.as_slice() < y {
            return Err("upper cover did not cover strong word".to_string());
        }
        if t[t.len() - 1] == Big::from_u64(4) {
            t.pop();
        } else {
            let i = cross::first(|j| {
                let stepped =
                    wy::step(&t, j as usize, false).map_err(|e| e.to_string());
                match stepped {
                    Ok(s) => normal_y::normalize(&s)
                        .map(|n| n >= y.to_vec())
                        .unwrap_or(false),
                    Err(_) => false,
                }
            })?;
            t = wy::step(&t, i as usize, false).map_err(|e| e.to_string())?;
        }
    }
}

pub fn form(y: &[Big], check: bool) -> Result<Word, String> {
    if check
        && (y.is_empty() || !wy::standard(y) || y[1..].iter().any(|x| *x == Big::one()))
    {
        return Err("need standard epsilon number".to_string());
    }
    let v = oy::thin(y)?;
    if check && oy::log_omega(&v)? != y {
        return Err("input is not an epsilon number".to_string());
    }
    let t = strong_form(&v)?;
    if standard(&t) && (!check || normal_y::normalize(&t).map_err(|e| e.to_string())? == y) {
        return Ok(t);
    }
    let t = descend(y)?;
    if !standard(&t) {
        return Err("strong word failed relative return criterion".to_string());
    }
    Ok(t)
}

pub fn roots_y(t: &[Big]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut n = if t.len() > 2 {
        t[2].clone()
    } else {
        Big::zero()
    };
    for i in 2..t.len() {
        if t[i] <= n {
            n = t[i].clone();
            out.push(i);
        }
    }
    out
}

pub fn roots_bt(t: &super::bt::BtForest) -> Vec<usize> {
    let mut out = Vec::new();
    for i in 1..t.len() {
        if !t[i].is_empty() && t[i][0].0 == 0 {
            out.push(i);
        }
    }
    out
}

pub fn slices_y(t: &[Big]) -> Vec<(usize, Word)> {
    let mut cuts = roots_y(t);
    cuts.push(t.len());
    let mut out = Vec::new();
    for w in cuts.windows(2) {
        out.push((w[0], t[w[0]..w[1]].to_vec()));
    }
    out
}

pub fn slices_bt(t: &super::bt::BtForest) -> Vec<(usize, super::bt::BtForest)> {
    let mut cuts = roots_bt(t);
    cuts.push(t.len());
    let mut out = Vec::new();
    for w in cuts.windows(2) {
        let r = w[0];
        let z = w[1];
        out.push((
            r,
            super::bt::copy_forest(&super::bt::BtForest(t[r..z].to_vec()), 1, 1 - r as i64, -1, &BtForest::new()),
        ));
    }
    out
}

pub fn pieces_y(t: &[Big]) -> Vec<Word> {
    slices_y(t).into_iter().map(|(_, v)| v).collect()
}

pub fn permits_y(prefix: &[Big], d: &[Big]) -> Result<bool, String> {
    if d.is_empty() {
        return Ok(true);
    }
    let seq = pieces_y(prefix);
    if seq.is_empty() {
        return Err("prefix has no root block".to_string());
    }
    Ok(seq[seq.len() - 1] >= d.to_vec())
}

pub fn truncate_y(t: &[Big], d: &[Big]) -> Word {
    for (r, v) in slices_y(t) {
        if v < d.to_vec() {
            return t[..r].to_vec();
        }
    }
    t.to_vec()
}

fn internal(t: &[Big], A: &Table, P: &[Profile]) -> bool {
    for m in 3..t.len().saturating_sub(1) {
        for a in 2..m {
            if A[m][..a] != A[a][..] {
                continue;
            }
            for x in (m + 1)..A.len() {
                let f = x - m + a;
                let z = wy::copy_col(P, A, &A[f], a, m - a).unwrap();
                if z != A[x] {
                    if cmp_rev(&z, &A[x]) == Ordering::Less {
                        return false;
                    }
                    break;
                }
            }
        }
    }
    true
}

fn demand(A: &Table, P: &[Profile], m: usize) -> Result<Word, String> {
    let mut out: Word = Vec::new();
    let base4 = vec![Big::one(), Big::from_u64(2), Big::from_u64(4)];
    let (columns, mut basis) = wy::packed(&base4, false).map_err(|e| e.to_string())?;
    let mut _source: Table = columns[..2].to_vec();
    for j in (m + 1)..A.len() {
        if super::budget::expired() {
            return Err(super::budget::exceeded());
        }
        let test = |n: u64| -> Column {
            let c = wy::read(&basis, Big::from_u64(n)).unwrap();
            wy::copy_col(P, A, &c, 1, m - 1).unwrap()
        };
        let mut dest = A[j].clone();
        dest.reverse();
        let mut n = 0u64;
        if n == 0 {
            let mut ntest = |n: u64| -> Column {
                let mut t = test(n);
                t.reverse();
                t
            };
            let i = cross::first(|i| {
                let a = ntest(4 + i as u64);
                a >= dest
            })?;
            n = 4 + i as u64;
        }
        out.push(Big::from_u64(n));
        let mut tn = test(n);
        tn.reverse();
        if tn != dest {
            break;
        }
        if j + 1 < A.len() {
            let c = wy::read(&basis, Big::from_u64(n)).map_err(|e| e.to_string())?;
            _source.push(c.clone());
            let prof = wy::profile(&basis, &c, &Big::from_u64(n), false)
                .map_err(|e| e.to_string())?;
            basis.push(prof);
        }
    }
    Ok(out)
}

pub fn internal_word(t: &[Big]) -> bool {
    let (a, p) = match wy::packed(t, false) {
        Ok(x) => x,
        Err(_) => return false,
    };
    internal(t, &a, &p)
}

pub fn demand_y(d: &[Big]) -> Result<Option<Word>, String> {
    let mut t = vec![Big::one(), Big::from_u64(2)];
    t.extend_from_slice(d);
    if d.is_empty()
        || !legal(&t)
        || d[1..].iter().any(|x| *x <= d[0])
    {
        return Err("need a non-empty root block".to_string());
    }
    let (a, p) = wy::packed(&t, false).map_err(|e| e.to_string())?;
    if !internal(&t, &a, &p) {
        return Ok(None);
    }
    let mut best: Option<Word> = None;
    for m in 2..t.len() {
        let w = demand(&a, &p, m)?;
        if best.as_ref().map(|b| w > *b).unwrap_or(true) {
            best = Some(w);
        }
    }
    Ok(best)
}

pub fn accepts(t: &[Big], d: &[Big]) -> Result<bool, String> {
    let demand = match demand_y(d)? {
        Some(u) => u,
        None => return Ok(false),
    };
    let base = base_word();
    let perm = t == base.as_slice() || permits_y(t, d)?;
    let mut tail = t[2..].to_vec();
    tail.extend_from_slice(d);
    Ok(perm && tail >= demand)
}

pub fn support_cut(d: &[Big]) -> Result<Option<Word>, String> {
    let u = match demand_y(d)? {
        Some(u) => u,
        None => return Ok(None),
    };
    let mut k = 0usize;
    for i in 0..=u.len() {
        if d >= &u[i..] {
            k = i;
            break;
        }
    }
    let mut out = vec![Big::one(), Big::from_u64(2)];
    out.extend_from_slice(&u[..k]);
    Ok(Some(out))
}

pub fn ceiling(t: &[Big]) -> Result<Word, String> {
    if !legal(t) {
        return Err("need strong word".to_string());
    }
    if standard(t) {
        return Ok(t.to_vec());
    }
    let mut j = 2usize;
    for idx in 3..t.len() {
        if !standard(&t[..idx + 1]) {
            j = idx;
            break;
        }
        j = idx;
    }
    for k in (2..=j.saturating_sub(1)).rev() {
        let mut large = t[..k].to_vec();
        large.push(t[k].add_u64(1));
        if standard(&large) {
            return Ok(large);
        }
    }
    Err("failed to find upper bound".to_string())
}

pub fn least(d: &[Big]) -> Result<Option<Word>, String> {
    match support_cut(d)? {
        None => Ok(None),
        Some(z) => Ok(Some(ceiling(&z)?)),
    }
}
