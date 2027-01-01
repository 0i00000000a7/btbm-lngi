//! All double-bare letters before D; see closed_front.md.

use super::bridge;
use super::bt::BtForest;
use super::double_code as dc;
use super::graft_y as gy;
use super::pure_front as pure;
use super::strong as st;
use super::template_graft as tg;
use super::template_pair_rows as rows;
use super::template_promote_y as py;
use super::template_self as s;
use super::template_y_weak as yy;
use super::val::BV;
use crate::Big;
use std::collections::{BTreeSet, HashMap};

pub fn border(bt: bool) -> BV {
    if bt {
        BV::Bt(rows::b_theta())
    } else {
        BV::Y(rows::y_theta())
    }
}

pub fn star_border(bt: bool) -> Result<BV, String> {
    let b = border(bt);
    if bt {
        Ok(BV::Bt(tg::star(b.bt(), b.bt())?))
    } else {
        Ok(BV::Y(gy::star(b.y(), b.y())?))
    }
}

/// Only epsilons 0..m may occur as ordinary leaves.
pub fn finite(d: &[Big], m: usize) -> bool {
    if d.is_empty()
        || d >= rows::y_theta().as_slice()
        || d[0] != Big::from_u64(4)
        || d[1..].iter().any(|x| *x <= Big::from_u64(4))
    {
        return false;
    }
    let mut y = st::base_word();
    y.extend_from_slice(d);
    if !py::internal(&y) {
        return false;
    }
    let mut upper = vec![Big::from_u64(1), Big::from_u64(2)];
    for _ in 0..=m {
        upper.push(Big::from_u64(4));
    }
    match yy::thin_code(&y, false) {
        Ok(c) => yy::names(&c)
            .into_iter()
            .all(|t| t.as_slice() < upper.as_slice()),
        Err(_) => false,
    }
}

pub fn forward(d: &BV) -> Result<BV, String> {
    if *d < pure::border(false) {
        return pure::translate(d, false, None, false);
    }
    let single = [d.clone()];
    let dec = dc::decode(false, &single, false)?;
    let y = dc::out(false, &dec)?;
    let t = bridge::to_bt(y.y(), false)?;
    let w = dc::encode(true, &BV::Bt(t), false)?;
    if w.len() != 1 {
        return Err("single letter not preserved".to_string());
    }
    Ok(w[0].clone())
}

/// Digit-by-digit trie lookup over finite names.
pub fn reverse(d: &BV, m: usize) -> Result<BV, String> {
    if *d < pure::border(true) {
        return pure::translate(d, true, None, false);
    }
    let mut a: Vec<Big> = vec![Big::from_u64(4), Big::from_u64(9)];
    while forward(&BV::Y(a.clone()))? < *d {
        let mut lo = 4i64;
        let mut hi = 8i64;
        let ok = |j: i64| -> Result<bool, String> {
            let mut x = a.clone();
            x.push(Big::from_u64(j as u64));
            let f = forward(&BV::Y(x.clone()))?;
            Ok(finite(&x, m) && f <= *d)
        };
        while ok(hi)? {
            lo = hi;
            hi *= 2;
        }
        while lo + 1 < hi {
            let j = (lo + hi) / 2;
            if ok(j)? {
                lo = j;
            } else {
                hi = j;
            }
        }
        if lo <= 4 {
            return Err("no admissible next digit".to_string());
        }
        a.push(Big::from_u64(lo as u64));
    }
    if forward(&BV::Y(a.clone()))? != *d {
        return Err("no matching letter found".to_string());
    }
    Ok(BV::Y(a))
}

/// Ordinary epsilon-leaf name conversion.
pub fn translate(
    d: &BV,
    bt: bool,
    change: Option<&dyn Fn(&BV) -> Result<BV, String>>,
    check: bool,
) -> Result<BV, String> {
    if d.is_empty() || *d >= border(bt) {
        return Err("only strictly before D".to_string());
    }
    if check {
        dc::least(bt, d)?;
    }
    let old = s::leaves(bt, d)?;
    let mut rename_map: HashMap<BV, BV> = HashMap::new();
    for (i, e) in old.iter().enumerate() {
        rename_map.insert(e.clone(), s::epsilon(bt, i as i64)?);
    }
    let a = s::rename(bt, d, &rename_map)?;
    let b = if bt {
        reverse(&a, old.len())?
    } else {
        forward(&a)?
    };
    let mut table: HashMap<BV, BV> = HashMap::new();
    let mut vals: Vec<BV> = Vec::new();
    for (i, e) in old.iter().enumerate() {
        let key = s::epsilon(!bt, i as i64)?;
        let value = match change {
            Some(f) => f(e)?,
            None => {
                let idx = s::index(bt, e)?;
                s::epsilon(!bt, idx)?
            }
        };
        vals.push(value.clone());
        table.insert(key, value);
    }
    if check {
        let mut have: BTreeSet<BV> = BTreeSet::new();
        for x in s::leaves(!bt, &b)? {
            have.insert(x);
        }
        let want: BTreeSet<BV> = table.values().cloned().collect();
        if have != want {
            return Err("epsilon leaf set changed after side switch".to_string());
        }
        for w in vals.windows(2) {
            if w[0] >= w[1] {
                return Err("ordinary leaf correspondence not strictly order preserving".to_string());
            }
        }
    }
    let z = s::rename(!bt, &b, &table)?;
    if check {
        dc::least(!bt, &z)?;
    }
    Ok(z)
}

/// Switch sides for D star e_1 ... star e_k[V], allowing arbitrary old epsilon names.
pub fn right(
    d: &BV,
    bt: bool,
    change: Option<&dyn Fn(&BV) -> Result<BV, String>>,
    check: bool,
) -> Result<BV, String> {
    let sb = star_border(bt)?;
    if !(*d >= border(bt) && *d < sb) {
        return Err("only from D to before D star D".to_string());
    }
    if check {
        dc::least(bt, d)?;
    }
    let default_change;
    let change_fn: &dyn Fn(&BV) -> Result<BV, String> = match change {
        Some(f) => f,
        None => {
            default_change = move |e: &BV| -> Result<BV, String> {
                let idx = s::index(bt, e)?;
                s::epsilon(!bt, idx)
            };
            &default_change
        }
    };
    let p = dc::tree(bt, d)?;
    let mut z = border(!bt);
    for v in &p.children {
        let packed = dc::pack(bt, v)?;
        let w = translate(&packed, bt, Some(change_fn), check)?;
        z = if bt {
            BV::Y(gy::star(z.y(), w.y())?)
        } else {
            BV::Bt(tg::star(z.bt(), w.bt())?)
        };
    }
    if !p.exponent.is_empty() {
        let e = s::map_cnf(&p.exponent, bt, change_fn)?;
        z = if bt {
            BV::Y(gy::weak(z.y(), e.y())?)
        } else {
            BV::Bt(tg::weak(z.bt(), e.bt())?)
        };
    }
    if check {
        dc::least(!bt, &z)?;
    }
    Ok(z)
}

pub fn _unused(_: &BtForest) {}
