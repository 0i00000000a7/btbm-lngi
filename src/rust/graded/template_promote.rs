//! Promote the first point of a double-bare block to the next layer's empty root.

use super::bt::{copy_forest, BtCol, BtForest};
use super::embedding::bt_standard;
use super::template_graft as gt;
use super::template_support as ts;
use super::template_weak as tw;
use super::template_y_weak_epsilon as ep;
use super::template_y_weak_epsilon::{Cnf, NameVal};
use super::val::BV;
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Layer {
    pub kids: Vec<BtForest>,
    pub ordinary: BtForest,
}

impl tw::NameToBt for Layer {
    fn to_bt(&self) -> Option<BtForest> {
        None
    }
}

fn zone(f: &BtForest, mut i: usize, x: i64, base: i64) -> Result<(usize, Layer), String> {
    let mut j = i;
    while j < f.len() && !f[j].is_empty() && f[j][0].0 >= x {
        j += 1;
    }
    if j == i {
        return Err("empty subregion".to_string());
    }
    let low: BtCol = vec![(x, BtForest::new())];
    let mut kids: Vec<BtForest> = Vec::new();
    let low_double: BtCol = vec![(x, BtForest::new()), (0, BtForest::new())];
    while i < j && f[i] == low_double {
        let mut k = i + 1;
        while k < j && f[k][0].0 > x {
            k += 1;
        }
        let r = base + i as i64;
        let mut e: BtForest = BtForest(vec![gt::head_col()]);
        e.extend(ts::move_block(&BtForest(f[i + 1..k].to_vec()), r, 1));
        let back = ts::move_block(&BtForest(e[1..].to_vec()), 1, r);
        if back != BtForest(f[i + 1..k].to_vec()) {
            return Err("child root block contains a gap reference".to_string());
        }
        kids.push(e);
        i = k;
    }
    if i < j && f[i] != low {
        return Err("strong child appears after a low child".to_string());
    }
    let mut old: BtForest = BtForest::new();
    for c in &f[i..j] {
        if *c == low {
            old.push(Vec::new());
        } else {
            let moved = copy_forest(
                &BtForest(vec![c.clone()]),
                0,
                -base - i as i64,
                -1,
                &BtForest::new(),
            );
            old.push(moved[0].clone());
        }
    }
    if kids.windows(2).any(|w| w[0] < w[1]) {
        return Err("siblings are not in non-increasing order".to_string());
    }
    Ok((j, Layer { kids, ordinary: old }))
}

fn extract(
    f: &BtForest,
    stack: &[Option<i64>],
    n: i64,
) -> Result<tw::Code<Layer>, String> {
    let mut i = 0usize;
    let mut out: tw::Code<Layer> = Vec::new();
    let mut stack = stack.to_vec();
    let mut n = n;
    let lookup = |p: i64, stack: &[Option<i64>]| -> Result<i64, String> {
        if p < 1 || p as usize >= stack.len() || stack[p as usize].is_none() {
            return Err("references an old empty root or a deleted position".to_string());
        }
        Ok(stack[p as usize].unwrap())
    };
    while i < f.len() {
        let c = &f[i];
        if c.is_empty() {
            return Err("internal empty column appears".to_string());
        }
        let x = c[0].0;
        let single: BtCol = vec![(x, BtForest::new())];
        let double: BtCol = vec![(x, BtForest::new()), (0, BtForest::new())];
        if *c == single || *c == double {
            let (j, w) = zone(f, i, x, stack.len() as i64 - i as i64)?;
            let parent = lookup(x, &stack)?;
            out.push(tw::Item::Weak(tw::Weak { parent, name: w }));
            for _ in 0..(j - i) {
                stack.push(None);
            }
            i = j;
        } else {
            let mut ns = stack.clone();
            ns.push(Some(n));
            let mut col: Vec<(i64, tw::Code<Layer>)> = Vec::new();
            for (q, h) in c {
                col.push((lookup(*q, &stack)?, extract(h, &ns, n + 1)?));
            }
            out.push(tw::Item::Col(col));
            stack.push(Some(n));
            n += 1;
            i += 1;
        }
    }
    Ok(out)
}

