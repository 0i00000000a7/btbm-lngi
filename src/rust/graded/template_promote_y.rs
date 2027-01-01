//! Y double-bare real head direct promotion.

use super::blocks;
use super::graft_y as gy;
use super::ordinal_y as oy;
use super::strong as st;
use super::template_y_weak as yy;
use super::template_y_weak_epsilon as ep;
use super::val::BV;
use super::wy;
use crate::Big;
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct LayerY {
    pub kids: Vec<Vec<Big>>,
    pub ordinary: Vec<Big>,
}

impl yy::NameToWord for LayerY {
    fn to_word(&self) -> Option<Vec<Big>> {
        None
    }
}

pub fn p_word() -> Vec<Big> {
    let mut p = st::base_word();
    p.push(Big::from_u64(4));
    p
}

fn owner(t: &[Big], j: usize) -> Big {
    for i in (0..j).rev() {
        if t[i] < t[j] {
            return t[i].clone();
        }
    }
    panic!("owner not found");
}

pub fn stop(t: &[Big], mut j: usize, m: &Big) -> usize {
    while j < t.len() && t[j] > *m {
        j += 1;
    }
    j
}

pub fn events(t: &[Big], start: usize) -> Vec<(usize, usize, i64)> {
    let mut out = Vec::new();
    let mut j = start;
    while j < t.len() {
        let m = owner(t, j);
        if t[j] == m.add_u64(1) {
            let z = stop(t, j, &m);
            out.push((j, z, 1));
            j = z;
        } else {
            let delta = t[j].sub(&m).to_i64().unwrap_or(0);
            out.push((j, j + 1, delta));
            j += 1;
        }
    }
    out
}

pub fn internal(t: &[Big]) -> bool {
    t.len() >= 3 && t[..3] == p_word()[..] && st::internal_word(t)
}

pub fn level_word(t: &[Big]) -> bool {
    t.len() >= 3
        && t[..3] == p_word()[..]
        && t[3..].iter().all(|x| *x >= Big::from_u64(7))
        && events(t, 3).iter().all(|(_, _, d)| *d != 2)
        && internal(t)
}

pub fn rise(d: &[Big]) -> Result<Vec<Big>, String> {
    if d.is_empty() || d[0] != Big::from_u64(4) || d[1..].iter().any(|v| *v <= Big::from_u64(4)) {
        return Err("need a single block starting with 4".to_string());
    }
    let mut w = st::base_word();
    w.extend_from_slice(d);
    let a = wy::encode(&w, false).map_err(|e| e.to_string())?;
    let mut result: wy::Table = a[..3].to_vec();
    for c in &a[2..] {
        let mut col: wy::Column = c[..2].to_vec();
        col.push(c[1].clone());
        for v in &c[2..] {
            col.push(wy::moved(v, 2, 1));
        }
        result.push(col);
    }
    let word = wy::decode(&result, false).map_err(|e| e.to_string())?;
    Ok(word[3..].to_vec())
}

pub fn lower(d: &[Big]) -> Result<Vec<Big>, String> {
    if d.is_empty() || d[0] != Big::from_u64(7) || d[1..].iter().any(|x| *x <= Big::from_u64(7)) {
        return Err("need a single block whose first entry is 7".to_string());
    }
    let mut w = p_word();
    w.extend_from_slice(d);
    let a = wy::encode(&w, false).map_err(|e| e.to_string())?;
    let mut result: wy::Table = a[..2].to_vec();
    for c in &a[3..] {
        if c[2] != c[1]
            || c[3..]
                .iter()
                .any(|v| wy::pairs(v).iter().any(|(_, z)| *z == 2))
        {
            return Err("cannot delete position 2".to_string());
        }
        let mut col: wy::Column = c[..2].to_vec();
        for v in &c[3..] {
            col.push(wy::moved(v, 3, -1));
        }
        result.push(col);
    }
    let word = wy::decode(&result, false).map_err(|e| e.to_string())?;
    Ok(word[2..].to_vec())
}

