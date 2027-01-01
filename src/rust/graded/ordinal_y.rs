//! Native rank operations on weak-magma ω-Y words.

use super::normal_y;
use super::wy::{self, Word};
use crate::Big;

fn one() -> Big {
    Big::one()
}
fn from(n: u64) -> Big {
    Big::from_u64(n)
}

pub fn components(y: &[Big]) -> Vec<Word> {
    for v in y {
        if *v <= Big::zero() {
            panic!("entries must be positive");
        }
    }
    if !y.is_empty() && y[0] != one() {
        panic!("word must start with 1");
    }
    let mut cuts: Vec<usize> = y
        .iter()
        .enumerate()
        .filter(|(_, v)| **v == one())
        .map(|(i, _)| i)
        .collect();
    cuts.push(y.len());
    let mut out = Vec::new();
    for w in cuts.windows(2) {
        out.push(y[w[0]..w[1]].to_vec());
    }
    out
}

pub fn concat(pieces: &[Word]) -> Word {
    let mut out = Vec::new();
    for p in pieces {
        out.extend(p.iter().cloned());
    }
    out
}

pub fn is_thin(y: &[Big]) -> bool {
    components(y)
        .iter()
        .all(|c| c.len() == 1 || c[1] == from(2))
}

fn thin_component(c: &[Big]) -> Result<Word, String> {
    if c.len() == 1 || c[1] == from(2) {
        return Ok(c.to_vec());
    }
    let (a, p) = wy::packed(c, false).map_err(|e| e.to_string())?;
    let lambda0 = wy::extend(&wy::bottom(), 0, 0).unwrap();
    let last = normal_y::through_pub(&a, 0, Some(&lambda0));
    if last < 1 {
        return Err("missing strong subtree".to_string());
    }
    let t = normal_y::split_block(&a, &p, 0, &lambda0, last as usize)
        .map_err(|e| e.to_string())?;
    let result = wy::decode(&t, false).map_err(|e| e.to_string())?;
    if !is_thin(&result) {
        return Err("strong first child remains after split".to_string());
    }
    Ok(result)
}

pub fn thin(y: &[Big]) -> Result<Word, String> {
    let mut pieces = Vec::new();
    for c in components(y) {
        pieces.push(thin_component(&c)?);
    }
    Ok(concat(&pieces))
}

pub fn multiply(a: &[Big], y: &[Big]) -> Result<Word, String> {
    if a.is_empty() || components(a).len() != 1 {
        return Err("left factor must have exactly one root".to_string());
    }
    let mut out = Vec::new();
    for t in components(&thin(y)?) {
        out.extend(a.iter().cloned());
        out.extend(t[1..].iter().cloned());
    }
    Ok(out)
}

fn check_base(a: &[Big]) -> Result<(), String> {
    if a.len() < 2 || a[0] != one() || a[1] != from(2) || a[2..].iter().any(|n| *n <= from(2)) {
        return Err("base must be (1,2,...) with entries > 2".to_string());
    }
    Ok(())
}

pub fn power(a: &[Big], y: &[Big]) -> Result<Word, String> {
    check_base(a)?;
    let mut out = vec![one()];
    for t in components(&thin(y)?) {
        out.extend(a[1..].iter().cloned());
        for x in &t[1..] {
            out.push(x.add_u64(1));
        }
    }
    Ok(out)
}

pub fn exp_omega(y: &[Big]) -> Result<Word, String> {
    let p = power(&[one(), from(2)], y)?;
    normal_y::normalize(&p).map_err(|e| e.to_string())
}

pub fn log_digits(v: &[Big]) -> Word {
    let mut cuts: Vec<usize> = v
        .iter()
        .enumerate()
        .filter(|(_, x)| **x == from(2))
        .map(|(i, _)| i)
        .collect();
    cuts.push(v.len());
    let mut out = Vec::new();
    for w in cuts.windows(2) {
        let u = &v[w[0]..w[1]];
        let h = u
            .iter()
            .position(|x| *x == from(3))
            .unwrap_or(u.len());
        out.push(one());
        if h > 1 {
            out.extend(u[..h].iter().cloned());
        }
        for x in &u[h..] {
            out.push(x.sub_u64(1));
        }
    }
    out
}

pub fn log_omega(v: &[Big]) -> Result<Word, String> {
    if v.is_empty() || !is_thin(v) || v[1..].iter().any(|x| *x == one()) {
        return Err("need a single-root thin word".to_string());
    }
    let d = log_digits(v);
    normal_y::normalize(&d).map_err(|e| e.to_string())
}

pub fn epsilon(t: &[Big]) -> Result<Word, String> {
    let mut w = vec![one(), from(2), from(4)];
    for x in thin(t)? {
        w.push(x.add_u64(3));
    }
    normal_y::normalize(&w).map_err(|e| e.to_string())
}

pub fn next_epsilon(a: &[Big]) -> Result<Word, String> {
    check_base(a)?;
    if a[2..].iter().any(|x| *x == from(3)) {
        return Err("first 2 must not have a strength-1 child".to_string());
    }
    let mut w = a.to_vec();
    w.push(from(4));
    normal_y::normalize(&w).map_err(|e| e.to_string())
}
