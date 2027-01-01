//! Generic weak omega-Y <-> BTBMS algorithm below the omega-Y limit.
//!
//! Port of `experimental/graded_letters.py`. The public entry points are
//! `predict` (Y word -> BT table) and `invert` (BT table -> Y word).

use super::alias138::{self as old, empty_packet, Packet, Tip, TipCore, Tree};
use super::bt::{copy_forest, BtCol, BtForest};
use super::double_code as dc;
use super::elevated;
use super::embedding;
use super::graded_letters_caps as gl;
use super::graded_static;
use super::graft_y as gy;
use super::open_front as op;
use super::self_front as sf;
use super::template_graft as tg;
use super::template_self as s;
use super::template_weak as tw;
use super::template_y_weak as yy;
use super::val::BV;
use super::wy;
use crate::Big;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::OnceLock;

const DELTA_K: i64 = i64::MAX;

fn delta_tree() -> Tree {
    Tree {
        tip: Tip {
            k: DELTA_K,
            core: TipCore::Odd {
                r: Vec::new(),
                high: Vec::new(),
            },
        },
        low: Packet::default(),
    }
}

fn delta_tip() -> Tip {
    delta_tree().tip
}

fn mk_v(v: BV) -> Option<BV> {
    if v.is_empty() {
        None
    } else {
        Some(v)
    }
}

fn mk_y(v: Vec<Big>) -> Option<BV> {
    if v.is_empty() {
        None
    } else {
        Some(BV::Y(v))
    }
}

fn cmp_ord<T: Ord>(a: &T, b: &T) -> i64 {
    if a > b {
        1
    } else if a < b {
        -1
    } else {
        0
    }
}

fn lex_with<T, F>(a: &[T], b: &[T], mut f: F) -> Result<i64, String>
where
    F: FnMut(&T, &T) -> Result<i64, String>,
{
    for (x, y) in a.iter().zip(b.iter()) {
        let d = f(x, y)?;
        if d != 0 {
            return Ok(d);
        }
    }
    Ok(cmp_ord(&a.len(), &b.len()))
}

/// Put `d` double-host markers before the payload.
fn up(d: i64, p: &Packet) -> Packet {
    let mut kids: Vec<Tree> = Vec::new();
    for _ in 0..d.max(0) {
        kids.push(delta_tree());
    }
    kids.extend(p.kids.iter().cloned());
    Packet {
        kids,
        v: p.v.clone(),
    }
}