pub fn hat(t: &[Big]) -> Vec<Big> {
    let p = p_word();
    if t == p.as_slice() {
        return Vec::new();
    }
    let ev = events(t, 3);
    let (_, _, delta) = ev[ev.len() - 1];
    if delta == 3 {
        let mut out = t[2..t.len() - 1].to_vec();
        out.push(t[t.len() - 1].sub_u64(1));
        out
    } else {
        t[2..].to_vec()
    }
}

pub fn demand(d: &[Big]) -> Vec<Big> {
    let p = p_word();
    if d.len() == 1 || d[1] <= Big::from_u64(7) {
        return p;
    }
    let mut t = st::base_word();
    t.extend_from_slice(d);
    for (i, _, delta) in events(&t, 3) {
        if t[i] <= Big::from_u64(7) {
            return t[..i].to_vec();
        }
        if delta == 2 {
            let mut out = t[..i].to_vec();
            out.push(t[i].add_u64(1));
            return out;
        }
    }
    t
}

pub fn encode(t: &[Big], check: bool) -> Result<Vec<Vec<Big>>, String> {
    if check && !level_word(t) {
        return Err("input is not a 124 lifted word".to_string());
    }
    let mut cuts: Vec<usize> = t
        .iter()
        .enumerate()
        .filter(|(_, x)| **x == Big::from_u64(7))
        .map(|(i, _)| i)
        .collect();
    cuts.push(t.len());
    let h = hat(&t[..cuts[0]]);
    let mut rest: Vec<Vec<Big>> = Vec::new();
    for w in cuts.windows(2) {
        rest.push(lower(&t[w[0]..w[1]])?);
    }
    let mut out: Vec<Vec<Big>> = Vec::new();
    if !h.is_empty() && (rest.is_empty() || h >= rest[0]) {
        out.push(h);
    }
    out.extend(rest);
    Ok(out)
}

pub fn decode(c: &[Vec<Big>], check: bool) -> Result<Vec<Big>, String> {
    if c.is_empty() {
        return Ok(p_word());
    }
    if check {
        if c.windows(2).any(|w| w[0] < w[1]) {
            return Err("need a non-increasing word with permitted double-bare letters".to_string());
        }
        for d in c {
            match st::least(d)? {
                None => return Err("need a non-increasing word with permitted double-bare letters".to_string()),
                Some(_) => {}
            }
        }
    }
    let mut t = demand(&c[0]);
    let mut rest: &[Vec<Big>] = c;
    if hat(&t) == c[0] {
        rest = &c[1..];
    }
    for d in rest {
        t.extend(rise(d)?);
    }
    Ok(t)
}

pub fn cut(h: &[Big]) -> Result<yy::YCode<LayerY>, String> {
    if h.is_empty() || h[0] != Big::from_u64(4) || h[1..].iter().any(|x| *x < Big::from_u64(7)) {
        return Err("must be a double-bare real head".to_string());
    }
    let mut t = st::base_word();
    t.extend_from_slice(h);
    let mut out: yy::YCode<LayerY> = Vec::new();
    out.push(yy::YItem::Num(1));
    out.push(yy::YItem::Num(2));
    out.push(yy::YItem::Num(4));
    let mut j = 3usize;
    while j < t.len() {
        let m = owner(&t, j);
        if t[j] >= m.add_u64(3) {
            out.push(yy::YItem::Num(t[j].to_i64().unwrap_or(0)));
            j += 1;
            continue;
        }
        let mut kids: Vec<Vec<Big>> = Vec::new();
        while j < t.len() && t[j] == m.add_u64(2) {
            let right = stop(&t, j + 1, &m.add_u64(2));
            let kid: Vec<Big> = t[j..right]
                .iter()
                .map(|x| x.sub(&m).add_u64(2))
                .collect();
            kids.push(kid);
            j = right;
        }
        if kids.windows(2).any(|w| w[0] < w[1]) {
            return Err("sibling order error".to_string());
        }
        let right = stop(&t, j, &m);
        let mut z = vec![Big::one()];
        for x in &t[j..right] {
            z.push(x.sub(&m).add_u64(1));
        }
        if !gy::thin_standard(&z) {
            return Err("ordinary tail is not a relative standard thin word".to_string());
        }
        out.push(yy::YItem::Weak(yy::WeakY {
            owner: m.to_i64().unwrap_or(0),
            name: LayerY {
                kids,
                ordinary: oy::log_omega(&z)?,
            },
        }));
        j = right;
    }
    Ok(out)
}

