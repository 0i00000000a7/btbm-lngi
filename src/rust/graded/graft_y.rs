//! Root blocks starting at 4, grafting another block or an ordinary ordinal.

use super::blocks;
use super::common;
use super::cross;
use super::normal_y;
use super::ordinal_y as oy;
use super::strong as st;
use super::wy::{self, Word};
use crate::Big;
fn one() -> Big {
    Big::one()
}
fn from(n: u64) -> Big {
    Big::from_u64(n)
}

pub fn unit() -> Word {
    vec![one()]
}

pub fn thin_standard(w: &[Big]) -> bool {
    if w == [one()] {
        return true;
    }
    if w.len() < 2
        || w[0] != one()
        || w[1] != from(2)
        || w[2..].iter().any(|a| *a < from(2))
    {
        return false;
    }
    st::scan(w)
}

fn construct(v: &[Big]) -> Result<Word, String> {
    if v.is_empty() {
        return Ok(unit());
    }
    let mut out = vec![one()];
    for z in blocks::split_y(v, false)? {
        let mut a = oy::log_omega(&oy::thin(&z)?)?;
        let cut = common::floor_epsilon_y(&a)?;
        if !cut.is_empty() {
            let f = st::form(&cut, false)?;
            out.extend_from_slice(&f[1..]);
            if a.len() >= cut.len()
                && a[..cut.len()] == cut[..]
                && (a.len() == cut.len() || a[cut.len()] == one())
            {
                a = a[cut.len()..].to_vec();
            }
        } else {
            out.push(from(2));
        }
        if a >= z {
            return Err("weak region parameter did not descend".to_string());
        }
        let tp = thin_power(&a)?;
        for x in &tp[1..] {
            out.push(x.add_u64(1));
        }
    }
    Ok(out)
}

fn slow(v: &[Big]) -> Result<Word, String> {
    if v.is_empty() {
        return Ok(unit());
    }
    let y = oy::exp_omega(v)?;
    let mut t = vec![one(), from(2), y[1].add_u64(3)];
    loop {
        let x = normal_y::normalize(&t).map_err(|e| e.to_string())?;
        if x == y {
            return Ok(t);
        }
        if x < y {
            return Err("thin upper cover did not cover target".to_string());
        }
        if t[t.len() - 1] == from(2) {
            t.pop();
        } else {
            let j = cross::first(|i| {
                wy::step(&t, i as usize, false)
                    .ok()
                    .map(|s| normal_y::normalize(&s).map(|n| n >= y).unwrap_or(false))
                    .unwrap_or(false)
            })?;
            t = wy::step(&t, j as usize, false).map_err(|e| e.to_string())?;
        }
    }
}

pub fn thin_power(v: &[Big]) -> Result<Word, String> {
    let t = construct(v)?;
    if thin_standard(&t) && oy::log_omega(&t)? == v {
        return Ok(t);
    }
    slow(v)
}

pub fn solid(f: &[Big]) -> bool {
    !f.is_empty() && f[0] >= from(4) && f[1..].iter().all(|x| *x >= f[0].add_u64(2))
}

pub fn weak(f: &[Big], v: &[Big]) -> Result<Word, String> {
    if !solid(f) {
        return Err("need a root block without outer weak tail".to_string());
    }
    let tp = thin_power(v)?;
    let mut out = f.to_vec();
    for j in &tp[1..] {
        out.push(f[0].sub_u64(1).add(j));
    }
    Ok(out)
}

pub fn unweak(d: &[Big]) -> Result<(Word, Word), String> {
    let target = d[0].add_u64(1);
    let i = d.iter().position(|x| *x == target).unwrap_or(d.len());
    let mut tail = vec![one()];
    for z in &d[i..] {
        tail.push(z.add_u64(1).sub(&d[0]));
    }
    if !thin_standard(&tail) {
        return Err("weak tail is not a relative standard thin word".to_string());
    }
    Ok((d[..i].to_vec(), oy::log_omega(&tail)?))
}

pub fn lower(a: &[Big], d: &[Big]) -> Result<bool, String> {
    if a == [one(), from(2)] {
        return Ok(true);
    }
    st::permits_y(a, d)
}

pub fn can_weak(a: &[Big], f: &[Big], v: &[Big]) -> Result<bool, String> {
    if !wy::standard(v) {
        return Ok(false);
    }
    let d = weak(f, v)?;
    let mut ad = a.to_vec();
    ad.extend_from_slice(&d);
    Ok(lower(a, &d)? && thin_power(v)? < ad)
}

pub fn star(f: &[Big], e: &[Big]) -> Result<Word, String> {
    if !solid(f)
        || e.is_empty()
        || !(from(4) <= e[0] && e[0] <= f[0])
        || e[1..].iter().any(|t| *t <= e[0])
    {
        return Err("need solid block f and valid root block e".to_string());
    }
    let mut out = f.to_vec();
    for t in e {
        out.push(f[0].add(t).sub_u64(2));
    }
    Ok(out)
}

pub fn children(f: &[Big]) -> Result<(Word, Vec<Word>), String> {
    if !solid(f) {
        return Err("need solid block f".to_string());
    }
    let mut h = f[0].mul_u64(2).sub_u64(2);
    let mut c: Vec<usize> = Vec::new();
    for j in 1..f.len() {
        if f[j] <= h {
            c.push(j);
            h = f[j].clone();
        }
    }
    c.push(f.len());
    let mut kids = Vec::new();
    for w in c.windows(2) {
        let mut k = Vec::new();
        for x in &f[w[0]..w[1]] {
            k.push(x.sub(&f[0]).add_u64(2));
        }
        kids.push(k);
    }
    Ok((f[..c[0]].to_vec(), kids))
}

pub fn can_star(a: &[Big], f: &[Big], e: &[Big]) -> Result<bool, String> {
    let d = star(f, e)?;
    let (_, kids) = children(f)?;
    if !lower(a, &d)? || e >= d.as_slice() || (!kids.is_empty() && kids[kids.len() - 1].as_slice() < e) {
        return Ok(false);
    }
    let c = st::least(e)?;
    let mut ad = a.to_vec();
    ad.extend_from_slice(&d);
    Ok(match c {
        None => false,
        Some(c) => c < ad,
    })
}