pub fn promote(d: &BtForest) -> Result<tw::Code<Layer>, String> {
    if d.is_empty() || d[0] != gt::head_col() {
        return Err("must be a double-bare head block".to_string());
    }
    let mut out: tw::Code<Layer> = vec![tw::Item::Col(Vec::new())];
    out.extend(extract(&BtForest(d[1..].to_vec()), &[None, Some(0)], 1)?);
    Ok(out)
}

fn install_rec(
    g: &[tw::Item<Layer>],
    stack: &[i64],
    n: i64,
) -> Result<BtForest, String> {
    let mut out: BtForest = BtForest::new();
    let mut stack = stack.to_vec();
    let mut n = n;
    for a in g {
        match a {
            tw::Item::Weak(w) => {
                let x = stack[w.parent as usize];
                for e in &w.name.kids {
                    out.push(vec![(x, BtForest::new()), (0, BtForest::new())]);
                    out.extend(ts::move_block(&BtForest(e[1..].to_vec()), 1, n));
                    n += e.len() as i64;
                }
                for c in &w.name.ordinary {
                    if c.is_empty() {
                        out.push(vec![(x, BtForest::new())]);
                    } else {
                        let moved = copy_forest(
                            &BtForest(vec![c.clone()]),
                            0,
                            n,
                            -1,
                            &BtForest::new(),
                        );
                        out.push(moved[0].clone());
                    }
                }
                n += w.name.ordinary.len() as i64;
            }
            tw::Item::Col(c) => {
                let mut ns = stack.clone();
                ns.push(n);
                let mut col: Vec<(i64, BtForest)> = Vec::new();
                for (q, h) in c {
                    col.push((stack[*q as usize], install_rec(h, &ns, n + 1)?));
                }
                out.push(col);
                n += 1;
                stack.push(n - 1);
            }
        }
    }
    Ok(out)
}

pub fn install(g: &tw::Code<Layer>) -> Result<BtForest, String> {
    if g.is_empty() || !matches!(&g[0], tw::Item::Col(c) if c.is_empty()) {
        return Err("must start with a new empty root".to_string());
    }
    let mut out: BtForest = BtForest(vec![gt::head_col()]);
    out.extend(install_rec(&g[1..], &[1], 2)?);
    Ok(out)
}

pub fn reduced(g: &tw::Code<Layer>) -> Result<BtForest, String> {
    let fl = tw::finite_labels(&[g]);
    tw::build(g, Some(&fl), &[], 0)
}

pub fn admits(d: &BtForest) -> bool {
    let g = match promote(d) {
        Ok(g) => g,
        Err(_) => return false,
    };
    match install(&g) {
        Ok(x) if x == *d => {}
        _ => return false,
    }
    match tw::admissible(&g) {
        Ok(true) => {}
        _ => return false,
    }
    let mut seen: HashSet<Layer> = HashSet::new();
    for w in tw::names(&g) {
        if !seen.insert(w.clone()) {
            continue;
        }
        if !w.ordinary.is_empty() && !bt_standard(&w.ordinary) {
            return false;
        }
        for e in &w.kids {
            if *e >= *d || !admits(e) {
                return false;
            }
        }
    }
    true
}