pub fn join(g: &yy::YCode<LayerY>) -> Result<Vec<Big>, String> {
    let mut out: Vec<Big> = Vec::new();
    for a in g {
        match a {
            yy::YItem::Weak(w) => {
                for kid in &w.name.kids {
                    for v in kid {
                        out.push(v.add_u64((w.owner - 2) as u64));
                    }
                }
                let tp = gy::thin_power(&w.name.ordinary)?;
                for v in &tp[1..] {
                    out.push(v.add_u64((w.owner - 1) as u64));
                }
            }
            yy::YItem::Num(n) => out.push(Big::from_u64(*n as u64)),
        }
    }
    Ok(out[2..].to_vec())
}

pub fn skeleton(g: &yy::YCode<LayerY>) -> Result<Vec<Vec<Big>>, String> {
    let fl = yy::finite_thin_labels(&[g]);
    let z = yy::thin_build(g, Some(&fl))?;
    encode(&z, true)
}

pub fn restore(g: &[Vec<Big>]) -> Result<yy::YCode<Vec<Big>>, String> {
    let w = decode(g, true)?;
    yy::code(&w, false)
}

pub fn admits(h: &[Big]) -> bool {
    let g = match cut(h) {
        Ok(g) => g,
        Err(_) => return false,
    };
    match join(&g) {
        Ok(x) if x == h.to_vec() => {}
        _ => return false,
    }
    for w in yy::names(&g) {
        for e in &w.kids {
            if *e >= h.to_vec() || matches!(st::least(e), Ok(None)) {
                return false;
            }
        }
    }
    let fl = yy::finite_thin_labels(&[&g]);
    let t = match yy::thin_build(&g, Some(&fl)) {
        Ok(t) => t,
        Err(_) => return false,
    };
    level_word(&t)
}

