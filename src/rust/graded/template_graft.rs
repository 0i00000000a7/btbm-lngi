//! Last weak region and last double-bare decomposition of BT blocks.

use super::bt::{copy_forest, BtCol, BtForest};
use super::embedding::bt_standard;
use super::template_support::{analyze, blocks, floor, move_block, place, root, Support};

pub fn head_col() -> BtCol {
    vec![(0, BtForest::new()), (0, BtForest::new())]
}

pub fn mix_col() -> BtCol {
    vec![(1, BtForest::new()), (0, BtForest::new())]
}

pub fn low_col() -> BtCol {
    vec![(1, BtForest::new())]
}

pub fn solid(f: &BtForest) -> bool {
    !f.is_empty() && f[0] == head_col() && !f.contains(&low_col())
}

pub fn last_mixed(f: &BtForest) -> Option<BtForest> {
    if !f.contains(&mix_col()) {
        return None;
    }
    let k = f.len() - 1 - f.iter().rev().position(|x| *x == mix_col()).unwrap();
    let mut out = BtForest(vec![head_col()]);
    out.extend(move_block(&BtForest(f[k + 1..].to_vec()), (k + 1) as i64, 1));
    Some(out)
}

pub fn star(f: &BtForest, e: &BtForest) -> Result<BtForest, String> {
    if !solid(f) || e.is_empty() || e[0] != head_col() {
        return Err("both blocks must start with double bare".to_string());
    }
    let mut out = f.clone();
    out.push(mix_col());
    out.extend(move_block(&BtForest(e[1..].to_vec()), 1, f.len() as i64 + 1));
    Ok(out)
}

pub fn weak(f: &BtForest, v: &BtForest) -> Result<BtForest, String> {
    if !solid(f) {
        return Err("need solid block before grafting".to_string());
    }
    let mut out = f.clone();
    for c in v {
        if c.is_empty() {
            out.push(low_col());
        } else {
            let moved = copy_forest(&BtForest(vec![c.clone()]), 0, f.len() as i64 + 1, -1, &BtForest::new());
            out.push(moved[0].clone());
        }
    }
    Ok(out)
}

pub fn lower(a: &BtForest, d: &BtForest) -> bool {
    if *a == root() {
        return true;
    }
    match blocks(a) {
        Ok(b) => b.last().map(|x| *x >= *d).unwrap_or(false),
        Err(_) => false,
    }
}

pub fn can_star(a: &BtForest, f: &BtForest, e: &BtForest, check: bool) -> bool {
    let d = match star(f, e) {
        Ok(d) => d,
        Err(_) => return false,
    };
    let u = last_mixed(f);
    if !lower(a, &d) || *e >= d || (u.as_ref().map(|x| *x < *e).unwrap_or(false)) {
        return false;
    }
    match analyze(e, check) {
        Err(_) => false,
        Ok(v) => v.minimum < place(a, &d),
    }
}

pub fn can_weak(a: &BtForest, f: &BtForest, v: &BtForest, check: bool) -> bool {
    let d = match weak(f, v) {
        Ok(d) => d,
        Err(_) => return false,
    };
    lower(a, &d) && *v < place(a, &d) && (!check || bt_standard(v))
}

pub fn support_floor(v: &BtForest, d: &BtForest) -> BtForest {
    if v.is_empty() {
        return root();
    }
    let n = (1..v.len())
        .find(|j| v[*j].is_empty())
        .unwrap_or(v.len());
    floor(&BtForest(v[..n].to_vec()), d)
}

pub fn support_star(f: &BtForest, e: &BtForest, check: bool) -> Result<BtForest, String> {
    let d = star(f, e)?;
    let u = last_mixed(f);
    if *e >= d || u.as_ref().map(|x| *x < *e).unwrap_or(false) {
        return Err("last double-bare internal comparison failed".to_string());
    }
    let a = analyze(f, check)?.minimum;
    let b = support_floor(&analyze(e, check)?.minimum, &d);
    Ok(if a > b { a } else { b })
}

pub fn support_weak(f: &BtForest, v: &BtForest, check: bool) -> Result<BtForest, String> {
    if check && !bt_standard(v) {
        return Err("last weak region material is not standard".to_string());
    }
    let d = weak(f, v)?;
    let a = analyze(f, check)?.minimum;
    let b = support_floor(v, &d);
    Ok(if a > b { a } else { b })
}