pub fn higher(
    d: &BtForest,
) -> Result<(tw::Code<Cnf>, Vec<BV>, Vec<BtForest>), String> {
    let g = promote(d)?;
    let mut seen: HashSet<Layer> = HashSet::new();
    let mut ws: Vec<Layer> = Vec::new();
    for w in tw::names(&g) {
        if seen.insert(w.clone()) {
            ws.push(w);
        }
    }
    let mut vs: HashMap<Layer, Cnf> = HashMap::new();
    let mut old_set: BTreeSet<BV> = BTreeSet::new();
    for w in &ws {
        let c = ep::cnf(&BV::Bt(w.ordinary.clone()), true)?;
        for z in ep::leaves(&c) {
            if let ep::NameVal::Bv(b) = z {
                old_set.insert(b);
            }
        }
        vs.insert(w.clone(), c);
    }
    let old: Vec<BV> = old_set.into_iter().collect();
    let mut high_set: BTreeSet<BtForest> = BTreeSet::new();
    for w in &ws {
        for e in &w.kids {
            high_set.insert(e.clone());
        }
    }
    let high: Vec<BtForest> = high_set.into_iter().collect();
    let mut earlier: HashMap<BV, i64> = HashMap::new();
    for (j, z) in old.iter().enumerate() {
        earlier.insert(z.clone(), j as i64);
    }
    let mut later: HashMap<BtForest, i64> = HashMap::new();
    for (j, e) in high.iter().enumerate() {
        later.insert(e.clone(), old.len() as i64 + j as i64);
    }
    let mut mapping: HashMap<Layer, Cnf> = HashMap::new();
    for w in &ws {
        let t = ep::rename_cnf(&vs[w], &earlier);
        let mut v: Vec<Cnf> = w
            .kids
            .iter()
            .map(|e| Cnf::Atom(ep::NameVal::Int(later[e])))
            .collect();
        match t {
            Cnf::Atom(_) => v.push(t),
            Cnf::List(list) => v.extend(list),
        }
        let out = if v.len() == 1 && matches!(v[0], Cnf::Atom(_)) {
            v.remove(0)
        } else {
            Cnf::List(v)
        };
        mapping.insert(w.clone(), out);
    }
    Ok((tw::relabel(&g, &mapping), old, high))
}

pub fn finite_epsilon(d: &BtForest) -> Result<BV, String> {
    let (g, _base, _high) = higher(d)?;
    let code = ep::EpCode::Bt(g);
    let fl = ep::finite_leaves(&code, true)?;
    ep::realize(&code, true, Some(&fl), true)
}

pub fn strip(e: &BtForest) -> Result<(BtForest, BtForest), String> {
    if !e.contains(&gt::low_col()) {
        return Ok((e.clone(), BtForest::new()));
    }
    let (kind, f, v) = gt::peel(e)?;
    if kind != "weak" {
        return Err("cannot extract the outermost weak tail".to_string());
    }
    Ok((f, v))
}

fn powers(t: &Cnf) -> Vec<Cnf> {
    match t {
        Cnf::Atom(_) => vec![t.clone()],
        Cnf::List(v) => v.clone(),
    }
}

fn sum(v: Vec<Cnf>) -> Cnf {
    if v.len() == 1 && matches!(v[0], Cnf::Atom(_)) {
        v.into_iter().next().unwrap()
    } else {
        Cnf::List(v)
    }
}