pub fn higher_solid(
    h: &[Big],
) -> Result<(Vec<Vec<Big>>, Vec<BV>, Vec<Vec<Big>>), String> {
    let g = cut(h)?;
    let mut seen: HashSet<LayerY> = HashSet::new();
    let mut ws: Vec<LayerY> = Vec::new();
    for w in yy::names(&g) {
        if seen.insert(w.clone()) {
            ws.push(w);
        }
    }
    let mut table: HashMap<Vec<Big>, (Vec<Big>, Vec<Big>)> = HashMap::new();
    let mut tails: BTreeSet<Vec<Big>> = BTreeSet::new();
    for w in &ws {
        tails.insert(w.ordinary.clone());
        for e in &w.kids {
            let (f, v) = gy::unweak(e)?;
            tails.insert(v.clone());
            table.insert(e.clone(), (f, v));
        }
    }
    let mut cnfs: HashMap<Vec<Big>, ep::Cnf> = HashMap::new();
    let mut old_set: BTreeSet<BV> = BTreeSet::new();
    for v in &tails {
        let c = ep::cnf(&BV::Y(v.clone()), false)?;
        for z in ep::leaves(&c) {
            if let ep::NameVal::Bv(b) = z {
                old_set.insert(b);
            }
        }
        cnfs.insert(v.clone(), c);
    }
    let old: Vec<BV> = old_set.into_iter().collect();
    let mut high_set: BTreeSet<Vec<Big>> = BTreeSet::new();
    for (f, _) in table.values() {
        high_set.insert(f.clone());
    }
    let high: Vec<Vec<Big>> = high_set.into_iter().collect();
    let mut earlier: HashMap<ep::NameVal, BV> = HashMap::new();
    for (j, z) in old.iter().enumerate() {
        let eps = ep::epsilon(j as i64, false)?;
        earlier.insert(ep::NameVal::Bv(z.clone()), eps);
    }
    let mut later: HashMap<Vec<Big>, Vec<Big>> = HashMap::new();
    for (j, f) in high.iter().enumerate() {
        let eps = ep::epsilon(old.len() as i64 + j as i64, false)?;
        later.insert(f.clone(), eps.into_y());
    }
    let mut rebound: HashMap<Vec<Big>, Vec<Big>> = HashMap::new();
    for (v, c) in &cnfs {
        let r = ep::restore_cnf(c, false, Some(&earlier))?;
        rebound.insert(v.clone(), r.into_y());
    }
    let mut mapping: HashMap<LayerY, Vec<Big>> = HashMap::new();
    for w in &ws {
        let mut out: Vec<Big> = Vec::new();
        for e in &w.kids {
            let (f, v) = &table[e];
            let mut arg = later[f].clone();
            arg.extend_from_slice(&rebound[v]);
            out.extend(oy::exp_omega(&arg)?);
        }
        out.extend_from_slice(&rebound[&w.ordinary]);
        mapping.insert(w.clone(), out);
    }
    let u = yy::build(&yy::relabel(&g, &mapping), None)?;
    Ok((encode(&u, true)?, old, high))
}

pub fn unroll(
    c: &[Vec<Big>],
    old: &[BV],
    high: &[Vec<Big>],
) -> Result<Vec<Big>, String> {
    let g = restore(c)?;
    let mut low: HashMap<ep::NameVal, BV> = HashMap::new();
    for (i, x) in old.iter().enumerate() {
        let eps = ep::epsilon(i as i64, false)?;
        low.insert(ep::NameVal::Bv(eps), x.clone());
    }
    let mut tags: HashMap<Vec<Big>, Vec<Big>> = HashMap::new();
    for (i, x) in high.iter().enumerate() {
        let eps = ep::epsilon(old.len() as i64 + i as i64, false)?;
        tags.insert(eps.into_y(), x.clone());
    }
    let restore_old = |u: &BV| -> Result<Vec<Big>, String> {
        let v = ep::cnf(u, false)?;
        for leaf in ep::leaves(&v) {
            if !low.contains_key(&leaf) {
                return Err("old tail contains a high name".to_string());
            }
        }
        Ok(ep::restore_cnf(&v, false, Some(&low))?.into_y())
    };
    let parse = |v: &[Big]| -> Result<LayerY, String> {
        let parts = blocks::split_y(v, false)?;
        let mut kids: Vec<Vec<Big>> = Vec::new();
        let mut j = 0usize;
        while j < parts.len() {
            let x = oy::log_omega(&oy::thin(&parts[j])?)?;
            if x.is_empty() {
                break;
            }
            let z = blocks::split_y(&x, false)?[0].clone();
            if !tags.contains_key(&z) {
                break;
            }
            let rest = x[z.len()..].to_vec();
            let ro = restore_old(&BV::Y(rest))?;
            kids.push(gy::weak(&tags[&z], &ro)?);
            j += 1;
        }
        let tail = blocks::pack_y(&parts[j..]);
        let ordinary = restore_old(&BV::Y(tail))?;
        Ok(LayerY { kids, ordinary })
    };
    let mut mapping: HashMap<Vec<Big>, LayerY> = HashMap::new();
    for v in yy::names(&g) {
        if !mapping.contains_key(&v) {
            mapping.insert(v.clone(), parse(&v)?);
        }
    }
    join(&yy::relabel(&g, &mapping))
}