pub fn large_base(f: &BtForest) -> bool {
    !f.is_empty()
        && !f[0].is_empty()
        && f[0][0].0 == 0
        && f[0] != vec![(0, BtForest::new())]
        && !f.contains(&low_col())
}

pub fn previous(f: &BtForest) -> Option<BtForest> {
    for j in (1..f.len()).rev() {
        let c = &f[j];
        if c.len() > 1 && *c == {
            let mut v = low_col();
            v.extend(vec![(0, BtForest::new()); c.len() - 1]);
            v
        } {
            let mut out = BtForest(vec![vec![(0, BtForest::new()); c.len()]]);
            out.extend(move_block(&BtForest(f[j + 1..].to_vec()), (j + 1) as i64, 1));
            return Some(out);
        }
    }
    None
}

pub fn wide_star(f: &BtForest, e: &BtForest) -> Result<BtForest, String> {
    if !large_base(f)
        || e.is_empty()
        || e[0].len() < 2
        || e[0] != vec![(0, BtForest::new()); e[0].len()]
    {
        return Err("need strong block head and all-bare new root of width >= 2".to_string());
    }
    let mut out = f.clone();
    let mut col = low_col();
    col.extend(e[0][1..].iter().cloned());
    out.push(col);
    out.extend(move_block(&BtForest(e[1..].to_vec()), 1, f.len() as i64 + 1));
    Ok(out)
}

pub fn wide_weak(f: &BtForest, v: &BtForest) -> Result<BtForest, String> {
    if !large_base(f) {
        return Err("need strong block head without single-bare direct child".to_string());
    }
    let mut out = f.clone();
    for c in v {
        if c.is_empty() {
            out.push(low_col());
        } else {
            let moved = copy_forest(&BtForest(vec![c.clone()]), 0, f.len() as i64 + 1, -1, &BtForest::new());
            out.push(moved[0].clone());
        }
    }
    Ok(out)
}

pub fn wide_gate(a: &BtForest, f: &BtForest, e: &BtForest, check: bool) -> bool {
    let d = match wide_star(f, e) {
        Ok(d) => d,
        Err(_) => return false,
    };
    let u = previous(f);
    if !lower(a, &d) || *e >= d || u.as_ref().map(|x| *x < *e).unwrap_or(false) {
        return false;
    }
    match analyze(e, check) {
        Err(_) => false,
        Ok(v) => v.minimum < place(a, &d),
    }
}

pub fn peel(d: &BtForest) -> Result<(&'static str, BtForest, BtForest), String> {
    if d.is_empty() || !d.iter().all(|c| !c.is_empty()) || d[1..].iter().any(|c| c[0].0 == 0) {
        return Err("need a single root child tree".to_string());
    }
    if d[0] == vec![(0, BtForest::new())] {
        return Ok(("base", d.clone(), BtForest::new()));
    }
    if d.contains(&low_col()) {
        let j = d.iter().position(|c| *c == low_col()).unwrap();
        let f = BtForest(d[..j].to_vec());
        let v: BtForest = d[j..]
            .iter()
            .map(|c| {
                if *c == low_col() {
                    Vec::new()
                } else {
                    copy_forest(&BtForest(vec![c.clone()]), 0, -(j as i64) - 1, -1, &BtForest::new())[0].clone()
                }
            })
            .collect();
        if wide_weak(&f, &v)? != *d {
            return Err("last weak region cannot be independently rerooted".to_string());
        }
        return Ok(("weak", f, v));
    }
    if let Some(e) = previous(d) {
        let f = BtForest(d[..d.len() - e.len()].to_vec());
        if wide_star(&f, &e)? != *d {
            return Err("pruned subtree contains illegal old indices".to_string());
        }
        return Ok(("star", f, e));
    }
    Ok(("base", d.clone(), BtForest::new()))
}

pub fn recursive_minimum(d: &BtForest) -> Result<BtForest, String> {
    let (kind, f, arg) = peel(d)?;
    if kind == "base" {
        return Ok(analyze(d, true)?.minimum);
    }
    let a = recursive_minimum(&f)?;
    let y = if kind == "weak" {
        if !bt_standard(&arg) {
            return Err("last weak region is not a standard forest".to_string());
        }
        arg
    } else {
        let u = previous(&f);
        if !(arg < *d) || u.as_ref().map(|x| *x < arg).unwrap_or(false) {
            return Err("child root blocks out of order".to_string());
        }
        recursive_minimum(&arg)?
    };
    let b = support_floor(&y, d);
    Ok(if a > b { a } else { b })
}

pub fn _unused(_s: &Support) {}