pub fn higher_solid(
    d: &BtForest,
) -> Result<(tw::Code<Cnf>, Vec<BV>, Vec<BtForest>), String> {
    let g = promote(d)?;
    let mut seen: HashSet<Layer> = HashSet::new();
    let mut ws: Vec<Layer> = Vec::new();
    for w in tw::names(&g) {
        if seen.insert(w.clone()) {
            ws.push(w);
        }
    }
    let mut table: HashMap<BtForest, (BtForest, BtForest)> = HashMap::new();
    let mut tail_set: BTreeSet<BtForest> = BTreeSet::new();
    for w in &ws {
        tail_set.insert(w.ordinary.clone());
        for e in &w.kids {
            let (f, v) = strip(e)?;
            tail_set.insert(v.clone());
            table.insert(e.clone(), (f, v));
        }
    }
    let mut cnfs: HashMap<BtForest, Cnf> = HashMap::new();
    let mut old_set: BTreeSet<BV> = BTreeSet::new();
    for v in &tail_set {
        let c = ep::cnf(&BV::Bt(v.clone()), true)?;
        for z in ep::leaves(&c) {
            if let ep::NameVal::Bv(b) = z {
                old_set.insert(b);
            }
        }
        cnfs.insert(v.clone(), c);
    }
    let old: Vec<BV> = old_set.into_iter().collect();
    let mut high_set: BTreeSet<BtForest> = BTreeSet::new();
    for (f, _) in table.values() {
        high_set.insert(f.clone());
    }
    let high: Vec<BtForest> = high_set.into_iter().collect();
    let mut earlier: HashMap<BV, i64> = HashMap::new();
    for (j, z) in old.iter().enumerate() {
        earlier.insert(z.clone(), j as i64);
    }
    let mut later: HashMap<BtForest, i64> = HashMap::new();
    for (j, f) in high.iter().enumerate() {
        later.insert(f.clone(), old.len() as i64 + j as i64);
    }
    let low = |v: &BtForest| -> Vec<Cnf> {
        powers(&ep::rename_cnf(&cnfs[v], &earlier))
    };
    let power = |e: &BtForest| -> Cnf {
        let (f, v) = &table[e];
        let mut parts = vec![Cnf::Atom(ep::NameVal::Int(later[f]))];
        parts.extend(low(v));
        sum(parts)
    };
    let mut mapping: HashMap<Layer, Cnf> = HashMap::new();
    for w in &ws {
        let mut parts: Vec<Cnf> = Vec::new();
        for e in &w.kids {
            parts.push(power(e));
        }
        parts.extend(low(&w.ordinary));
        mapping.insert(w.clone(), sum(parts));
    }
    Ok((tw::relabel(&g, &mapping), old, high))
}

pub fn unpack_solid(
    g: &tw::Code<Cnf>,
    old: &[BV],
    high: &[BtForest],
) -> Result<BtForest, String> {
    let mut old_map: HashMap<ep::NameVal, BV> = HashMap::new();
    for (i, v) in old.iter().enumerate() {
        old_map.insert(ep::NameVal::Int(i as i64), v.clone());
    }
    let low = |v: &Cnf| -> Result<BtForest, String> {
        let t = match v {
            Cnf::Atom(_) => v.clone(),
            Cnf::List(l) => {
                if l.len() == 1 && matches!(l[0], Cnf::Atom(_)) {
                    l[0].clone()
                } else {
                    v.clone()
                }
            }
        };
        if !ep::valid_cnf(&t) {
            return Err("ordinary tail contains a high leaf or is not standard".to_string());
        }
        for x in ep::leaves(&t) {
            match x {
                ep::NameVal::Int(i) if i >= 0 && (i as usize) < old.len() => {}
                _ => return Err("ordinary tail contains a high leaf or is not standard".to_string()),
            }
        }
        Ok(ep::restore_cnf(&t, true, Some(&old_map))?.into_bt())
    };
    let read = |a: &Cnf| -> Result<Layer, String> {
        let ps = powers(a);
        let mut kids: Vec<BtForest> = Vec::new();
        let mut i = 0usize;
        while i < ps.len() {
            let p = powers(&ps[i]);
            if p.is_empty() {
                break;
            }
            let head = match &p[0] {
                Cnf::Atom(ep::NameVal::Int(k)) if (*k as usize) < old.len() => break,
                Cnf::Atom(ep::NameVal::Int(k)) => *k as usize - old.len(),
                _ => break,
            };
            let f = high[head].clone();
            let v = low(&sum(p[1..].to_vec()))?;
            kids.push(if v.is_empty() {
                f
            } else {
                gt::weak(&f, &v)?
            });
            i += 1;
        }
        let ordinary = low(&sum(ps[i..].to_vec()))?;
        Ok(Layer { kids, ordinary })
    };
    let mut mapping: HashMap<Cnf, Layer> = HashMap::new();
    for a in tw::names(g) {
        mapping.entry(a.clone()).or_insert(read(&a)?);
    }
    let local = tw::relabel(g, &mapping);
    install(&local)
}