fn split(p: &Packet) -> (usize, Packet) {
    let dt = delta_tree();
    let mut d = 0usize;
    while d < p.kids.len() && p.kids[d] == dt {
        d += 1;
    }
    (
        d,
        Packet {
            kids: p.kids[d..].to_vec(),
            v: p.v.clone(),
        },
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Fee {
    High(i64),
    Owner(usize),
    Complete { m: i64, i: usize, d: i64 },
}

struct GReadTable {
    rows: wy::Table,
    rr: Vec<Vec<(wy::Addr, i64)>>,
    levels: Vec<Vec<(i64, Option<Fee>)>>,
    owner: HashMap<usize, i64>,
    plus: HashSet<usize>,
    end: HashMap<usize, usize>,
    stop: HashMap<usize, usize>,
    raw: HashMap<usize, Vec<(usize, usize)>>,
    fees: HashMap<(usize, Vec<usize>), Packet>,
    visiting: HashSet<usize>,
    omit: HashSet<usize>,
    mark: HashMap<usize, i64>,
    orig: HashMap<usize, wy::Addr>,
    cover: Vec<HashMap<wy::Addr, Fee>>,
    parents: HashMap<usize, Vec<i64>>,
    main: HashMap<(usize, wy::Addr), usize>,
    own_d: HashMap<usize, i64>,
    effective: HashMap<usize, i64>,
    transfer: HashMap<usize, (usize, usize)>,
    low: HashMap<usize, wy::Addr>,
    lowindex: HashMap<usize, usize>,
    link: HashMap<usize, (usize, bool, usize, Option<usize>)>,
}

fn subsidiary(a: &GReadTable, j: usize, i: usize, m: i64, l: &wy::Addr) -> bool {
    a.mark.get(&j) == Some(&m)
        && a.rows[j].get(i) == Some(&old::l_addr())
        && a.low.get(&j) == Some(l)
        && a.parents.get(&j).and_then(|v| v.last()).copied() == Some(m)
}

fn prepare(y: &[Big]) -> Result<GReadTable, String> {
    let p = old::p_addr();
    let l = old::l_addr();
    let b = old::b_addr();
    let rows = wy::encode(y, false).map_err(|e| e.to_string())?;
    let rr = wy::rows(y, false).map_err(|e| e.to_string())?;
    let n = rows.len();
    let mut a = GReadTable {
        rows,
        rr,
        levels: vec![Vec::new(); n],
        owner: HashMap::new(),
        plus: HashSet::new(),
        end: HashMap::new(),
        stop: HashMap::new(),
        raw: HashMap::new(),
        fees: HashMap::new(),
        visiting: HashSet::new(),
        omit: HashSet::new(),
        mark: HashMap::new(),
        orig: HashMap::new(),
        cover: vec![HashMap::new(); n],
        parents: HashMap::new(),
        main: HashMap::new(),
        own_d: HashMap::new(),
        effective: HashMap::new(),
        transfer: HashMap::new(),
        low: HashMap::new(),
        lowindex: HashMap::new(),
        link: HashMap::new(),
    };

    for i in 3..a.rows.len() {
        if a.rows[i][2] < p {
            continue;
        }
        let r = a.rr[i].clone();
        let mut parents: Vec<i64> = Vec::new();
        for (h, t) in &r {
            if wy::degree(h) == 0 {
                parents.push(*t);
            }
        }
        a.parents.insert(i, parents);
        let mut issued: Vec<(wy::Addr, usize, wy::Addr, i64)> = Vec::new();
        let mut same_parent = true;
        for (k, (h, m)) in r.iter().enumerate() {
            same_parent = same_parent && *m == r[0].1;
            if wy::degree(h) == 0 {
                continue;
            }
            let low = gl::low_event(h, *m);
            if k + 1 == r.len() {
                a.mark.insert(i, *m);
                a.orig.insert(i, h.clone());
                a.low.insert(i, low.clone());
            }
            if r[0].1 != *m {
                continue;
            }
            if !same_parent {
                return Err("full".to_string());
            }
            let mut replaced = false;
            for item in issued.iter_mut() {
                if item.0 == low {
                    item.1 = k;
                    item.2 = h.clone();
                    item.3 = *m;
                    replaced = true;
                    break;
                }
            }
            if !replaced {
                issued.push((low.clone(), k, h.clone(), *m));
            }
            if k + 1 == r.len() {
                a.owner.insert(i, *m);
                a.own_d.insert(i, wy::degree(h));
                let k1 = r
                    .iter()
                    .position(|(f, _u)| *f == low)
                    .ok_or_else(|| "missing low event in row".to_string())?;
                a.lowindex.insert(i, k1);
            }
        }
        if issued.is_empty() {
            continue;
        }
        let stop = old::stop_y(y, i + 1, &y[i]);
        a.end.insert(i, stop);
        for (low, k, h, m) in issued {
            a.main.insert((i, low.clone()), k);
            let flag = if k + 1 == r.len() {
                Fee::Owner(i)
            } else {
                Fee::Complete {
                    m,
                    i,
                    d: wy::degree(&h),
                }
            };
            for j in i..stop {
                a.cover[j].insert(low.clone(), flag.clone());
            }
        }
    }

    let mut owners: Vec<(usize, i64)> = a.owner.iter().map(|(k, v)| (*k, *v)).collect();
    owners.sort_by_key(|x| x.0);
    for (i, m) in owners {
        let mut j = i + 1;
        let d = *a.own_d.get(&i).ok_or_else(|| "missing ownD".to_string())?;
        let low = a.low.get(&i).cloned().ok_or_else(|| "missing low".to_string())?;
        a.effective.insert(i, d);
        let mut body: Vec<(usize, usize)> = Vec::new();
        while j < *a.end.get(&i).ok_or_else(|| "missing end".to_string())?
            && subsidiary(&a, j, i, m, &low)
            && wy::degree(a.orig.get(&j).ok_or_else(|| "missing orig".to_string())?) == 1
        {
            let t = old::stop_y(y, j + 1, &y[j]);
            body.push((j, t));
            j = t;
        }
        a.stop.insert(i, j);
        a.raw.insert(i, body.clone());
        let p0 = i + 1;
        if p0 < *a.end.get(&i).unwrap() && a.rows[p0].get(i) == Some(&l) {
            let r = a.rr[p0].clone();
            if let Some(ix) = r.iter().position(|(h, q)| *h == low && *q == m) {
                let mut k = ix + 1;
                while k < r.len() && r[k].1 == m {
                    k += 1;
                }
                if ix + 1 < k
                    && k < r.len()
                    && wy::degree(&r[k - 1].0) != 0
                    && ((k - ix - 1) as i64) < d
                {
                    a.plus.insert(i);
                    a.stop.insert(i, i + 1);
                    a.effective.insert(i, wy::degree(&r[k - 1].0));
                    a.transfer.insert(i, (p0, k - 1));
                    continue;
                }
            }
        }
        let end_i = *a.end.get(&i).unwrap();
        let mut handled = false;
        if i + 1 < end_i {
            let ge_b = a.rows[i + 1].get(i).map(|x| *x >= b).unwrap_or(false);
            let mark_match = a.mark.get(&(i + 1)) == Some(&m)
                && a.parents
                    .get(&(i + 1))
                    .and_then(|v| v.last())
                    .copied()
                    != Some(m);
            if ge_b || mark_match {
                a.plus.insert(i);
                a.stop.insert(i, i + 1);
                handled = true;
            } else if subsidiary(&a, i + 1, i, m, &low)
                && wy::degree(a.orig.get(&(i + 1)).ok_or_else(|| "missing orig".to_string())?) > 1
            {
                a.plus.insert(i);
                a.stop.insert(i, i + 1);
                a.effective
                    .insert(i, wy::degree(a.orig.get(&(i + 1)).unwrap()));
                if i + 2 == y.len() || y[i + 2] <= y[i + 1] {
                    a.stop.insert(i, i + 2);
                }
                handled = true;
            }
        }
        if !handled {
            if let Some(&(u, v)) = body.first() {
                if v > u + 1
                    && a.rows[u + 1]
                        .get(m as usize)
                        .map(|x| *x >= b)
                        .unwrap_or(false)
                {
                    let iso = v == u + 2
                        && a.rows[u + 1].get(2) == Some(&b)
                        && a.rows[u + 1].get(m as usize) == Some(&b)
                        && a.rows[u + 1].get(u).map(|x| *x < b).unwrap_or(false);
                    if !iso {
                        a.plus.insert(i);
                        a.stop.insert(i, i + 1);
                        a.effective.insert(i, 1);
                    } else if body.len() > 1 {
                        a.plus.insert(i);
                        let extra = if body[1].1 == v + 1 { 1 } else { 0 };
                        a.stop.insert(i, v + extra);
                        a.effective.insert(i, 1);
                    }
                }
            }
        }
    }

    let mut marks: Vec<(usize, i64)> = a.mark.iter().map(|(k, v)| (*k, *v)).collect();
    marks.sort_by_key(|x| x.0);
    for (i, m) in marks {
        let j = a.stop.get(&i).copied().unwrap_or(i + 1);
        if j >= y.len() {
            continue;
        }
        let r = a.rr[j].clone();
        let big_h = a.orig.get(&i).cloned().ok_or_else(|| "missing orig".to_string())?;
        let low = gl::low_event(&big_h, i as i64);
        let t = r.iter().position(|(h, _p)| *h >= big_h);
        let f = r.iter().position(|(h, _p)| *h == low);
        if let Some(fv) = f {
            if r[..=fv].iter().all(|(_, p)| *p == i as i64) {
                if let Some(tv) = t {
                    if !r[..tv].iter().all(|(_, p)| *p == i as i64) {
                        continue;
                    }
                    a.link.insert(i, (j, true, tv, Some(fv)));
                    if tv + 1 == r.len()
                        && a.owner.get(&j) == Some(&(i as i64))
                        && !a.plus.contains(&j)
                        && a.stop.get(&j) == a.end.get(&j)
                    {
                        a.omit.insert(j);
                    }
                } else if a.main.contains_key(&(j, low.clone())) {
                    let tv = a.main[&(j, low.clone())];
                    a.link.insert(i, (j, true, tv, Some(fv)));
                    if tv + 1 == r.len()
                        && a.owner.get(&j) == Some(&(i as i64))
                        && !a.plus.contains(&j)
                        && a.stop.get(&j) == a.end.get(&j)
                    {
                        a.omit.insert(j);
                    }
                }
            }
        } else if a.owner.contains_key(&i) && !a.plus.contains(&i) {
            let s0 = *a.lowindex.get(&i).ok_or_else(|| "missing lowindex".to_string())? + 1;
            if r.len() > s0
                && r[s0].1 < m
                && r[..s0].iter().map(|(_, p)| *p).collect::<Vec<i64>>()
                    == {
                        let mut v = vec![i as i64];
                        v.extend(std::iter::repeat(m).take(s0 - 1));
                        v
                    }
                && r[s0 - 1].0 == *a.low.get(&i).unwrap()
            {
                a.link.insert(i, (j, false, s0, None));
            }
        }
    }

    for i in 3..a.rows.len() {
        if a.rows[i][2] < p {
            continue;
        }
        let r = a.rr[i].clone();
        let mut vals: Vec<(i64, Option<Fee>)> = Vec::new();
        for (k, (h, t)) in r.iter().enumerate() {
            if wy::degree(h) != 0 {
                if k + 1 < r.len() {
                    if a.owner.contains_key(&i)
                        && k > *a.lowindex.get(&i).ok_or_else(|| "missing lowindex".to_string())?
                        && (!a.plus.contains(&i)
                            || wy::degree(h) >= *a.effective.get(&i).unwrap_or(&0))
                    {
                        continue;
                    }
                    vals.push((*t, Some(Fee::High(wy::degree(h)))));
                }
                continue;
            }
            let owner = a.cover[i].get(h).cloned();
            let mut fee: Option<Fee> = None;
            if let Some(own) = owner {
                let j0 = match &own {
                    Fee::Complete { i: ii, .. } => *ii,
                    Fee::Owner(z) => *z,
                    Fee::High(_) => return Err("unexpected high cover".to_string()),
                };
                if i == j0
                    || k + 1 < r.len()
                    || i + 1 < *a.end.get(&j0).ok_or_else(|| "missing cover end".to_string())?
                {
                    fee = Some(own);
                } else if a.main.contains_key(&(i + 1, h.clone())) {
                    let f2 = a.cover[i + 1]
                        .get(h)
                        .cloned()
                        .ok_or_else(|| "missing cover fee".to_string())?;
                    fee = Some(f2.clone());
                    if let Fee::Owner(z) = f2 {
                        if !a.plus.contains(&z) && a.end.get(&z) == a.stop.get(&z) {
                            a.omit.insert(z);
                        }
                    }
                }
            }
            vals.push((*t, fee));
        }
        a.levels[i] = vals;
    }
    Ok(a)
}

fn price(
    y: &[Big],
    a: &mut GReadTable,
    fee: &Fee,
    path: &[usize],
) -> Result<Packet, String> {
    match fee {
        Fee::High(deg) => Ok(up(*deg, &empty_packet())),
        Fee::Complete { m, d, .. } => {
            let pos = path
                .iter()
                .position(|x| *x as i64 == *m)
                .ok_or_else(|| "missing complete parent in path".to_string())?;
            Ok(up(*d - 1, &old::highest(pos + 1)?))
        }
        Fee::Owner(i) => {
            let i = *i;
            let p = *a.owner.get(&i).ok_or_else(|| "missing owner".to_string())?;
            let d = *a.own_d.get(&i).ok_or_else(|| "missing ownD".to_string())?;
            let pos = path
                .iter()
                .position(|x| *x as i64 == p)
                .ok_or_else(|| "missing owner parent in path".to_string())?;
            let cut = path[..=pos].to_vec();
            if a.plus.contains(&i) {
                return Ok(up(d - 1, &old::highest(cut.len())?));
            }
            let cache_key = (i, cut.clone());
            if let Some(v) = a.fees.get(&cache_key) {
                return Ok(v.clone());
            }
            if a.visiting.contains(&i) {
                return Err("cycle".to_string());
            }
            a.visiting.insert(i);
            let raw = a.raw.get(&i).cloned().unwrap_or_default();
            let mut seq: Vec<Packet> = Vec::new();
            for (u, v) in raw {
                seq.push(ypacket(y, a, u + 1, v, &y[u], &cut)?);
            }
            let h = old::bill(&seq)?;
            if old::packets(false, &h, &old::highest(cut.len())?)? > 0 {
                return Err("price".to_string());
            }
            a.visiting.remove(&i);
            let result = up(d - 1, &h);
            a.fees.insert(cache_key, result.clone());
            Ok(result)
        }
    }
}

fn amount(
    y: &[Big],
    a: &mut GReadTable,
    i: usize,
    path: &[usize],
) -> Result<Vec<(i64, Packet)>, String> {
    let m = *a.mark.get(&i).ok_or_else(|| "missing mark".to_string())?;
    let l = a.low.get(&i).cloned().ok_or_else(|| "missing low".to_string())?;
    let source = a.cover[i].get(&l).cloned();
    let deg_orig = wy::degree(a.orig.get(&i).ok_or_else(|| "missing orig".to_string())?);
    let cond = match &source {
        Some(Fee::Complete { .. }) => true,
        Some(Fee::Owner(z)) => {
            a.plus.contains(z)
                || a.own_d.get(z).copied().unwrap_or(0) > deg_orig
        }
        Some(Fee::High(_)) => false,
        None => false,
    };
    let mut out: Vec<(i64, Packet)> = if cond {
        vec![(m, empty_packet())]
    } else {
        Vec::new()
    };
    if let Some((z, t)) = a.transfer.get(&i).copied() {
        let levels = a.levels[z].clone();
        let mut base: Vec<(i64, Packet)> = Vec::new();
        for (u, fee) in levels.iter().skip(t) {
            let mark = match fee {
                None => empty_packet(),
                Some(f) => price(y, a, f, path)?,
            };
            base.push((*u, mark));
        }
        if a.mark.contains_key(&z) {
            base.extend(amount(y, a, z, path)?);
        }
        return Ok(base);
    }
    if a.owner.contains_key(&i)
        && a.plus.contains(&i)
        && a.effective.get(&i).copied().unwrap_or(0) < a.own_d.get(&i).copied().unwrap_or(0)
        && a.stop.get(&i).copied() == Some(i + 1)
    {
        let z = i + 1;
        if a.mark.get(&z) == Some(&m)
            && a.low.get(&z) == Some(&l)
            && a.rows[z].get(i) == Some(&old::l_addr())
        {
            return amount(y, a, z, path);
        }
    }
    if !a.link.contains_key(&i) {
        return Ok(out);
    }
    let (z, full, t, f) = a.link[&i].clone();
    let owns = a.rr[z][t].1 == i as i64;
    let post = t + 1 < a.rr[z].len();
    let h_addr = a.rr[z][t].0.clone();
    if owns {
        let val = if post {
            up(wy::degree(&h_addr) - 1, &old::highest(path.len() + 1)?)
        } else {
            let mut p2 = path.to_vec();
            p2.push(i);
            price(y, a, &Fee::Owner(z), &p2)?
        };
        out = vec![(m, val)];
    } else if full {
        if let Some(fv) = f {
            if fv + 1 < t {
                let deg = wy::degree(&a.rr[z][t - 1].0);
                out = vec![(m, up(deg, &empty_packet()))];
            }
        }
    }
    let p: Vec<usize> = if full {
        let mut p2 = path.to_vec();
        p2.push(i);
        p2
    } else {
        let parent = a.rr[z][1].1;
        let pos = path
            .iter()
            .position(|x| *x as i64 == parent)
            .ok_or_else(|| "missing link parent in path".to_string())?;
        path[..=pos].to_vec()
    };
    if post {
        if !owns {
            let levels = a.levels[z].clone();
            for (u, fee) in levels.iter().skip(t) {
                let mark = match fee {
                    None => empty_packet(),
                    Some(fv) => price(y, a, fv, &p)?,
                };
                out.push((*u, mark));
            }
            if a.mark.contains_key(&z) {
                out.extend(amount(y, a, z, &p)?);
            }
        }
    } else {
        out.extend(amount(y, a, z, &p)?);
    }
    if full {
        let key = old::highest(path.len() + 1)?;
        let mut k = 0usize;
        while k < out.len() {
            let (d, r) = split(&out[k].1);
            if old::packets(false, &r, &key)? >= 0 {
                let u = out[k].0;
                let rep = up(d as i64 + 1, &empty_packet());
                out.truncate(k);
                out.push((u, rep));
                break;
            }
            k += 1;
        }
    }
    Ok(out)
}

#[derive(Clone)]
struct GWriteTable {
    rows: wy::Table,
    profs: Vec<wy::Profile>,
    axes: HashMap<usize, Vec<wy::Addr>>,
    fees: HashMap<usize, Vec<Vec<Packet>>>,
    holders: HashMap<usize, Vec<(wy::Addr, Vec<Packet>, Packet)>>,
    shared: HashMap<usize, (usize, Packet, usize)>,
    primary: HashMap<usize, (usize, Vec<Packet>, usize)>,
    signal: HashMap<usize, (usize, Vec<Packet>, Vec<usize>)>,
}

impl GWriteTable {
    fn flush(&mut self) -> Result<(), String> {
        while self.profs.len() < self.rows.len() {
            let t = self.rows[self.profs.len()].clone();
            let v = wy::save(&self.profs, &t, false).map_err(|e| e.to_string())?;
            let p = wy::profile(&self.profs, &t, &v, false).map_err(|e| e.to_string())?;
            self.profs.push(p);
        }
        Ok(())
    }
}

fn grant(
    a: &mut GWriteTable,
    c: &mut wy::Column,
    q: usize,
    h: &wy::Addr,
) -> Result<(), String> {
    c[q] = h.clone();
    a.flush()?;
    let qcol = a.rows[q].clone();
    for (j, v) in qcol.iter().enumerate() {
        let f = a.profs[j].floor(h, false);
        c[j] = std::cmp::min(v.clone(), f);
    }
    Ok(())
}

fn emit_shared(
    a: &mut GWriteTable,
    i: usize,
    h: &wy::Addr,
    price: &Packet,
    path: &[usize],
) -> Result<(), String> {
    let z = a.rows.len();
    let mut c = a.rows[i].clone();
    while c.len() < z {
        c.push(Vec::new());
    }
    grant(a, &mut c, i, h)?;
    a.rows.push(c);
    let use_path: Vec<usize> = if let Some(pos) = path.iter().position(|x| *x == i) {
        path[..=pos].to_vec()
    } else {
        let mut p = path.to_vec();
        p.push(i);
        p
    };
    let (d, p) = split(price);
    if d as i64 + 1 != wy::degree(h) {
        return Err("unexpected high degree".to_string());
    }
    for val in old::contract(&p)? {
        let t = a.rows.len();
        addm(a, z, i, h, 1)?;
        put_ykids(a, t, &use_path, &val)?;
    }
    a.shared.insert(z, (i, price.clone(), a.rows.len()));
    Ok(())
}

fn addm(
    a: &mut GWriteTable,
    z: usize,
    i: usize,
    h: &wy::Addr,
    j: i64,
) -> Result<(), String> {
    let t = a.rows.len();
    let mut c = a.rows[z].clone();
    c.push(old::l_addr());
    while c.len() < t {
        c.push(Vec::new());
    }
    let lo = gl::low_event(h, i as i64);
    let hi = gl::high_event(&lo, j);
    grant(a, &mut c, i, &hi)?;
    a.rows.push(c);
    Ok(())
}

fn ypacket(
    y: &[Big],
    a: &mut GReadTable,
    mut i: usize,
    end: usize,
    m: &Big,
    s: &[usize],
) -> Result<Packet, String> {
    let mut out: Vec<Tree> = Vec::new();
    while i < end {
        if a.omit.contains(&i) {
            i = *a.stop.get(&i).ok_or_else(|| "missing omit stop".to_string())?;
            continue;
        }
        if y[i] == m.add_u64(1) {
            let mut w = vec![m.clone()];
            w.extend_from_slice(&y[i..end]);
            let (_, v) = gy::unweak(&w)?;
            return Ok(Packet {
                kids: out,
                v: mk_y(v),
            });
        }
        let j = old::stop_y(y, i + 1, &y[i]);
        out.push(ychild(y, a, i, j, s)?);
        i = j;
    }
    Ok(Packet { kids: out, v: None })
}

fn ychild(
    y: &[Big],
    a: &mut GReadTable,
    i: usize,
    end: usize,
    s: &[usize],
) -> Result<Tree, String> {
    let c = a.rows[i].clone();
    let b = old::b_addr();
    let p = old::p_addr();
    let mut j = 0usize;
    let mut found = false;
    for (k, x) in s.iter().enumerate() {
        if c[*x] >= b {
            j = k;
            found = true;
        }
    }
    if !found {
        return Err("no active saturated position".to_string());
    }
    let t = s[..=j].to_vec();
    if c[2] >= p {
        let levels_raw = a.levels[i].clone();
        let mut inputs: Vec<(i64, Packet)> = Vec::new();
        for (q, flag) in levels_raw.iter().skip(2) {
            let fee = match flag {
                None => empty_packet(),
                Some(f) => price(y, a, f, &t)?,
            };
            inputs.push((*q, fee));
        }
        if a.mark.contains_key(&i) {
            inputs.extend(amount(y, a, i, &t)?);
        }
        let mut levels: Vec<(usize, Packet)> = Vec::new();
        for (q, fee) in inputs {
            let k = t
                .iter()
                .position(|x| *x as i64 == q)
                .ok_or_else(|| "missing level position".to_string())?;
            while let Some((last_k, last_fee)) = levels.last() {
                if *last_k == k && old::packets(false, last_fee, &fee)? < 0 {
                    levels.pop();
                } else {
                    break;
                }
            }
            levels.push((k, fee));
        }
        let own = old::sat(j);
        let mut t2 = t.clone();
        t2.push(i);
        let stop_i = a.stop.get(&i).copied().unwrap_or(i + 1);
        let w = ypacket(y, a, stop_i, end, &y[i], &t2)?;
        let split = w
            .kids
            .iter()
            .position(|x| x.tip.k <= own)
            .unwrap_or(w.kids.len());
        let high = w.kids[..split].to_vec();
        let lowkids = w.kids[split..].to_vec();
        let v = w.v;
        return Ok(Tree {
            tip: Tip {
                k: own,
                core: TipCore::Odd {
                    r: levels,
                    high,
                },
            },
            low: Packet {
                kids: lowkids,
                v,
            },
        });
    }
    if c[2] != b {
        return Err("low child first column abnormal".to_string());
    }
    ydual(y, a, i, end, &t)
}

fn ydual(
    y: &[Big],
    a: &mut GReadTable,
    i: usize,
    end: usize,
    t: &[usize],
) -> Result<Tree, String> {
    let l = old::l_addr();
    let b = old::b_addr();
    let k = 2 * (t.len() as i64 - 1);
    let q = *t.last().unwrap();
    let mut j = i + 1;
    let mut raw: wy::Table = vec![Vec::new(), vec![l.clone()], vec![l.clone(), b.clone()]];
    let mut old_map: HashMap<i64, i64> = HashMap::new();
    old_map.insert(0, 0);
    old_map.insert(1, 1);
    old_map.insert(i as i64, 2);
    let mut real: Vec<usize> = vec![i];
    let mut marks: Vec<(usize, usize, Packet)> = Vec::new();
    while j < end {
        let z = a.rows[j].clone();
        let mut u_opt = None;
        for r in real.iter().rev() {
            if !z[*r].is_empty() {
                u_opt = Some(*r);
                break;
            }
        }
        let u = u_opt.ok_or_else(|| "no active row in ydual".to_string())?;
        if u == i && z[i] == l {
            break;
        }
        if z[q] == b {
            let mut f: wy::Column = vec![l.clone(), b.clone()];
            for v in &real {
                f.push(elevated::reindex(&z[*v], &old_map)?);
            }
            old_map.insert(j as i64, raw.len() as i64);
            raw.push(f);
            real.push(j);
            j += 1;
        } else {
            if z[q] != l {
                return Err("other strength in reserved region".to_string());
            }
            let e = end.min(old::stop_y(y, j, &y[u]));
            if e <= j {
                return Err("empty low sheet".to_string());
            }
            let w = ypacket(y, a, j, e, &y[u], &t[..t.len() - 1])?;
            let ov = *old_map
                .get(&(u as i64))
                .ok_or_else(|| "missing old index".to_string())? as usize;
            marks.push((raw.len(), ov, w));
            j = e;
        }
    }
    let d = wy::decode(&raw, true).map_err(|e| e.to_string())?;
    let mut lab: Vec<i64> = Vec::new();
    for x in &d {
        lab.push(x.to_i64().ok_or_else(|| "label out of range".to_string())?);
    }
    let mut g: yy::YCode<Packet> = lab.iter().map(|x| yy::YItem::Num(*x)).collect();
    for (bpos, v, w) in marks.into_iter().rev() {
        let owner = *lab
            .get(v)
            .ok_or_else(|| "label index out of range".to_string())?;
        g.insert(
            bpos,
            yy::YItem::Weak(yy::WeakY { owner, name: w }),
        );
    }
    let low = ypacket(y, a, j, end, &y[i], t)?;
    Ok(Tree {
        tip: Tip {
            k,
            core: TipCore::EvenY(g),
        },
        low,
    })
}

fn yread(h: &[Big]) -> Result<Vec<Tree>, String> {
    let mut y = vec![Big::from_u64(1), Big::from_u64(2)];
    y.extend_from_slice(h);
    let mut a = prepare(&y)?;
    let p = ypacket(&y, &mut a, 3, y.len(), &Big::from_u64(4), &[2])?;
    if p.v.is_some() || p.kids.iter().any(|t| t.tip.k != 1) {
        return Err("need empty root saturated column".to_string());
    }
    Ok(p.kids)
}

fn put_ykids(
    a: &mut GWriteTable,
    u: usize,
    s_path: &[usize],
    w: &Packet,
) -> Result<(), String> {
    for t in &w.kids {
        put_y(a, u, s_path, t)?;
    }
    if let Some(v) = &w.v {
        if !v.is_empty() {
            let first = a.rows.len();
            let left = old::yprefix(&a.rows, u);
            let word = gy::thin_power(v.y())?;
            let tab = wy::encode(&word, false).map_err(|e| e.to_string())?;
            for c in &tab[1..] {
                let mut col = left.clone();
                for h in &c[1..] {
                    col.push(wy::moved(h, 1, first as i64 - 1));
                }
                a.rows.push(col);
            }
        }
    }
    Ok(())
}

enum Space {
    Fresh { low: wy::Addr, lim: Option<i64> },
    Existing { low: wy::Addr, spot: Vec<Packet> },
}

fn spaces(a: &GWriteTable, q: usize) -> Result<Vec<Space>, String> {
    let axes = a
        .axes
        .get(&q)
        .ok_or_else(|| "missing axes row".to_string())?;
    let fees = a
        .fees
        .get(&q)
        .ok_or_else(|| "missing fees row".to_string())?;
    let mut out: Vec<Space> = Vec::new();
    for (h, f) in axes.iter().zip(fees.iter()) {
        let deg = wy::degree(h);
        if deg != 0 {
            out.push(Space::Fresh {
                low: gl::low_event(h, q as i64),
                lim: Some(deg),
            });
        } else {
            out.push(Space::Existing {
                low: h.clone(),
                spot: f.clone(),
            });
        }
    }
    out.push(Space::Fresh {
        low: wy::extend(&wy::bottom(), q as i64, 0).map_err(|e| e.to_string())?,
        lim: None,
    });
    Ok(out)
}

fn record_fee(
    axes: &mut Vec<wy::Addr>,
    fees: &mut Vec<Vec<Packet>>,
    lookup: &mut HashMap<wy::Addr, Vec<Packet>>,
    bill0: &mut Vec<Packet>,
    h: wy::Addr,
    mark: Vec<Packet>,
) -> Result<(), String> {
    if mark.is_empty() {
        return Err("null".to_string());
    }
    if h <= *axes.last().unwrap() {
        return Err("back".to_string());
    }
    *bill0 = old::fee_add(bill0, &mark)?;
    axes.push(h.clone());
    fees.push(mark.clone());
    lookup.insert(h, mark);
    Ok(())
}

struct AllocResult {
    axes: Vec<wy::Addr>,
    fees: Vec<Vec<Packet>>,
    result: Vec<(usize, Packet)>,
    nominal: Option<(wy::Addr, i64, i64, usize)>,
    bridge: Option<(wy::Addr, i64, i64, usize)>,
}

fn allocate(
    a: &mut GWriteTable,
    z: usize,
    u: usize,
    path: &[usize],
    r: &[(usize, Packet)],
    c: &mut wy::Column,
) -> Result<AllocResult, String> {
    let l = old::l_addr();
    let b = old::b_addr();
    let mut axes: Vec<wy::Addr> = vec![l.clone(), b.clone()];
    let mut fees: Vec<Vec<Packet>> = vec![
        vec![empty_packet()],
        vec![empty_packet()],
    ];
    let mut lookup: HashMap<wy::Addr, Vec<Packet>> = HashMap::new();
    lookup.insert(l, vec![empty_packet()]);
    lookup.insert(b, vec![empty_packet()]);
    let mut bill0: Vec<Packet> = vec![empty_packet(), empty_packet()];
    let mut i = 0usize;
    let mut result: Vec<(usize, Packet)> = Vec::new();
    let mut nominal: Option<(wy::Addr, i64, i64, usize)> = None;
    let mut bridge: Option<(wy::Addr, i64, i64, usize)> = None;
    a.holders.insert(z, Vec::new());
    while i < r.len() {
        let start = i;
        let index = r[i].0;
        let q = path[index];
        while i < r.len() && r[i].0 == index {
            i += 1;
        }
        let charges: Vec<Packet> = r[start..i].iter().map(|(_, v)| v.clone()).collect();
        let target = old::fee_add(&bill0, &charges)?;
        let before = axes.len();
        let sp = spaces(a, q)?;
        for spc in sp {
            if bill0 == target {
                break;
            }
            match spc {
                Space::Existing { low, spot } => {
                    if low <= *axes.last().unwrap() {
                        continue;
                    }
                    let mark = if old::fee_less(&target, &old::fee_add(&bill0, &spot)?)? {
                        old::fee_minus(&bill0, &target)
                    } else {
                        spot
                    };
                    record_fee(&mut axes, &mut fees, &mut lookup, &mut bill0, low, mark)?;
                    continue;
                }
                Space::Fresh { low, lim } => {
                    if let Some(lm) = lim {
                        if gl::high_event(&low, lm) <= *axes.last().unwrap() {
                            continue;
                        }
                    }
                    let d_val: i64;
                    if low > *axes.last().unwrap() {
                        let rem = old::fee_minus(&bill0, &target);
                        let (d, v) = split(&rem[0]);
                        let mut dd = d as i64 + if v != empty_packet() { 1 } else { 0 };
                        if let Some(lm) = lim {
                            dd = dd.min(lm);
                        }
                        if dd == 0 {
                            record_fee(
                                &mut axes,
                                &mut fees,
                                &mut lookup,
                                &mut bill0,
                                low,
                                vec![empty_packet()],
                            )?;
                            continue;
                        }
                        let crossing = vec![up(dd - 1, &old::highest(index + 1)?)];
                        let mark = if old::fee_less(&target, &old::fee_add(&bill0, &crossing)?)? {
                            rem[..1].to_vec()
                        } else {
                            crossing
                        };
                        record_fee(&mut axes, &mut fees, &mut lookup, &mut bill0, low.clone(), mark)?;
                        d_val = dd;
                    } else if let Some(prev_fee) = lookup.get(&low).cloned() {
                        let (d, _v) = split(&prev_fee[0]);
                        let mut dd = d as i64 + 1;
                        if let Some(lm) = lim {
                            dd = dd.min(lm);
                        }
                        d_val = dd;
                    } else if let Some(lm) = lim {
                        d_val = lm;
                    } else {
                        continue;
                    }
                    if bill0 == target {
                        break;
                    }
                    for t in 1..=d_val {
                        let h = gl::high_event(&low, t);
                        if h <= *axes.last().unwrap() {
                            continue;
                        }
                        let cap = old::fee_add(&bill0, &vec![up(t, &empty_packet())])?;
                        let post = old::fee_less(&cap, &target)?
                            || (cap == target && i < r.len());
                        let sr = old::fee_minus(&bill0, &target);
                        let fee: Vec<Packet>;
                        if post {
                            fee = vec![up(t, &empty_packet())];
                            let mark = up(t - 1, &old::highest(path.len() + 1)?);
                            a.holders
                                .get_mut(&z)
                                .unwrap()
                                .push((h.clone(), bill0.clone(), mark));
                        } else {
                            let mut res: Vec<(usize, Packet)> =
                                sr.iter().map(|x| (index, x.clone())).collect();
                            res.extend_from_slice(&r[i..]);
                            result = res;
                            let (d, v) = split(&sr[0]);
                            let mark = if d > 0 && v == empty_packet() {
                                up(d as i64 - 1, &old::highest(path.len() + 1)?)
                            } else {
                                sr[0].clone()
                            };
                            a.holders
                                .get_mut(&z)
                                .unwrap()
                                .push((h.clone(), bill0.clone(), mark));
                            fee = sr;
                            nominal = Some((low.clone(), d_val, t, q));
                            i = r.len();
                        }
                        record_fee(&mut axes, &mut fees, &mut lookup, &mut bill0, h, fee)?;
                        if result.is_empty()
                            && bill0 == target
                            && i < r.len()
                            && q == u
                            && t < d_val
                        {
                            bridge = Some((low.clone(), d_val, t, q));
                        }
                        if !result.is_empty() || bill0 == target {
                            break;
                        }
                    }
                    if !result.is_empty() {
                        break;
                    }
                }
            }
        }
        if axes.len() != before {
            let last = axes.last().unwrap().clone();
            grant(a, c, q, &last)?;
        }
        if bill0 != target {
            return Err("not covered".to_string());
        }
    }
    Ok(AllocResult {
        axes,
        fees,
        result,
        nominal,
        bridge,
    })
}

fn put_y(
    a: &mut GWriteTable,
    u: usize,
    s_path: &[usize],
    g: &Tree,
) -> Result<(), String> {
    let b = old::b_addr();
    let z = a.rows.len();
    let n = (g.tip.k / 2) as usize;
    if s_path.len() < n + 1 {
        return Err("insufficient secondary ancestors".to_string());
    }
    let path = s_path[..n + 1].to_vec();
    let mut c = old::yprefix(&a.rows, u);
    c[1] = b.clone();
    for r in &path {
        c[*r] = b.clone();
    }
    if g.tip.k % 2 != 0 {
        let (r, high) = match &g.tip.core {
            TipCore::Odd { r, high } => (r.clone(), high.clone()),
            _ => return Err("tip core side mismatch".to_string()),
        };
        if path.last() == Some(&u) && a.holders.contains_key(&u) {
            let w: Vec<Packet> = r
                .iter()
                .filter(|(j, _)| *j == n)
                .map(|(_, p)| p.clone())
                .collect();
            let holders = a.holders.get(&u).cloned().unwrap_or_default();
            for (h, before, top) in holders {
                if !w.is_empty() {
                    let (_, tail) = split(&w[w.len() - 1]);
                    if tail != empty_packet()
                        && old::packets(false, &tail, &old::highest(n + 1)?)? <= 0
                        && old::packets(false, &w[w.len() - 1], &top)? <= 0
                        && w == old::fee_add(&before, &w[w.len() - 1..])?
                    {
                        if !high.is_empty() {
                            return Err("unexpected G body".to_string());
                        }
                        let (d, _v) = split(&w[w.len() - 1]);
                        let lo = gl::low_event(&h, u as i64);
                        let hi = gl::high_event(&lo, d as i64 + 1);
                        emit_shared(a, u, &hi, &w[w.len() - 1], &path)?;
                        put_ykids(a, z, &path, &g.low)?;
                        return Ok(());
                    }
                }
            }
        }
        let alloc = allocate(a, z, u, &path, &r, &mut c)?;
        let mut axes = alloc.axes;
        let mut fees = alloc.fees;
        let result = alloc.result;
        let nominal = alloc.nominal;
        let bridge = alloc.bridge;
        let mut primary = false;
        let mut low_opt: Option<wy::Addr> = None;
        let mut d_nom: i64 = 0;
        let mut e_nom: i64 = 0;
        let mut src_opt: Option<wy::Addr> = None;
        if let Some((low, d, e, q)) = &bridge {
            low_opt = Some(low.clone());
            d_nom = *d;
            e_nom = *e;
            let _ = q;
            grant(a, &mut c, u, &gl::high_event(low, *d))?;
            primary = true;
        } else if !result.is_empty() {
            let (low, d, e, q) = nominal
                .clone()
                .ok_or_else(|| "missing nominal".to_string())?;
            low_opt = Some(low.clone());
            d_nom = d;
            e_nom = e;
            primary = q == u;
            if primary && e < d {
                grant(a, &mut c, u, &gl::high_event(&low, d))?;
            }
            src_opt = axes.last().cloned();
            axes.pop();
            fees.pop();
        } else if fees.last().unwrap() != &vec![empty_packet()] {
            let low = axes.last().cloned().unwrap();
            low_opt = Some(low.clone());
            let root = wy::root(&low);
            if root == u as i64 {
                let (d, v) = split(&fees.last().unwrap()[0]);
                if v == empty_packet() {
                    return Err("no private".to_string());
                }
                grant(a, &mut c, u, &gl::high_event(&low, d as i64 + 1))?;
                primary = true;
            } else {
                let pos = path
                    .iter()
                    .position(|x| *x as i64 == root)
                    .ok_or_else(|| "signal root not in path".to_string())?;
                a.signal.insert(
                    z,
                    (
                        root as usize,
                        fees.last().unwrap().clone(),
                        path[..=pos].to_vec(),
                    ),
                );
            }
        }
        let mut axes_out = axes.clone();
        let mut fees_out = fees.clone();
        if !result.is_empty() && bridge.is_none() {
            axes_out.push(src_opt.clone().unwrap());
            fees_out.push(vec![result[0].1.clone()]);
        }
        a.axes.insert(z, axes_out);
        a.fees.insert(z, fees_out);
        a.rows.push(c.clone());

        let mut primary_entry: Option<(usize, Vec<Packet>, usize)> = None;
        if bridge.is_some() {
            let low = low_opt.as_ref().unwrap();
            let idx = axes
                .iter()
                .position(|x| x == low)
                .ok_or_else(|| "missing low axis".to_string())?;
            let mut fee = fees[idx].clone();
            fee.push(empty_packet());
            primary_entry = Some((u, fee, z + 1));
        } else if !result.is_empty()
            && primary
            && e_nom < d_nom
            && (result[0].1 != empty_packet() || result.len() > 1)
        {
            let low = low_opt.as_ref().unwrap();
            let idx = axes
                .iter()
                .position(|x| x == low)
                .ok_or_else(|| "missing low axis".to_string())?;
            let mut fee = fees[idx].clone();
            fee.push(empty_packet());
            primary_entry = Some((u, fee, z + 1));
        } else if !result.is_empty() && result[0].1 != empty_packet() {
            let j0 = path.len();
            let (d, v) = split(&result[0].1);
            let unbounded = v == empty_packet();
            let top = if unbounded {
                up(d as i64 - 1, &old::highest(j0 + 1)?)
            } else {
                result[0].1.clone()
            };
            let mut prefix: Vec<Packet> = Vec::new();
            for w in &fees {
                prefix = old::fee_add(&prefix, w)?;
            }
            let added = old::fee_add(&prefix, &vec![top.clone()])?;
            let header: Vec<(usize, Packet)> = added.into_iter().map(|v| (j0, v)).collect();
            let mut explicit = false;
            if !high.is_empty() && high[0].tip.k == old::sat(j0) {
                let (hr, hk) = match &high[0].tip.core {
                    TipCore::Odd { r, high: hk } => (r, hk),
                    _ => return Err("tip core side mismatch".to_string()),
                };
                if unbounded {
                    let lex = lex_with(hr, &header, |x, y| {
                        let c = cmp_ord(&x.0, &y.0);
                        if c != 0 {
                            Ok(c)
                        } else {
                            old::packets(false, &x.1, &y.1)
                        }
                    })?;
                    explicit = lex > 0
                        || (*hr == header
                            && (!hk.is_empty() || high[0].low != empty_packet()));
                } else {
                    explicit = hr.len() >= header.len()
                        && hr[..header.len()] == header[..]
                        && (hr.len() > header.len() || high[0].low != empty_packet());
                }
            }
            if !explicit {
                if result.len() > 1 {
                    return Err("no carry".to_string());
                }
                let src = src_opt.as_ref().unwrap();
                let lo = gl::low_event(src, z as i64);
                let (dtop, _) = split(&top);
                let h = gl::high_event(&lo, dtop as i64 + 1);
                emit_shared(a, z, &h, &top, &path)?;
            }
            if primary {
                let low = low_opt.as_ref().unwrap();
                let idx = axes
                    .iter()
                    .position(|x| x == low)
                    .ok_or_else(|| "missing low axis".to_string())?;
                let mut fee = fees[idx].clone();
                fee.push(empty_packet());
                primary_entry = Some((u, fee, z + 1));
            }
        } else if primary {
            if !result.is_empty() {
                let mut hidden: Vec<Packet> = Vec::new();
                if high.is_empty() {
                    let first = g.low.kids.first();
                    let more = match first {
                        Some(f) if f.tip == g.tip => f.low.clone(),
                        _ => empty_packet(),
                    };
                    let key = old::highest(path.len())?;
                    let cond1 = match first {
                        Some(f) => old::tips(false, &f.tip, &g.tip)? > 0,
                        None => false,
                    };
                    if cond1 {
                        // nothing to hide
                    } else if e_nom > 1 {
                        let cond = match first {
                            None => true,
                            Some(f) => f.tip != g.tip || f.low == empty_packet(),
                        };
                        if cond {
                            hidden.push(empty_packet());
                        }
                    } else if old::packets(false, &more, &key)? <= 0 {
                        hidden.push(key);
                        if more == empty_packet() {
                            hidden.push(empty_packet());
                        }
                    }
                }
                for w in hidden {
                    let m = a.rows.len();
                    let hval = c[u].clone();
                    addm(a, z, u, &hval, e_nom)?;
                    put_ykids(a, m, &path, &w)?;
                }
                let low = low_opt.as_ref().unwrap();
                let idx = axes
                    .iter()
                    .position(|x| x == low)
                    .ok_or_else(|| "missing low axis".to_string())?;
                let mut fee = fees[idx].clone();
                fee.push(empty_packet());
                primary_entry = Some((u, fee, a.rows.len()));
            } else {
                let price = fees.last().unwrap().clone();
                private(a, z, u, &price, &path)?;
            }
        }
        if let Some(entry) = primary_entry {
            a.primary.insert(z, entry);
        }
        let mut p2 = path.clone();
        p2.push(z);
        for m in &high {
            put_y(a, z, &p2, m)?;
        }
    } else {
        a.rows.push(c.clone());
        let short = match &g.tip.core {
            TipCore::EvenY(short) => short.clone(),
            _ => return Err("tip core side mismatch".to_string()),
        };
        let mut letters: Vec<Big> = Vec::new();
        for item in &short {
            if let yy::YItem::Num(v) = item {
                letters.push(Big::from_u64(*v as u64));
            }
        }
        let cols = wy::encode(&letters, false).map_err(|e| e.to_string())?;
        let mut names: HashMap<i64, i64> = HashMap::new();
        names.insert(0, 0);
        names.insert(1, 1);
        names.insert(2, z as i64);
        let mut actors: HashMap<i64, i64> = HashMap::new();
        actors.insert(4, z as i64);
        let mut k = 3usize;
        for item in short.iter().skip(3) {
            match item {
                yy::YItem::Weak(w) => {
                    let owner = *actors
                        .get(&w.owner)
                        .ok_or_else(|| "missing actor".to_string())? as usize;
                    let p = &path[..path.len().saturating_sub(1)];
                    put_ykids(a, owner, p, &w.name)?;
                }
                yy::YItem::Num(dv) => {
                    let mut col = a.rows[z].clone();
                    while col.len() < a.rows.len() {
                        col.push(Vec::new());
                    }
                    for (j, t) in cols[k].iter().enumerate().skip(2) {
                        let target = *names
                            .get(&(j as i64))
                            .ok_or_else(|| "missing name".to_string())?
                            as usize;
                        let r = elevated::reindex(t, &names)?;
                        col[target] = r;
                    }
                    let newpos = a.rows.len() as i64;
                    actors.insert(*dv, newpos);
                    names.insert(k as i64, newpos);
                    a.rows.push(col);
                    k += 1;
                }
            }
        }
    }
    put_ykids(a, z, &path, &g.low)?;
    Ok(())
}

fn private(
    a: &mut GWriteTable,
    z: usize,
    q: usize,
    price: &[Packet],
    early: &[usize],
) -> Result<(), String> {
    let (_d, v) = split(&price[0]);
    for w in old::parts(&[v], early.len())? {
        let m = a.rows.len();
        let hval = a.rows[z][q].clone();
        addm(a, z, q, &hval, 1)?;
        put_ykids(a, m, early, &w)?;
    }
    a.primary.insert(z, (q, price.to_vec(), a.rows.len()));
    Ok(())
}

#[derive(Clone)]
struct Future {
    val: Big,
    r: Option<usize>,
    d: Option<Vec<Packet>>,
    full: bool,
}

fn render(
    a: &GWriteTable,
    start: usize,
    nextitem: Option<Future>,
    check: bool,
) -> Result<Vec<Big>, String> {
    let y = wy::decode(&a.rows, check).map_err(|e| e.to_string())?;
    let mut y1 = y.clone();
    y1.push(Big::one());
    let (_, prof) = wy::packed(&y1, false).map_err(|e| e.to_string())?;
    let mut out: Vec<Big> = Vec::new();
    for j in start..y.len() {
        out.push(y[j].clone());
        if !a.signal.contains_key(&j) {
            continue;
        }
        let (q, c, early) = a.signal.get(&j).unwrap().clone();
        let low = a
            .axes
            .get(&j)
            .and_then(|v| v.last())
            .cloned()
            .ok_or_else(|| "missing axes".to_string())?;
        let related = low.len() > 2;
        let (d, _private0) = split(&c[0]);
        let h = gl::high_event(&low, d as i64 + 1);
        let mut col: wy::Column = a.rows[q]
            .iter()
            .enumerate()
            .map(|(j0, v)| std::cmp::min(v.clone(), prof[j0].floor(&h, false)))
            .collect();
        col.push(h.clone());
        let marker = wy::save(&prof[..q + 1], &col, false).map_err(|e| e.to_string())?;
        let mut future: Option<Future> = nextitem.clone();
        if j + 1 < y.len() {
            if let Some((qi, jj, idx)) = a.shared.get(&(j + 1)).cloned() {
                future = Some(Future {
                    val: y[j + 1].clone(),
                    r: Some(qi),
                    d: Some(vec![jj]),
                    full: idx < y.len() && y[idx] > y[j + 1],
                });
            } else if let Some((r, dd, k)) = a.primary.get(&(j + 1)).cloned() {
                let full = dd.len() > 1
                    || (k < y.len()
                        && a.rows[k]
                            .get(j + 1)
                            .map(|x| !x.is_empty())
                            .unwrap_or(false));
                let prefix = dd[..dd.len().min(1)].to_vec();
                future = Some(Future {
                    val: y[j + 1].clone(),
                    r: Some(r),
                    d: Some(prefix),
                    full,
                });
            } else {
                future = Some(Future {
                    val: y[j + 1].clone(),
                    r: None,
                    d: None,
                    full: false,
                });
            }
        }
        if let Some(fut) = &future {
            if fut.val > marker
                || (fut.val == marker
                    && fut.r == Some(q)
                    && fut.d.as_deref() == Some(c.as_slice())
                    && fut.full)
            {
                continue;
            }
        }
        let mut b = GWriteTable {
            rows: a.rows[..j + 1].to_vec(),
            profs: Vec::new(),
            axes: a.axes.clone(),
            fees: a.fees.clone(),
            holders: a
                .holders
                .iter()
                .filter(|(k, _)| **k <= j)
                .map(|(k, v)| (*k, v.clone()))
                .collect(),
            shared: HashMap::new(),
            primary: HashMap::new(),
            signal: HashMap::new(),
        };
        if related {
            if c.len() != 1 {
                return Err("bad quarter".to_string());
            }
            emit_shared(&mut b, q, &h, &c[0], &early)?;
        } else {
            let mut row = a.rows[q].clone();
            row.push(h.clone());
            while row.len() < j + 1 {
                row.push(Vec::new());
            }
            b.rows.push(row);
            private(&mut b, j + 1, q, &c, &early)?;
        }
        out.extend(render(&b, j + 1, future, check)?);
    }
    Ok(out)
}

fn ywrite(gs: &[Tree], check: bool) -> Result<Vec<Big>, String> {
    let rows = wy::encode(
        &[Big::one(), Big::from_u64(2), Big::from_u64(4)],
        false,
    )
    .map_err(|e| e.to_string())?;
    let mut axes: HashMap<usize, Vec<wy::Addr>> = HashMap::new();
    axes.insert(2, vec![old::l_addr(), old::b_addr()]);
    let mut fees: HashMap<usize, Vec<Vec<Packet>>> = HashMap::new();
    fees.insert(
        2,
        vec![vec![empty_packet()], vec![empty_packet()]],
    );
    let mut a = GWriteTable {
        rows,
        profs: Vec::new(),
        axes,
        fees,
        holders: HashMap::new(),
        shared: HashMap::new(),
        primary: HashMap::new(),
        signal: HashMap::new(),
    };
    for g in gs {
        put_y(&mut a, 2, &[2], g)?;
    }
    render(&a, 2, None, check)
}

fn bpacket(
    t: &[BtCol],
    base: i64,
    i0: usize,
    end: usize,
    u: i64,
    s_path: &[i64],
) -> Result<Packet, String> {
    let mut a: Vec<Tree> = Vec::new();
    let mut i = i0;
    while i < end {
        let c = &t[i];
        if *c == sf::bare(&[u]) {
            let mut cols: Vec<BtCol> = Vec::new();
            for z in &t[i..end] {
                if *z == *c {
                    cols.push(Vec::new());
                } else {
                    let moved = copy_forest(
                        &BtForest(vec![z.clone()]),
                        0,
                        -base - i as i64,
                        -1,
                        &BtForest::new(),
                    );
                    cols.push(moved[0].clone());
                }
            }
            return Ok(Packet {
                kids: a,
                v: mk_v(BV::Bt(BtForest(cols))),
            });
        }
        let j = end.min(old::stop_b(t, i + 1, base + i as i64));
        a.push(bchild(t, base, i, j, s_path)?);
        i = j;
    }
    Ok(Packet { kids: a, v: None })
}

fn bfee(w: &[BtCol], z: i64, path: &[i64]) -> Result<Packet, String> {
    let mut t = 0usize;
    while t < w.len() && w[t] == sf::bare(&[z, z]) {
        t += 1;
    }
    let bp = bpacket(w, z + 1, t, w.len(), z, path)?;
    Ok(up(t as i64, &bp))
}

fn bchild(
    t: &[BtCol],
    base: i64,
    i: usize,
    end: usize,
    s_path: &[i64],
) -> Result<Tree, String> {
    let mut c = t[i].clone();
    if c.is_empty() {
        return Err("new first column should be double-bare or higher".to_string());
    }
    let highpos = c
        .iter()
        .position(|(_, w)| !w.is_empty())
        .unwrap_or(c.len());
    if highpos < 2 {
        if highpos >= c.len() {
            return Err("highpos out of range".to_string());
        }
        let p0 = c[highpos].0;
        let mut nc: BtCol = c[..highpos].to_vec();
        for _ in 0..(2 - highpos) {
            nc.push((p0, BtForest::new()));
        }
        nc.extend_from_slice(&c[highpos..]);
        c = nc;
    }
    let j = s_path
        .iter()
        .position(|x| *x == c[1].0)
        .ok_or_else(|| "path missing second row parent".to_string())?;
    let path = s_path[..=j].to_vec();
    if c.len() >= 3 {
        let mut r: Vec<(usize, Packet)> = Vec::new();
        for (u, w) in &c[2..] {
            let ui = path
                .iter()
                .position(|x| x == u)
                .ok_or_else(|| "path missing high parent".to_string())?;
            let bf = bfee(&w[..], base + i as i64, &path)?;
            r.push((ui, bf));
        }
        let own = old::sat(j);
        let mut sp = path.clone();
        sp.push(base + i as i64);
        let w = bpacket(t, base, i + 1, end, base + i as i64, &sp)?;
        let split = w
            .kids
            .iter()
            .position(|x| x.tip.k <= own)
            .unwrap_or(w.kids.len());
        let high = w.kids[..split].to_vec();
        let lowkids = w.kids[split..].to_vec();
        let v = w.v;
        return Ok(Tree {
            tip: Tip {
                k: own,
                core: TipCore::Odd { r, high },
            },
            low: Packet {
                kids: lowkids,
                v,
            },
        });
    }
    bdual(t, base, i, end, &path)
}

fn internal_b_g(
    f: &[BtCol],
    b: i64,
    idx: &HashMap<i64, i64>,
    path_no_last: &[i64],
    q: i64,
) -> Result<tw::Code<Packet>, String> {
    let mut out: tw::Code<Packet> = Vec::new();
    let mut a = 0usize;
    let mut n = idx.len() as i64;
    let mut idx = idx.clone();
    while a < f.len() {
        let c = &f[a];
        let u = c[0].0;
        let cond = *c == sf::bare(&[u]) || (c.len() > 1 && c[1].0 < q);
        if cond {
            let e = old::stop_b(f, a + 1, u);
            let w = bpacket(f, b, a, e, u, path_no_last)?;
            let parent = *idx
                .get(&u)
                .ok_or_else(|| "missing internal parent".to_string())?;
            out.push(tw::Item::Weak(tw::Weak { parent, name: w }));
            a = e;
        } else {
            let key = b + a as i64;
            let mut ids = idx.clone();
            ids.insert(key, n);
            let mut col: Vec<(i64, tw::Code<Packet>)> = Vec::new();
            for (p, h) in c {
                let parent = *idx
                    .get(p)
                    .ok_or_else(|| "missing column parent".to_string())?;
                let code = internal_b_g(&h[..], b + a as i64 + 1, &ids, path_no_last, q)?;
                col.push((parent, code));
            }
            out.push(tw::Item::Col(col));
            idx = ids;
            n += 1;
            a += 1;
        }
    }
    Ok(out)
}

fn bdual(
    t: &[BtCol],
    base: i64,
    i: usize,
    end: usize,
    path: &[i64],
) -> Result<Tree, String> {
    let r = base + i as i64;
    let q = *path.last().unwrap();
    let mut j = i + 1;
    while j < end {
        let c = &t[j];
        if c[0].0 == r
            && c[0].1.is_empty()
            && (c.len() == 1
                || c[1].0 < q
                || (c[1].0 == q && c[1].1.is_empty()))
        {
            break;
        }
        j += 1;
    }
    let mut core: tw::Code<Packet> = vec![
        tw::Item::Col(Vec::new()),
        tw::Item::Col(vec![(0, Vec::new()), (0, Vec::new())]),
    ];
    let mut idx: HashMap<i64, i64> = HashMap::new();
    idx.insert(q, 0);
    idx.insert(r, 1);
    core.extend(internal_b_g(
        &t[i + 1..j],
        r + 1,
        &idx,
        &path[..path.len() - 1],
        q,
    )?);
    let low = bpacket(t, base, j, end, r, path)?;
    Ok(Tree {
        tip: Tip {
            k: 2 * (path.len() as i64 - 1),
            core: TipCore::EvenBt(core),
        },
        low,
    })
}

fn bread(h: &BtForest) -> Result<Vec<Tree>, String> {
    let mut t = BtForest(vec![Vec::new()]);
    let tail: Vec<BtCol> = if h.len() > 1 {
        h[1..].to_vec()
    } else {
        Vec::new()
    };
    t.extend(copy_forest(
        &BtForest(tail),
        1,
        -1,
        -1,
        &BtForest::new(),
    ));
    let p = bpacket(&t, 0, 1, t.len(), 0, &[0])?;
    if p.v.is_some() || p.kids.iter().any(|z| z.tip.k != 1) {
        return Err("need outer saturated column".to_string());
    }
    Ok(p.kids)
}

fn put_bkids(
    out: &mut Vec<BtCol>,
    base: i64,
    u: i64,
    s_path: &[i64],
    w: &Packet,
) -> Result<(), String> {
    for g in &w.kids {
        put_b(out, base, u, s_path, g)?;
    }
    if let Some(v) = &w.v {
        if !v.is_empty() {
            let k = base + out.len() as i64;
            for c in v.bt() {
                if c.is_empty() {
                    out.push(sf::bare(&[u]));
                } else {
                    let moved = copy_forest(
                        &BtForest(vec![c.clone()]),
                        0,
                        k,
                        -1,
                        &BtForest::new(),
                    );
                    out.push(moved[0].clone());
                }
            }
        }
    }
    Ok(())
}

fn inner_b_g(
    f: &[tw::Item<Packet>],
    org: i64,
    stack_in: &[i64],
    t_no_last: &[i64],
) -> Result<BtForest, String> {
    let mut a: Vec<BtCol> = Vec::new();
    let mut stack = stack_in.to_vec();
    for item in f {
        match item {
            tw::Item::Weak(w) => {
                let u = stack[w.parent as usize];
                put_bkids(&mut a, org, u, t_no_last, &w.name)?;
            }
            tw::Item::Col(col) => {
                let base_idx = org + a.len() as i64;
                stack.push(base_idx);
                let mut outcol: Vec<(i64, BtForest)> = Vec::new();
                for (p, h) in col {
                    let sub = inner_b_g(h, org + a.len() as i64 + 1, &stack, t_no_last)?;
                    outcol.push((stack[*p as usize], sub));
                }
                a.push(outcol);
            }
        }
    }
    Ok(BtForest(a))
}

fn put_b(
    out: &mut Vec<BtCol>,
    base: i64,
    u: i64,
    s_path: &[i64],
    g: &Tree,
) -> Result<(), String> {
    let z = base + out.len() as i64;
    let n = (g.tip.k / 2) as usize;
    if s_path.len() < n + 1 {
        return Err("insufficient secondary ancestors".to_string());
    }
    let t = s_path[..n + 1].to_vec();
    if g.tip.k % 2 != 0 {
        let (r, high) = match &g.tip.core {
            TipCore::Odd { r, high } => (r.clone(), high.clone()),
            _ => return Err("tip core side mismatch".to_string()),
        };
        let mut c = sf::bare(&[u, *t.last().unwrap()]);
        for (j, mark) in &r {
            let p = t[*j];
            if *mark != empty_packet() {
                let mut h: Vec<BtCol> = Vec::new();
                let (d, tail) = split(mark);
                for _ in 0..d {
                    h.push(sf::bare(&[z, z]));
                }
                put_bkids(&mut h, z + 1, z, &t, &tail)?;
                let hf = BtForest(h);
                while !c.is_empty()
                    && c[c.len() - 1].0 == p
                    && c[c.len() - 1].1 < hf
                {
                    c.pop();
                }
                c.push((p, hf));
            } else {
                c.extend(sf::bare(&[p]));
            }
        }
        out.push(c);
        for m in &high {
            let mut sp = t.clone();
            sp.push(z);
            put_b(out, base, z, &sp, m)?;
        }
    } else {
        out.push(sf::bare(&[u, *t.last().unwrap()]));
        let code = match &g.tip.core {
            TipCore::EvenBt(c) => c.clone(),
            _ => return Err("tip core side mismatch".to_string()),
        };
        let stack0 = [*t.last().unwrap(), z];
        let sub = inner_b_g(&code[2..], z + 1, &stack0, &t[..t.len() - 1])?;
        out.extend(sub);
    }
    put_bkids(out, base, z, &t, &g.low)?;
    Ok(())
}

fn bwrite(gs: &[Tree]) -> Result<BtForest, String> {
    let mut r: Vec<BtCol> = vec![Vec::new()];
    for g in gs {
        put_b(&mut r, 0, 0, &[0], g)?;
    }
    let mut out = BtForest(vec![tg::head_col()]);
    out.extend(copy_forest(
        &BtForest(r[1..].to_vec()),
        0,
        1,
        -1,
        &BtForest::new(),
    ));
    Ok(out)
}

pub fn build(bt: bool, gs: &[Tree], check: bool) -> Result<BV, String> {
    if bt {
        Ok(BV::Bt(bwrite(gs)?))
    } else {
        Ok(BV::Y(ywrite(gs, check)?))
    }
}

pub fn unpack(bt: bool, h: &BV) -> Result<Vec<Tree>, String> {
    if bt {
        bread(h.bt())
    } else {
        yread(h.y())
    }
}

fn decode_forest(h: &BtForest) -> BtForest {
    let mut out = BtForest(vec![Vec::new()]);
    let tail: Vec<BtCol> = if h.len() > 1 {
        h[1..].to_vec()
    } else {
        Vec::new()
    };
    out.extend(copy_forest(
        &BtForest(tail),
        1,
        -1,
        -1,
        &BtForest::new(),
    ));
    out
}

fn encode_forest(t: &BtForest) -> BtForest {
    let mut out = BtForest(vec![tg::head_col()]);
    let tail: Vec<BtCol> = if t.len() > 1 {
        t[1..].to_vec()
    } else {
        Vec::new()
    };
    out.extend(copy_forest(
        &BtForest(tail),
        0,
        1,
        -1,
        &BtForest::new(),
    ));
    out
}

fn bt_limit_bt() -> &'static BtForest {
    static LIMIT: OnceLock<BtForest> = OnceLock::new();
    LIMIT.get_or_init(|| {
        let btop = embedding::limit_ref().clone();
        let w = dc::encode(true, &BV::Bt(btop), false).expect("encode B_TOP");
        w[0].bt().clone()
    })
}

pub struct Front {
    pub tr: s::Translator,
    pub bt: bool,
    pub check: bool,
    tip_cache: RefCell<HashMap<(Tip, i64), Tip>>,
}

impl Front {
    pub fn new(bt: bool, check: bool) -> Self {
        Front {
            tr: s::Translator::new(bt, check),
            bt,
            check,
            tip_cache: RefCell::new(HashMap::new()),
        }
    }

    pub fn move_small(&self, v: &BV) -> Result<BV, String> {
        self.tr.move_small(v)
    }

    fn map_v(&self, v: &Option<BV>) -> Result<Option<BV>, String> {
        match v {
            None => Ok(None),
            Some(x) => {
                let ms = |e: &BV| self.tr.move_small(e);
                let r = s::map_cnf(x, self.bt, &ms)?;
                Ok(mk_v(r))
            }
        }
    }

    pub fn tree(&self, g: &Tree, m: i64) -> Result<Tree, String> {
        let mut kids = Vec::new();
        for q in &g.low.kids {
            kids.push(self.tree(q, m)?);
        }
        let v = self.map_v(&g.low.v)?;
        Ok(Tree {
            tip: self.tip(&g.tip, m)?,
            low: Packet { kids, v },
        })
    }

    pub fn tip(&self, t: &Tip, m: i64) -> Result<Tip, String> {
        if *t == delta_tip() {
            return Ok(t.clone());
        }
        if let Some(v) = self.tip_cache.borrow().get(&(t.clone(), m)).cloned() {
            return Ok(v);
        }
        let out = self.tip_uncached(t, m)?;
        {
            let mut cache = self.tip_cache.borrow_mut();
            if cache.len() >= 4096 {
                cache.clear();
            }
            cache.insert((t.clone(), m), out.clone());
        }
        Ok(out)
    }

    fn tip_uncached(&self, t: &Tip, m: i64) -> Result<Tip, String> {
        let bt = self.bt;
        if t.k % 2 != 0 {
            let (r, hi) = match &t.core {
                TipCore::Odd { r, high } => (r, high),
                _ => return Err("tip core side mismatch".to_string()),
            };
            let mut rr: Vec<(usize, Packet)> = Vec::new();
            for (q, v) in r {
                let mut pkids = Vec::new();
                for z in &v.kids {
                    pkids.push(self.tree(z, m)?);
                }
                let pv = self.map_v(&v.v)?;
                rr.push((*q, Packet { kids: pkids, v: pv }));
            }
            let mut hh = Vec::new();
            for q in hi {
                hh.push(self.tree(q, m)?);
            }
            return Ok(Tip {
                k: t.k,
                core: TipCore::Odd { r: rr, high: hh },
            });
        }
        let (d, a) = old::pack(bt, t, m)?;
        if self.check {
            dc::least(bt, &d)?;
            if dc::tree(bt, &d)?.head != d {
                return Err("compressed form is not a real head".to_string());
            }
            if old::unroll(bt, &d, t.k, &a, m)? != *t {
                return Err("compression mismatch".to_string());
            }
        }
        let mut b = Vec::new();
        for q in &a {
            b.push(self.tip(q, m)?);
        }
        let z = self.head(&d)?;
        let r = old::unroll(!bt, &z, t.k, &b, m)?;
        if self.check {
            let (d2, a2) = old::pack(!bt, &r, m)?;
            if d2 != z || a2 != b {
                return Err("recompression mismatch".to_string());
            }
        }
        Ok(r)
    }

    pub fn resolve(&self, bt: bool, h: &BV) -> Result<BV, String> {
        if super::budget::expired() {
            return Err(super::budget::exceeded());
        }
        if bt && h.bt() >= bt_limit_bt() {
            return Err("missing pair".to_string());
        }
        let mut m = 0i64;
        for v in s::leaves(bt, h)? {
            let idx = s::index(bt, &v)? + 1;
            if idx > m {
                m = idx;
            }
        }
        let mut pure = h.clone();
        if bt {
            let a = decode_forest(h.bt());
            let expected = graded_static::inflate(&a);
            if self.check && graded_static::deflate(&expected) != a {
                return Err("inflate/deflate cap failed".to_string());
            }
            pure = BV::Bt(encode_forest(&expected));
        }
        let g = unpack(bt, &pure)?;
        if self.check {
            let built = build(bt, &g, self.check)?;
            if built != pure {
                return Err("secondary table cannot be restored".to_string());
            }
        }
        let mut z = Vec::new();
        for t in &g {
            z.push(self.tree(t, m)?);
        }
        let mut r = build(!bt, &z, self.check)?;
        if self.check && unpack(!bt, &r)? != z {
            return Err("output secondary table cannot be restored".to_string());
        }
        if !bt {
            let a = decode_forest(r.bt());
            let expected = graded_static::deflate(&a);
            if self.check && graded_static::inflate(&expected) != a {
                return Err("deflate/inflate cap failed".to_string());
            }
            r = BV::Bt(encode_forest(&expected));
        }
        Ok(r)
    }

    pub fn head(&self, h: &BV) -> Result<BV, String> {
        if super::budget::expired() {
            return Err(super::budget::exceeded());
        }
        self.tr.head(h, &|b, x| self.resolve(b, x))
    }

    pub fn alphabet(
        &self,
        h: &BV,
        change: &dyn Fn(&BV) -> Result<BV, String>,
    ) -> Result<BV, String> {
        let bt = self.bt;
        let a = s::leaves(bt, h)?;
        let mut table1: HashMap<BV, BV> = HashMap::new();
        for (i, e) in a.iter().enumerate() {
            table1.insert(e.clone(), s::epsilon(bt, i as i64)?);
        }
        let z = s::rename(bt, h, &table1)?;
        let hz = self.head(&z)?;
        let mut table2: HashMap<BV, BV> = HashMap::new();
        for (i, e) in a.iter().enumerate() {
            table2.insert(s::epsilon(!bt, i as i64)?, change(e)?);
        }
        s::rename(!bt, &hz, &table2)
    }
}

thread_local! {
    static FRONT_CACHE: RefCell<HashMap<(bool, bool), Rc<Front>>> = RefCell::new(HashMap::new());
}

fn get_front(bt: bool, check: bool) -> Rc<Front> {
    FRONT_CACHE.with(|c| {
        let mut m = c.borrow_mut();
        if let Some(f) = m.get(&(bt, check)) {
            return f.clone();
        }
        let f = Rc::new(Front::new(bt, check));
        m.insert((bt, check), f.clone());
        f
    })
}

pub fn translate(
    z: &BV,
    bt: bool,
    change: Option<&dyn Fn(&BV) -> Result<BV, String>>,
    check: bool,
) -> Result<BV, String> {
    super::budget::with_budget(super::budget::BUDGET_MS, || {
        translate_inner(z, bt, change, check)
    })
}

fn translate_inner(
    z: &BV,
    bt: bool,
    change: Option<&dyn Fn(&BV) -> Result<BV, String>>,
    check: bool,
) -> Result<BV, String> {
    if bt && z.bt() >= bt_limit_bt() {
        return Err("exceeds specified letter interval".to_string());
    }
    if check {
        dc::least(bt, z)?;
    }
    let f = get_front(bt, check);
    let default_change;
    let change_fn: &dyn Fn(&BV) -> Result<BV, String> = match change {
        Some(x) => x,
        None => {
            default_change = |e: &BV| f.tr.move_small(e);
            &default_change
        }
    };
    let w = [z.clone()];
    let transform = |h: &BV| f.alphabet(h, change_fn);
    let out = s::map_word(&w, bt, &transform, change_fn)?[0].clone();
    if check {
        dc::least(!bt, &out)?;
    }
    Ok(out)
}

pub fn predict(y: &[Big], check: bool) -> Result<BtForest, String> {
    super::budget::with_budget(super::budget::BUDGET_MS, || predict_inner(y, check))
}

fn predict_inner(y: &[Big], check: bool) -> Result<BtForest, String> {
    if check && !wy::standard(y) {
        return Err("requires standard Y word".to_string());
    }
    let f = get_front(false, check);
    let yv = BV::Y(y.to_vec());
    let out = f.tr.value(&yv, &|b, x| f.resolve(b, x))?;
    if check {
        if out.bt() >= embedding::limit_ref() || !embedding::bt_standard(out.bt()) {
            return Err("BT standardness or re-read failed".to_string());
        }
        let f2 = get_front(true, true);
        let back = f2.tr.value(&out, &|b, x| f2.resolve(b, x))?;
        if back != yv {
            return Err("BT standardness or re-read failed".to_string());
        }
    }
    Ok(out.into_bt())
}

pub fn invert(b: &BtForest, check: bool) -> Result<Vec<Big>, String> {
    super::budget::with_budget(super::budget::BUDGET_MS, || invert_inner(b, check))
}

fn invert_inner(b: &BtForest, check: bool) -> Result<Vec<Big>, String> {
    if b >= embedding::limit_ref() || (check && !embedding::bt_standard(b)) {
        return Err("requires standard BT table strictly below the omega-Y limit".to_string());
    }
    let f = get_front(true, check);
    let bv = BV::Bt(b.clone());
    let out = f.tr.value(&bv, &|bt, x| f.resolve(bt, x))?;
    if check {
        let ok = wy::standard(out.y()) && {
            let f2 = get_front(false, true);
            let back = f2.tr.value(&out, &|bt, x| f2.resolve(bt, x))?;
            back == bv
        };
        if !ok {
            return Err("Y standardness or re-read failed".to_string());
        }
    }
    Ok(out.into_y())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graded::bt::{parse_bt, parse_y, show_bt, show_y};

    #[test]
    fn known_general_pairs() {
        let cases = [
            ("1,4,6,7,8", "(0)(1^(2,2)(2,1),1^(2,2),1)(2^(3,3)(3,1),1)(3^(4,4)(4,1))(4)"),
            ("1,3,8,9,2,5,13,21,25", "(0)(1^(2,2))"),
            ("1,3,9", "(0)(1^(2,2),1)"),
            ("1,4", "(0)(1^(2,2)(2))"),
            ("1,3,10", "(0)(1^(2,2),1^(2))"),
            ("1,4,5,2,6,9,10,10", "(0)(1^(2,2)(2)(4)(4))"),
            ("1,3,9,26", "(0)(1^(2,2),1)(2^(3,3),2)"),
        ];
        for (ys, bs) in cases {
            let y = parse_y(ys).unwrap();
            let b = parse_bt(bs).unwrap();
            let got_b = predict(&y, true).unwrap();
            assert_eq!(show_bt(&got_b), bs, "predict {}", ys);
            let got_y = invert(&b, true).unwrap();
            assert_eq!(show_y(&got_y), ys, "invert {}", bs);
        }
    }
}

