//! Reuses eta rows after mu rows; native standard terms up to Y=(1,3,8).

use super::bt::{copy_forest, BtCol, BtForest};
use super::double_code as dc;
use super::elevated;
use super::eta138_caps::{deflate, inflate};
use super::graft_y as gy;
use super::open_front as op;
use super::self_front as sf;
use super::strong as st;
use super::template_charge as ch;
use super::template_graft as tg;
use super::template_self as s;
use super::template_weak as tw;
use super::template_y_weak as yy;
use super::template_y_weak_epsilon as ep;
use super::template_y_weak_epsilon::{Cnf, NameVal};
use super::val::BV;
use super::wy;
use crate::Big;
use std::collections::{HashMap, HashSet};

pub(crate) fn l_addr() -> wy::Addr {
    wy::extend(&wy::bottom(), 0, 0).unwrap()
}
pub(crate) fn b_addr() -> wy::Addr {
    wy::extend(&wy::bottom(), 1, 0).unwrap()
}
pub(crate) fn p_addr() -> wy::Addr {
    wy::extend(&wy::bottom(), 2, 0).unwrap()
}

pub fn y1() -> Vec<Big> {
    vec![
        Big::from_u64(4),
        Big::from_u64(9),
        Big::from_u64(22),
    ]
}

pub fn b1() -> BtForest {
    let eb = op::eb();
    BtForest(vec![
        eb[0].clone(),
        vec![
            (1, BtForest(vec![sf::bare(&[2, 1])])),
            (1, BtForest(vec![sf::bare(&[2])])),
        ],
    ])
}

pub fn border(bt: bool) -> BV {
    if bt {
        BV::Bt(b1())
    } else {
        BV::Y(y1())
    }
}

fn mk_v(v: BV) -> Option<BV> {
    if v.is_empty() {
        None
    } else {
        Some(v)
    }
}

fn v_or(o: &Option<BV>, bt: bool) -> BV {
    match o {
        Some(v) => v.clone(),
        None => {
            if bt {
                BV::Bt(BtForest::new())
            } else {
                BV::Y(Vec::new())
            }
        }
    }
}

pub(crate) fn sat(n: usize) -> i64 {
    2 * (n as i64) + 1
}
fn dual(n: usize) -> i64 {
    2 * (n as i64) + 2
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct Packet {
    pub kids: Vec<Tree>,
    pub v: Option<BV>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Tip {
    pub k: i64,
    pub core: TipCore,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum TipCore {
    Odd {
        r: Vec<(usize, Packet)>,
        high: Vec<Tree>,
    },
    EvenBt(tw::Code<Packet>),
    EvenY(yy::YCode<Packet>),
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Tree {
    pub tip: Tip,
    pub low: Packet,
}

impl Tree {
    fn default_low(tip: Tip) -> Tree {
        Tree {
            tip,
            low: Packet::default(),
        }
    }
}

pub(crate) fn empty_packet() -> Packet {
    Packet::default()
}

pub(crate) fn stop_y(y: &[Big], mut i: usize, m: &Big) -> usize {
    while i < y.len() && y[i] > *m {
        i += 1;
    }
    i
}

pub(crate) fn stop_b(t: &[BtCol], mut i: usize, m: i64) -> usize {
    while i < t.len() && !t[i].is_empty() && t[i][0].0 >= m {
        i += 1;
    }
    i
}

fn _bill(powers: &[Option<BV>]) -> Result<Option<BV>, String> {
    let mut cs: Vec<Cnf> = Vec::new();
    for v in powers {
        cs.push(ep::cnf(&v_or(v, false), false)?);
    }
    let data = ch::number(cs);
    let a = ep::restore_cnf(&data, false, None)?;
    let w = a.y();
    if w.iter().any(|t| *t > Big::one()) {
        Ok(mk_v(a))
    } else {
        let mut out = vec![Big::one()];
        out.extend_from_slice(w);
        Ok(mk_v(BV::Y(out)))
    }
}

fn _contract(price: &[Big]) -> Result<Vec<BV>, String> {
    if price.is_empty() {
        return Err("price must be positive".to_string());
    }
    let tail: &[Big] = if price.iter().any(|t| *t > Big::one()) {
        price
    } else {
        &price[1..]
    };
    let c = ep::cnf(&BV::Y(tail.to_vec()), false)?;
    let mut out = Vec::new();
    for p in ch::parts(&c) {
        out.push(ep::restore_cnf(&p, false, None)?);
    }
    Ok(out)
}

pub fn bill(seq: &[Packet]) -> Result<Packet, String> {
    let mut heavy: Vec<Tree> = Vec::new();
    let mut i = 0usize;
    while i < seq.len() && !seq[i].kids.is_empty() {
        let z = &seq[i].kids[0];
        let w = if z.low != empty_packet() {
            seq[i].clone()
        } else {
            Packet {
                kids: seq[i].kids[1..].to_vec(),
                v: seq[i].v.clone(),
            }
        };
        heavy.push(Tree {
            tip: z.tip.clone(),
            low: w,
        });
        i += 1;
    }
    let light: Vec<Option<BV>> = seq[i..].iter().map(|w| w.v.clone()).collect();
    let tail = if !heavy.is_empty() {
        let mut cs: Vec<Cnf> = Vec::new();
        for v in &light {
            cs.push(ep::cnf(&v_or(v, false), false)?);
        }
        ep::restore_cnf(&ch::number(cs), false, None)?
    } else {
        match _bill(&light)? {
            Some(v) => v,
            None => BV::Y(Vec::new()),
        }
    };
    Ok(Packet {
        kids: heavy,
        v: mk_v(tail),
    })
}

pub fn contract(grade: &Packet) -> Result<Vec<Packet>, String> {
    if *grade == empty_packet() {
        return Err("zero fee".to_string());
    }
    let mut out = Vec::new();
    for z in &grade.kids {
        let w = &z.low;
        if !w.kids.is_empty()
            && w.kids[0].tip == z.tip
            && w.kids[0].low != empty_packet()
        {
            out.push(w.clone());
        } else {
            let mut kids = vec![Tree::default_low(z.tip.clone())];
            kids.extend(w.kids.iter().cloned());
            out.push(Packet {
                kids,
                v: w.v.clone(),
            });
        }
    }
    if grade.kids.is_empty() {
        let empty: Vec<Big> = Vec::new();
        let price: &[Big] = match &grade.v {
            Some(v) => v.y(),
            None => &empty,
        };
        for v in _contract(price)? {
            out.push(Packet {
                kids: Vec::new(),
                v: mk_v(v),
            });
        }
    } else {
        let c = ep::cnf(&v_or(&grade.v, false), false)?;
        for p in ch::parts(&c) {
            let v = ep::restore_cnf(&p, false, None)?;
            out.push(Packet {
                kids: Vec::new(),
                v: mk_v(v),
            });
        }
    }
    Ok(out)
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

fn cmp_opt(a: &Option<BV>, b: &Option<BV>) -> i64 {
    match (a, b) {
        (None, None) => 0,
        (None, Some(_)) => -1,
        (Some(_), None) => 1,
        (Some(x), Some(y)) => cmp_ord(x, y),
    }
}

pub fn rows(a: &wy::Table) -> Result<Vec<Vec<(wy::Addr, usize)>>, String> {
    let p = p_addr();
    let mut out: Vec<Vec<(wy::Addr, usize)>> = Vec::with_capacity(a.len());
    for (i, c) in a.iter().enumerate() {
        if i < 3 || c[2] < p {
            out.push(Vec::new());
            continue;
        }
        let mut events: Vec<wy::Addr> = Vec::new();
        for (r, h) in c.iter().enumerate() {
            if h.is_empty() || wy::root(h) != r as i64 {
                continue;
            }
            if h.len() == 2 {
                let deg = wy::degree(h);
                if deg > 1 {
                    return Err("single-pair degree out of range".to_string());
                }
                if deg >= 0 {
                    for d in 0..=deg {
                        events.push(
                            wy::extend(&wy::bottom(), r as i64, d)
                                .map_err(|e| e.to_string())?,
                        );
                    }
                }
            } else if h.len() == 3 && h[0][2] == 1 && h[1][2] == 0 {
                events.push(h.clone());
            } else {
                return Err("compound row out of range".to_string());
            }
        }
        events.sort();
        let mut slots: Vec<(wy::Addr, usize)> = Vec::new();
        for h in events {
            let r = wy::root(&h);
            let rr = r as usize;
            let mut found = None;
            if r >= 0 {
                for t in (rr..i).rev() {
                    if c[t] >= h && (t == rr || a[t][rr] >= h) {
                        found = Some(t);
                        break;
                    }
                }
            }
            let j = found.ok_or_else(|| "no supplier slot".to_string())?;
            slots.push((h, j));
        }
        out.push(slots);
    }
    Ok(out)
}

pub fn opened(seq: &[Packet], n: usize) -> bool {
    !seq.is_empty()
        && !seq[0].kids.is_empty()
        && seq[0].kids[0].tip.k >= 2 * (n as i64 - 1)
}

pub fn charge(seq: &[Packet], n: usize) -> Result<Vec<Packet>, String> {
    if opened(seq, n) {
        Ok(seq.to_vec())
    } else {
        Ok(vec![bill(seq)?])
    }
}

pub fn parts(grades: &[Packet], n: usize) -> Result<Vec<Packet>, String> {
    if opened(grades, n) {
        return Ok(grades.to_vec());
    }
    if grades.len() != 1 {
        return Err("low fee contains multiple packets".to_string());
    }
    contract(&grades[0])
}

pub fn fee_add(a: &[Packet], b: &[Packet]) -> Result<Vec<Packet>, String> {
    let mut j = a.len();
    while j > 0 && packets(false, &a[j - 1], &b[0])? < 0 {
        j -= 1;
    }
    let mut out = a[..j].to_vec();
    out.extend_from_slice(b);
    Ok(out)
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
    Ok(if a.len() > b.len() {
        1
    } else if a.len() < b.len() {
        -1
    } else {
        0
    })
}

pub fn fee_less(a: &[Packet], b: &[Packet]) -> Result<bool, String> {
    Ok(lex_with(a, b, |x, y| packets(false, x, y))? < 0)
}

pub fn fee_minus(a: &[Packet], b: &[Packet]) -> Vec<Packet> {
    let mut k = 0usize;
    let m = a.len().min(b.len());
    while k < m && a[k] == b[k] {
        k += 1;
    }
    b[k..].to_vec()
}

pub struct ReadTable {
    pub rows: wy::Table,
    pub levels: HashMap<usize, Vec<(usize, Option<usize>)>>,
    pub omit: HashSet<usize>,
    pub stop: HashMap<usize, usize>,
    pub cost: HashMap<usize, Vec<Packet>>,
    pub raw: HashMap<usize, Vec<(usize, usize)>>,
    pub plus: HashSet<usize>,
    pub owner: HashMap<usize, usize>,
    pub length: Vec<usize>,
}

pub fn prepare(y: &[Big]) -> Result<ReadTable, String> {
    let a_rows = wy::encode(y, false).map_err(|e| e.to_string())?;
    let r = rows(&a_rows)?;
    let p = p_addr();
    let l = l_addr();
    let b = b_addr();
    let mut levels: HashMap<usize, Vec<(usize, Option<usize>)>> = HashMap::new();
    let mut omit: HashSet<usize> = HashSet::new();
    let mut stop: HashMap<usize, usize> = HashMap::new();
    let mut cost: HashMap<usize, Vec<Packet>> = HashMap::new();
    let mut raw: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();
    let mut plus: HashSet<usize> = HashSet::new();
    let mut owner: HashMap<usize, usize> = HashMap::new();
    for i in 3..a_rows.len() {
        if a_rows[i][2] < p {
            continue;
        }
        let c = &r[i];
        if c.is_empty() {
            continue;
        }
        let (h, v) = c[c.len() - 1].clone();
        if wy::degree(&h) == 0 {
            continue;
        }
        if c[0].1 != v {
            continue;
        }
        if wy::degree(&h) != 1 || !c.iter().all(|(_, t)| *t == v) {
            return Err("abnormal primary column".to_string());
        }
        let mut j = i + 1;
        let mut parts_v: Vec<(usize, usize)> = Vec::new();
        while j < y.len() {
            let old = &r[j];
            let cond = !old.is_empty()
                && a_rows[j].get(i) == Some(&l)
                && old[0].1 == i
                && old[old.len() - 1] == (h.clone(), v);
            if !cond {
                break;
            }
            let k = stop_y(y, j + 1, &y[j]);
            parts_v.push((j, k));
            j = k;
        }
        stop.insert(i, j);
        raw.insert(i, parts_v.clone());
        let next_ge_b = i + 1 < y.len()
            && a_rows[i + 1].get(i).map(|x| *x >= b).unwrap_or(false);
        if next_ge_b {
            plus.insert(i);
            stop.insert(i, i + 1);
        } else if !parts_v.is_empty() {
            let (f, e) = parts_v[0];
            if e > f + 1
                && a_rows[f + 1]
                    .get(v)
                    .map(|x| *x >= b)
                    .unwrap_or(false)
            {
                let atom = e == f + 2
                    && a_rows[f + 1].get(2) == Some(&b)
                    && a_rows[f + 1].get(v) == Some(&b);
                if !atom {
                    plus.insert(i);
                    stop.insert(i, i + 1);
                } else if parts_v.len() > 1 {
                    plus.insert(i);
                    let extra = if parts_v[1].1 == e + 1 { 1 } else { 0 };
                    stop.insert(i, e + extra);
                }
            }
        }
        owner.insert(i, v);
    }
    let mut length = vec![1usize; a_rows.len()];
    if a_rows.len() >= 3 {
        for i in (3..=a_rows.len() - 2).rev() {
            if a_rows[i][2] < p {
                continue;
            }
            let h = wy::peak(&a_rows[i]);
            if wy::degree(&h) == 1 {
                let root = wy::root(&h) as usize;
                if a_rows[i + 1][root] == h {
                    let ext = wy::extend(&h, i as i64, 0).map_err(|e| e.to_string())?;
                    if a_rows[i + 1][i] == ext {
                        length[i] = 1 + length[i + 1];
                    }
                }
            }
        }
    }
    let mut active: HashMap<usize, usize> = HashMap::new();
    for i in 3..a_rows.len() {
        if a_rows[i][2] < p {
            continue;
        }
        if stop.contains_key(&i) {
            active.insert(owner[&i], i);
        }
        let mut c = r[i].clone();
        let primary = stop.contains_key(&i);
        if primary {
            c.pop();
        }
        let mut slots: Vec<(usize, Option<usize>)> = Vec::new();
        for (j, (h, v)) in c.iter().enumerate() {
            let q = wy::root(h);
            let mut fee: Option<usize> = None;
            let z = if q >= 0 {
                active.get(&(q as usize)).copied()
            } else {
                None
            };
            if wy::degree(h) == 0 {
                if let Some(z) = z {
                    if i == z || !a_rows[i][z].is_empty() {
                        let cond = i == z
                            || j + 1 < c.len()
                            || primary
                            || (i + 1 < a_rows.len() && !a_rows[i + 1][z].is_empty());
                        if cond {
                            fee = Some(z);
                        } else if i + 1 < a_rows.len()
                            && owner.get(&(i + 1)).copied() == Some(q as usize)
                        {
                            fee = Some(i + 1);
                            let u = *stop
                                .get(&(i + 1))
                                .ok_or_else(|| "missing stop for next row".to_string())?;
                            let empty_next = u == y.len()
                                || a_rows[u].get(i + 1).map(|x| x.is_empty()).unwrap_or(true);
                            if empty_next && !plus.contains(&(i + 1)) {
                                omit.insert(i + 1);
                            }
                        }
                    }
                }
            }
            slots.push((*v, fee));
        }
        if !primary && !c.is_empty() && wy::degree(&c[c.len() - 1].0) != 0 {
            let last = slots.last().cloned().unwrap();
            let add = length[i] - 1;
            for _ in 0..add {
                slots.push(last.clone());
            }
        }
        levels.insert(i, slots);
    }
    Ok(ReadTable {
        rows: a_rows,
        levels,
        omit,
        stop,
        cost,
        raw,
        plus,
        owner,
        length,
    })
}

fn ypacket(
    y: &[Big],
    a: &mut ReadTable,
    i0: usize,
    end: usize,
    m: &Big,
    s_path: &[usize],
) -> Result<Packet, String> {
    let mut out: Vec<Tree> = Vec::new();
    let mut i = i0;
    while i < end {
        if a.omit.contains(&i) {
            i = *a
                .stop
                .get(&i)
                .ok_or_else(|| "missing stop in omit".to_string())?;
            continue;
        }
        if y[i] == m.add_u64(1) {
            let mut w = vec![m.clone()];
            w.extend_from_slice(&y[i..end]);
            let (_, v) = gy::unweak(&w)?;
            return Ok(Packet {
                kids: out,
                v: mk_v(BV::Y(v)),
            });
        }
        let j = stop_y(y, i + 1, &y[i]);
        out.push(ychild(y, a, i, j, s_path)?);
        i = j;
    }
    Ok(Packet {
        kids: out,
        v: None,
    })
}

fn ychild(
    y: &[Big],
    a: &mut ReadTable,
    i: usize,
    end: usize,
    s_path: &[usize],
) -> Result<Tree, String> {
    let c = a.rows[i].clone();
    let b = b_addr();
    let p = p_addr();
    let l = l_addr();
    let mut j = 0usize;
    let mut found = false;
    for (k, x) in s_path.iter().enumerate() {
        if c.get(*x).map(|z| *z >= b).unwrap_or(false) {
            j = k;
            found = true;
        }
    }
    if !found {
        return Err("empty path match in ychild".to_string());
    }
    let t = s_path[..=j].to_vec();
    if c[2] >= p {
        let mut levels: Vec<(usize, Packet)> = Vec::new();
        let lv = a.levels[&i][2..].to_vec();
        for (q, flag) in lv {
            let r = t
                .iter()
                .position(|x| *x == q)
                .ok_or_else(|| "level row not in path".to_string())?;
            let mut mark: Vec<Packet> = vec![empty_packet()];
            if let Some(flag) = flag {
                let root = *a
                    .owner
                    .get(&flag)
                    .ok_or_else(|| "missing owner".to_string())?;
                let pos = t
                    .iter()
                    .position(|x| *x == root)
                    .ok_or_else(|| "owner not in path".to_string())?;
                let cut = t[..=pos].to_vec();
                if !a.cost.contains_key(&flag) {
                    if a.plus.contains(&flag) {
                        let h = highest(cut.len())?;
                        a.cost.insert(flag, vec![h, empty_packet()]);
                    } else {
                        let raw = a.raw.get(&flag).cloned().unwrap_or_default();
                        let mut z = Vec::new();
                        for (d, bb) in raw {
                            z.push(ypacket(y, a, d + 1, bb, &y[d], &cut)?);
                        }
                        let chv = charge(&z, cut.len())?;
                        a.cost.insert(flag, chv);
                    }
                }
                mark = a.cost[&flag][..1].to_vec();
                if flag == i && a.cost[&flag].len() > 1 {
                    for _ in 0..a.length[i] {
                        mark.push(empty_packet());
                    }
                }
                while !levels.is_empty()
                    && levels[levels.len() - 1].0 == r
                    && packets(false, &levels[levels.len() - 1].1, &mark[0])? < 0
                {
                    levels.pop();
                }
            }
            for m in mark {
                levels.push((r, m));
            }
        }
        let r = levels;
        let own = sat(j);
        let stop_i = *a.stop.get(&i).unwrap_or(&(i + 1));
        let mut sp = t.clone();
        sp.push(i);
        let w = ypacket(y, a, stop_i, end, &y[i], &sp)?;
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
    if c[2] != b {
        return Err("abnormal low child first column".to_string());
    }
    ydual(y, a, i, end, &t)
}

fn ydual(
    y: &[Big],
    a: &mut ReadTable,
    i: usize,
    end: usize,
    t: &[usize],
) -> Result<Tree, String> {
    let l = l_addr();
    let b = b_addr();
    let k = 2 * (t.len() as i64 - 1);
    let q = *t.last().unwrap();
    let mut j = i + 1;
    let mut raw: wy::Table = vec![Vec::new(), vec![l.clone()], vec![l.clone(), b.clone()]];
    let mut old: HashMap<i64, i64> = HashMap::new();
    old.insert(0, 0);
    old.insert(1, 1);
    old.insert(i as i64, 2);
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
                f.push(elevated::reindex(&z[*v], &old)?);
            }
            old.insert(j as i64, raw.len() as i64);
            raw.push(f);
            real.push(j);
            j += 1;
        } else {
            if z[q] != l {
                return Err("other strength in reserved region".to_string());
            }
            let e = end.min(stop_y(y, j, &y[u]));
            if e <= j {
                return Err("empty low sheet".to_string());
            }
            let w = ypacket(y, a, j, e, &y[u], &t[..t.len() - 1])?;
            let ov = *old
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
            yy::YItem::Weak(yy::WeakY {
                owner,
                name: w,
            }),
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

pub fn highest(n: usize) -> Result<Packet, String> {
    Ok(Packet {
        kids: vec![Tree {
            tip: Tip {
                k: 2 * (n as i64 - 1),
                core: TipCore::EvenY(vec![
                    yy::YItem::Num(1),
                    yy::YItem::Num(2),
                    yy::YItem::Num(4),
                ]),
            },
            low: Packet::default(),
        }],
        v: None,
    })
}

pub fn yread(h: &[Big]) -> Result<Vec<Tree>, String> {
    let mut y = vec![Big::from_u64(1), Big::from_u64(2)];
    y.extend_from_slice(h);
    let mut a = prepare(&y)?;
    let p = ypacket(&y, &mut a, 3, y.len(), &Big::from_u64(4), &[2])?;
    if p.v.is_some() || p.kids.iter().any(|t| t.tip.k != 1) {
        return Err("need empty root saturated column".to_string());
    }
    Ok(p.kids)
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
        let j = end.min(stop_b(t, i + 1, base + i as i64));
        a.push(bchild(t, base, i, j, s_path)?);
        i = j;
    }
    Ok(Packet {
        kids: a,
        v: None,
    })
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
            let sub = path[..=ui].to_vec();
            let bp = bpacket(
                &w[..],
                base + i as i64 + 1,
                0,
                w.len(),
                base + i as i64,
                &sub,
            )?;
            r.push((ui, bp));
        }
        let own = sat(j);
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

fn internal_b(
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
            let e = stop_b(f, a + 1, u);
            let w = bpacket(f, b, a, e, u, path_no_last)?;
            let parent = *idx
                .get(&u)
                .ok_or_else(|| "missing internal parent".to_string())?;
            out.push(tw::Item::Weak(tw::Weak { parent, name: w }));
            a = e;
        } else {
            let key = b + a as i64;
            idx.insert(key, n);
            let mut col: Vec<(i64, tw::Code<Packet>)> = Vec::new();
            for (p, h) in c {
                let parent = *idx
                    .get(p)
                    .ok_or_else(|| "missing column parent".to_string())?;
                let code = internal_b(&h[..], b + a as i64 + 1, &idx, path_no_last, q)?;
                col.push((parent, code));
            }
            out.push(tw::Item::Col(col));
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
    core.extend(internal_b(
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

pub fn bread(h: &BtForest) -> Result<Vec<Tree>, String> {
    let mut t = BtForest(vec![Vec::new()]);
    t.extend(copy_forest(
        &BtForest(h[1..].to_vec()),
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

pub fn unpack(bt: bool, h: &BV) -> Result<Vec<Tree>, String> {
    if bt {
        bread(h.bt())
    } else {
        yread(h.y())
    }
}

pub(crate) fn yprefix(rows: &wy::Table, u: usize) -> wy::Column {
    let l = l_addr();
    let mut out: wy::Column = rows[u]
        .iter()
        .map(|t| if !t.is_empty() { l.clone() } else { Vec::new() })
        .collect();
    out.push(l);
    for _ in 0..(rows.len() - u - 1) {
        out.push(Vec::new());
    }
    out
}

fn put_ykids(
    a: &mut WriteTable,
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
            let left = yprefix(&a.rows, u);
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

#[derive(Clone)]
pub struct WriteTable {
    pub rows: wy::Table,
    pub axes: HashMap<usize, Vec<wy::Addr>>,
    pub fees: HashMap<usize, Vec<Vec<Packet>>>,
    pub mu: HashMap<usize, usize>,
    pub primary: HashMap<usize, (usize, Vec<Packet>, usize)>,
    pub signal: HashMap<usize, (usize, Vec<Packet>, Vec<usize>)>,
}

fn put_y(a: &mut WriteTable, u: usize, s_path: &[usize], g: &Tree) -> Result<(), String> {
    let l = l_addr();
    let b = b_addr();
    let z = a.rows.len();
    let n = (g.tip.k / 2) as usize;
    if s_path.len() < n + 1 {
        return Err("insufficient secondary ancestors".to_string());
    }
    let path = s_path[..n + 1].to_vec();
    let mut c = yprefix(&a.rows, u);
    c[1] = b.clone();
    for r in &path {
        c[*r] = b.clone();
    }
    if g.tip.k % 2 != 0 {
        let (r, high) = match &g.tip.core {
            TipCore::Odd { r, high } => (r.clone(), high.clone()),
            _ => return Err("tip core side mismatch".to_string()),
        };
        let mut axes: Vec<wy::Addr> = vec![l.clone(), b.clone()];
        let mut fees: Vec<Vec<Packet>> = vec![
            vec![empty_packet()],
            vec![empty_packet()],
        ];
        let mut bill0: Vec<Packet> = vec![empty_packet(), empty_packet()];
        let mut i = 0usize;
        while i < r.len() {
            let start = i;
            let index = r[i].0;
            let q = path[index];
            let source = a
                .axes
                .get(&q)
                .cloned()
                .ok_or_else(|| "missing axes row".to_string())?;
            let spots = a
                .fees
                .get(&q)
                .cloned()
                .ok_or_else(|| "missing fees row".to_string())?;
            while i < r.len() && r[i].0 == index {
                i += 1;
            }
            let charges: Vec<Packet> = r[start..i].iter().map(|(_, v)| v.clone()).collect();
            let target = fee_add(&bill0, &charges)?;
            while bill0 != target {
                let depth = axes.len();
                let is_shared = q != u
                    && target.len() >= 2
                    && target[0] == highest(index + 1)?
                    && target[1..].iter().all(|p| *p == empty_packet());
                if depth > source.len() && !is_shared {
                    return Err("parent row jump".to_string());
                }
                let mut h = if depth < source.len() {
                    source[depth].clone()
                } else {
                    wy::extend(&wy::bottom(), q as i64, if depth > source.len() { 1 } else { 0 })
                        .map_err(|e| e.to_string())?
                };
                if let Some(&muq) = a.mu.get(&q) {
                    if depth == source.len() {
                        let tmp = wy::extend(&wy::bottom(), muq as i64, 1)
                            .map_err(|e| e.to_string())?;
                        h = wy::extend(&tmp, q as i64, 0).map_err(|e| e.to_string())?;
                    }
                }
                let mark: Vec<Packet> = if is_shared && depth > source.len() {
                    fee_minus(&bill0, &target)
                } else if is_shared && depth == source.len() {
                    vec![highest(index + 1)?]
                } else if depth < source.len()
                    && !fee_less(&target, &fee_add(&bill0, &spots[depth])?)?
                {
                    spots[depth].clone()
                } else {
                    fee_minus(&bill0, &target)
                };
                if mark.is_empty() {
                    return Err("empty deficit".to_string());
                }
                bill0 = fee_add(&bill0, &mark)?;
                c[q] = h.clone();
                axes.push(h.clone());
                fees.push(mark);
                let qcol = a.rows[q].clone();
                for (j, v) in qcol.iter().enumerate() {
                    if *v >= h {
                        c[j] = if h.len() == 3 && j == h[0][1] as usize {
                            wy::extend(&wy::bottom(), j as i64, 0)
                                .map_err(|e| e.to_string())?
                        } else {
                            h.clone()
                        };
                    }
                }
            }
        }
        a.axes.insert(z, axes.clone());
        a.fees.insert(z, fees.clone());
        let mut primary = false;
        if fees.last().unwrap() != &vec![empty_packet()]
            && wy::degree(axes.last().unwrap()) == 0
        {
            let root = wy::root(axes.last().unwrap());
            if root == u as i64 {
                c[u] = wy::extend(&wy::bottom(), u as i64, 1).map_err(|e| e.to_string())?;
                primary = true;
                let last_fee = fees.last().unwrap().clone();
                let mut nf = fees[..fees.len() - 1].to_vec();
                nf.push(vec![last_fee[0].clone()]);
                a.fees.insert(z, nf);
            } else {
                let pos = path
                    .iter()
                    .position(|x| *x == root as usize)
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
        if primary && fees.last().unwrap().len() > 1 {
            a.mu.insert(z, u);
        }
        if !primary && wy::degree(axes.last().unwrap()) == 1 {
            let rr = wy::root(axes.last().unwrap());
            a.mu.insert(z, rr as usize);
            axes.pop();
            fees.pop();
            a.axes.insert(z, axes.clone());
            a.fees.insert(z, fees.clone());
        }
        a.rows.push(c);
        if primary {
            if fees.last().unwrap().len() > 1 {
                let mut hidden: Vec<Packet> = Vec::new();
                if high.is_empty() {
                    let first = g.low.kids.first();
                    let more = match first {
                        Some(f) if f.tip == g.tip => f.low.clone(),
                        _ => empty_packet(),
                    };
                    let key = highest(path.len())?;
                    if packets(false, &more, &key)? <= 0 {
                        hidden.push(key);
                        if more == empty_packet() {
                            hidden.push(empty_packet());
                        }
                    }
                }
                for w in hidden {
                    let m = a.rows.len();
                    let mut row = a.rows[z].clone();
                    row.push(l.clone());
                    for _ in 0..(m - z - 1) {
                        row.push(Vec::new());
                    }
                    a.rows.push(row);
                    put_ykids(a, m, &path, &w)?;
                }
                a.primary
                    .insert(z, (u, fees.last().unwrap().clone(), a.rows.len()));
            } else {
                let last_fee = fees.last().unwrap().clone();
                private(a, z, u, last_fee, &path)?;
            }
        }
        for m in &high {
            let mut sp = path.clone();
            sp.push(z);
            put_y(a, z, &sp, m)?;
        }
    } else {
        a.rows.push(c);
        let short = match &g.tip.core {
            TipCore::EvenY(code) => code.clone(),
            _ => return Err("tip core side mismatch".to_string()),
        };
        let mut letters_big: Vec<Big> = Vec::new();
        for t in &short {
            if let yy::YItem::Num(v) = t {
                letters_big.push(Big::from_u64(*v as u64));
            }
        }
        let cols = wy::encode(&letters_big, false).map_err(|e| e.to_string())?;
        let mut names: HashMap<i64, i64> = HashMap::new();
        names.insert(0, 0);
        names.insert(1, 1);
        names.insert(2, z as i64);
        let mut actors: HashMap<i64, usize> = HashMap::new();
        actors.insert(4, z);
        let mut k = 3usize;
        for d in &short[3..] {
            match d {
                yy::YItem::Weak(w) => {
                    let target = *actors
                        .get(&w.owner)
                        .ok_or_else(|| "missing actor".to_string())?;
                    put_ykids(a, target, &path[..path.len() - 1], &w.name)?;
                }
                yy::YItem::Num(dv) => {
                    let mut col = a.rows[z].clone();
                    while col.len() < a.rows.len() {
                        col.push(Vec::new());
                    }
                    let ck = cols
                        .get(k)
                        .ok_or_else(|| "column index out of range".to_string())?;
                    for (j, t) in ck.iter().enumerate().skip(2) {
                        let nv = *names
                            .get(&(j as i64))
                            .ok_or_else(|| "name index missing".to_string())?;
                        col[nv as usize] = elevated::reindex(t, &names)?;
                    }
                    let newpos = a.rows.len();
                    actors.insert(*dv, newpos);
                    names.insert(k as i64, newpos as i64);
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
    a: &mut WriteTable,
    z: usize,
    q: usize,
    price: Vec<Packet>,
    early: &[usize],
) -> Result<(), String> {
    let l = l_addr();
    let ws = parts(&price, early.len())?;
    for w in ws {
        let m = a.rows.len();
        let mut row = a.rows[z].clone();
        row.push(l.clone());
        for _ in 0..(m - z - 1) {
            row.push(Vec::new());
        }
        a.rows.push(row);
        put_ykids(a, m, early, &w)?;
    }
    a.primary.insert(z, (q, price, a.rows.len()));
    Ok(())
}

#[derive(Clone)]
struct Future {
    val: Big,
    r: Option<usize>,
    d: Option<Vec<Packet>>,
    full: bool,
}

fn render(a: &WriteTable, start: usize, nextitem: Option<Future>) -> Result<Vec<Big>, String> {
    let y = wy::decode(&a.rows, true).map_err(|e| e.to_string())?;
    let mut yp = y.clone();
    yp.push(Big::one());
    let (_, prof) = wy::packed(&yp, false).map_err(|e| e.to_string())?;
    let mut out: Vec<Big> = Vec::new();
    for j in start..y.len() {
        out.push(y[j].clone());
        if !a.signal.contains_key(&j) {
            continue;
        }
        let (q, c, early) = a.signal[&j].clone();
        let h = wy::extend(&wy::bottom(), q as i64, 1).map_err(|e| e.to_string())?;
        let mass = prof[q].mass(&h).map_err(|e| e.to_string())?;
        let marker = y[q].add(&mass);
        let mut future = nextitem.clone();
        if j + 1 < y.len() {
            if let Some((r, d, k)) = a.primary.get(&(j + 1)).cloned() {
                let full = d.len() > 1
                    || (k < y.len()
                        && !a.rows[k].get(j + 1).map(|x| x.is_empty()).unwrap_or(true));
                future = Some(Future {
                    val: y[j + 1].clone(),
                    r: Some(r),
                    d: Some(d[..1.min(d.len())].to_vec()),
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
        if let Some(f) = &future {
            if f.val > marker
                || (f.val == marker
                    && f.r == Some(q)
                    && f.d.as_deref() == Some(c.as_slice())
                    && f.full)
            {
                continue;
            }
        }
        let mut b = WriteTable {
            rows: a.rows[..=j].to_vec(),
            axes: a.axes.clone(),
            fees: a.fees.clone(),
            mu: a
                .mu
                .iter()
                .filter(|(q, _)| **q <= j)
                .map(|(q, v)| (*q, *v))
                .collect(),
            primary: HashMap::new(),
            signal: HashMap::new(),
        };
        let mut row = a.rows[q].clone();
        row.push(wy::extend(&wy::bottom(), q as i64, 1).map_err(|e| e.to_string())?);
        for _ in 0..(j - q) {
            row.push(Vec::new());
        }
        b.rows.push(row);
        private(&mut b, j + 1, q, c.clone(), &early)?;
        out.extend(render(&b, j + 1, future)?);
    }
    Ok(out)
}

pub fn ywrite(gs: &[Tree]) -> Result<Vec<Big>, String> {
    let l = l_addr();
    let b = b_addr();
    let rows = wy::encode(
        &[Big::from_u64(1), Big::from_u64(2), Big::from_u64(4)],
        false,
    )
    .map_err(|e| e.to_string())?;
    let mut axes: HashMap<usize, Vec<wy::Addr>> = HashMap::new();
    axes.insert(2, vec![l, b]);
    let mut fees: HashMap<usize, Vec<Vec<Packet>>> = HashMap::new();
    fees.insert(
        2,
        vec![vec![empty_packet()], vec![empty_packet()]],
    );
    let mut a = WriteTable {
        rows,
        axes,
        fees,
        mu: HashMap::new(),
        primary: HashMap::new(),
        signal: HashMap::new(),
    };
    for g in gs {
        put_y(&mut a, 2, &[2], g)?;
    }
    render(&a, 2, None)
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

fn inner_b(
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
                    let sub = inner_b(h, org + a.len() as i64 + 1, &stack, t_no_last)?;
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
        for (j, mark) in r {
            let p = t[j];
            if mark != empty_packet() {
                let mut h: Vec<BtCol> = Vec::new();
                put_bkids(&mut h, z + 1, z, &t[..=j], &mark)?;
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
        for m in high {
            let mut sp = t.clone();
            sp.push(z);
            put_b(out, base, z, &sp, &m)?;
        }
    } else {
        out.push(sf::bare(&[u, *t.last().unwrap()]));
        let code = match &g.tip.core {
            TipCore::EvenBt(c) => c.clone(),
            _ => return Err("tip core side mismatch".to_string()),
        };
        let stack0 = [*t.last().unwrap(), z];
        let sub = inner_b(&code[2..], z + 1, &stack0, &t[..t.len() - 1])?;
        out.extend(sub);
    }
    put_bkids(out, base, z, &t, &g.low)?;
    Ok(())
}

pub fn bwrite(gs: &[Tree]) -> Result<BtForest, String> {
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

pub fn build(bt: bool, gs: &[Tree]) -> Result<BV, String> {
    if bt {
        Ok(BV::Bt(bwrite(gs)?))
    } else {
        Ok(BV::Y(ywrite(gs)?))
    }
}

pub fn packets(bt: bool, p: &Packet, q: &Packet) -> Result<i64, String> {
    if p == q {
        return Ok(0);
    }
    let d = lex_with(&p.kids, &q.kids, |x, y| trees(bt, x, y))?;
    if d != 0 {
        return Ok(d);
    }
    Ok(cmp_opt(&p.v, &q.v))
}

pub fn trees(bt: bool, x: &Tree, y: &Tree) -> Result<i64, String> {
    let d = tips(bt, &x.tip, &y.tip)?;
    if d != 0 {
        return Ok(d);
    }
    packets(bt, &x.low, &y.low)
}

fn sort_packets(bt: bool, v: &mut Vec<Packet>) -> Result<(), String> {
    for i in 1..v.len() {
        let mut j = i;
        while j > 0 {
            let d = packets(bt, &v[j - 1], &v[j])?;
            if d > 0 {
                v.swap(j - 1, j);
                j -= 1;
            } else {
                break;
            }
        }
    }
    Ok(())
}

fn sort_tips(bt: bool, v: &mut Vec<Tip>) -> Result<(), String> {
    for i in 1..v.len() {
        let mut j = i;
        while j > 0 {
            let d = tips(bt, &v[j - 1], &v[j])?;
            if d > 0 {
                v.swap(j - 1, j);
                j -= 1;
            } else {
                break;
            }
        }
    }
    Ok(())
}

fn ordered_packets(bt: bool, vals: Vec<Packet>) -> Result<Vec<Packet>, String> {
    let mut out: Vec<Packet> = Vec::new();
    for v in vals {
        if !out.contains(&v) {
            out.push(v);
        }
    }
    sort_packets(bt, &mut out)?;
    Ok(out)
}

fn ordered_tips(bt: bool, vals: Vec<Tip>) -> Result<Vec<Tip>, String> {
    let mut out: Vec<Tip> = Vec::new();
    for v in vals {
        if !out.contains(&v) {
            out.push(v);
        }
    }
    sort_tips(bt, &mut out)?;
    Ok(out)
}

pub fn tips(bt: bool, x: &Tip, y: &Tip) -> Result<i64, String> {
    if x == y {
        return Ok(0);
    }
    if x.k != y.k {
        return Ok(cmp_ord(&x.k, &y.k));
    }
    if x.k % 2 != 0 {
        let (a, p) = match &x.core {
            TipCore::Odd { r, high } => (r, high),
            _ => return Err("tip core side mismatch".to_string()),
        };
        let (b, q) = match &y.core {
            TipCore::Odd { r, high } => (r, high),
            _ => return Err("tip core side mismatch".to_string()),
        };
        let d = lex_with(a, b, |c, d| {
            let t = cmp_ord(&c.0, &d.0);
            if t != 0 {
                Ok(t)
            } else {
                packets(bt, &c.1, &d.1)
            }
        })?;
        if d != 0 {
            return Ok(d);
        }
        return lex_with(p, q, |r, t| trees(bt, r, t));
    }
    if bt {
        let (xc, yc) = match (&x.core, &y.core) {
            (TipCore::EvenBt(a), TipCore::EvenBt(b)) => (a, b),
            _ => return Err("tip core side mismatch".to_string()),
        };
        let mut vals: Vec<Packet> = tw::names(xc);
        vals.extend(tw::names(yc));
        let zones = ordered_packets(bt, vals)?;
        let mut tags: HashMap<Packet, BtForest> = HashMap::new();
        for (j, w) in zones.iter().enumerate() {
            tags.insert(w.clone(), BtForest(vec![Vec::new(); j + 1]));
        }
        let rx = tw::relabel(xc, &tags);
        let tx = tw::build(&rx, None, &[], 0)?;
        let ry = tw::relabel(yc, &tags);
        let ty = tw::build(&ry, None, &[], 0)?;
        Ok(cmp_ord(&tx, &ty))
    } else {
        let (xc, yc) = match (&x.core, &y.core) {
            (TipCore::EvenY(a), TipCore::EvenY(b)) => (a, b),
            _ => return Err("tip core side mismatch".to_string()),
        };
        let mut vals: Vec<Packet> = yy::names(xc);
        vals.extend(yy::names(yc));
        let zones = ordered_packets(bt, vals)?;
        let mut tags: HashMap<Packet, Vec<Big>> = HashMap::new();
        for (j, w) in zones.iter().enumerate() {
            tags.insert(w.clone(), vec![Big::one(); j + 1]);
        }
        let rx = yy::relabel(xc, &tags);
        let tx = yy::build(&rx, None)?;
        let ry = yy::relabel(yc, &tags);
        let ty = yy::build(&ry, None)?;
        Ok(cmp_ord(&tx, &ty))
    }
}

fn collect_heads(w: &Packet, out: &mut Vec<Tip>) {
    for g in &w.kids {
        out.push(g.tip.clone());
        collect_heads(&g.low, out);
    }
}

pub fn pack(bt: bool, tip: &Tip, m: i64) -> Result<(BV, Vec<Tip>), String> {
    let code_names: Vec<Packet> = if bt {
        match &tip.core {
            TipCore::EvenBt(c) => tw::names(c),
            _ => return Err("tip core side mismatch".to_string()),
        }
    } else {
        match &tip.core {
            TipCore::EvenY(c) => yy::names(c),
            _ => return Err("tip core side mismatch".to_string()),
        }
    };
    let mut raw_atoms: Vec<Tip> = Vec::new();
    for w in &code_names {
        collect_heads(w, &mut raw_atoms);
    }
    let atoms = ordered_tips(bt, raw_atoms)?;
    let mut labels: HashMap<Tip, i64> = HashMap::new();
    for (i, u) in atoms.iter().enumerate() {
        labels.insert(u.clone(), m + i as i64);
    }
    let val = |v: &BV| -> Result<Cnf, String> {
        let u = ep::cnf(v, bt)?;
        let mut map: HashMap<BV, i64> = HashMap::new();
        for x in ep::leaves_bv(&u)? {
            map.insert(x.clone(), s::index(bt, &x)?);
        }
        Ok(ep::rename_cnf(&u, &map))
    };
    fn child(
        bt: bool,
        t: &Tree,
        labels: &HashMap<Tip, i64>,
        val: &dyn Fn(&BV) -> Result<Cnf, String>,
    ) -> Result<Cnf, String> {
        let mut kids = Vec::new();
        for k in &t.low.kids {
            kids.push(child(bt, k, labels, val)?);
        }
        let head = *labels
            .get(&t.tip)
            .ok_or_else(|| "missing tip label".to_string())?;
        let tail = val(&v_or(&t.low.v, bt))?;
        Ok(ch::step(NameVal::Int(head), kids, ch::parts(&tail)))
    }
    fn weight(
        bt: bool,
        w: &Packet,
        labels: &HashMap<Tip, i64>,
        val: &dyn Fn(&BV) -> Result<Cnf, String>,
    ) -> Result<BV, String> {
        let mut seq: Vec<Cnf> = Vec::new();
        for t in &w.kids {
            seq.push(child(bt, t, labels, val)?);
        }
        let vv = val(&v_or(&w.v, bt))?;
        seq.extend(ch::parts(&vv));
        let z = ch::number(seq);
        let mut map: HashMap<NameVal, BV> = HashMap::new();
        for x in ep::leaves(&z) {
            if let NameVal::Int(i) = x {
                map.insert(NameVal::Int(i), s::epsilon(bt, i)?);
            }
        }
        ep::restore_cnf(&z, bt, Some(&map))
    }
    let mut unique_names: Vec<Packet> = Vec::new();
    for w in &code_names {
        if !unique_names.contains(w) {
            unique_names.push(w.clone());
        }
    }
    if bt {
        let code = match &tip.core {
            TipCore::EvenBt(c) => c,
            _ => return Err("tip core side mismatch".to_string()),
        };
        let mut tab: HashMap<Packet, BtForest> = HashMap::new();
        for w in &unique_names {
            tab.insert(w.clone(), weight(bt, w, &labels, &val)?.into_bt());
        }
        let rel = tw::relabel(code, &tab);
        let t = tw::build(&rel, None, &[], 0)?;
        Ok((BV::Bt(BtForest(t[1..].to_vec())), atoms))
    } else {
        let code = match &tip.core {
            TipCore::EvenY(c) => c,
            _ => return Err("tip core side mismatch".to_string()),
        };
        let mut tab: HashMap<Packet, Vec<Big>> = HashMap::new();
        for w in &unique_names {
            tab.insert(w.clone(), weight(bt, w, &labels, &val)?.into_y());
        }
        let rel = yy::relabel(code, &tab);
        let t = yy::build(&rel, None)?;
        Ok((BV::Y(t[2..].to_vec()), atoms))
    }
}

fn cnf_top(v: &Cnf) -> i64 {
    let mut top = -1i64;
    for x in ep::leaves(v) {
        if let NameVal::Int(i) = x {
            if i > top {
                top = i;
            }
        }
    }
    top
}

fn unroll_packet(
    x: &Cnf,
    bt: bool,
    atoms: &[Tip],
    m: i64,
) -> Result<Packet, String> {
    let z = ch::parts(x);
    let mut i = 0usize;
    let mut out: Vec<Tree> = Vec::new();
    while i < z.len() && cnf_top(&z[i]) >= m {
        let v = cnf_top(&z[i]);
        let mut a = ch::parts(&z[i]);
        if !a.is_empty() && a[0] == Cnf::atom_int(v) {
            a.remove(0);
        }
        let low = unroll_packet(&ch::number(a), bt, atoms, m)?;
        let atom = atoms
            .get((v - m) as usize)
            .cloned()
            .ok_or_else(|| "atom index out of range".to_string())?;
        out.push(Tree { tip: atom, low });
        i += 1;
    }
    let b = ch::number(z[i..].to_vec());
    let mut map: HashMap<NameVal, BV> = HashMap::new();
    for x in ep::leaves(&b) {
        if let NameVal::Int(j) = x {
            map.insert(NameVal::Int(j), s::epsilon(bt, j)?);
        }
    }
    let v = ep::restore_cnf(&b, bt, Some(&map))?;
    Ok(Packet {
        kids: out,
        v: mk_v(v),
    })
}

fn unroll_read(w: &BV, bt: bool, atoms: &[Tip], m: i64) -> Result<Packet, String> {
    let y = ep::cnf(w, bt)?;
    let mut map: HashMap<BV, i64> = HashMap::new();
    for x in ep::leaves_bv(&y)? {
        map.insert(x.clone(), s::index(bt, &x)?);
    }
    let ren = ep::rename_cnf(&y, &map);
    unroll_packet(&ren, bt, atoms, m)
}

pub fn unroll(
    bt: bool,
    d: &BV,
    k: i64,
    atoms: &[Tip],
    m: i64,
) -> Result<Tip, String> {
    match s::raw(bt, d)? {
        s::RawCode::Bt(code) => {
            let mut names: Vec<BtForest> = Vec::new();
            for v in tw::names(&code) {
                if !names.contains(&v) {
                    names.push(v);
                }
            }
            let mut mapping: HashMap<BtForest, Packet> = HashMap::new();
            for v in names {
                let p = unroll_read(&BV::Bt(v.clone()), bt, atoms, m)?;
                mapping.insert(v, p);
            }
            Ok(Tip {
                k,
                core: TipCore::EvenBt(tw::relabel(&code, &mapping)),
            })
        }
        s::RawCode::Y(code) => {
            let mut names: Vec<Vec<Big>> = Vec::new();
            for v in yy::names(&code) {
                if !names.contains(&v) {
                    names.push(v);
                }
            }
            let mut mapping: HashMap<Vec<Big>, Packet> = HashMap::new();
            for v in names {
                let p = unroll_read(&BV::Y(v.clone()), bt, atoms, m)?;
                mapping.insert(v, p);
            }
            Ok(Tip {
                k,
                core: TipCore::EvenY(yy::relabel(&code, &mapping)),
            })
        }
    }
}

pub struct Front {
    pub tr: s::Translator,
    pub bt: bool,
    pub check: bool,
}

impl Front {
    pub fn new(bt: bool, check: bool) -> Self {
        Front {
            tr: s::Translator::new(bt, check),
            bt,
            check,
        }
    }

    fn map_packet_v(&self, v: &Option<BV>) -> Result<Option<BV>, String> {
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
        let v = self.map_packet_v(&g.low.v)?;
        Ok(Tree {
            tip: self.tip(&g.tip, m)?,
            low: Packet { kids, v },
        })
    }

    pub fn tip(&self, t: &Tip, m: i64) -> Result<Tip, String> {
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
                let pv = self.map_packet_v(&v.v)?;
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
        let (d, a) = pack(bt, t, m)?;
        if self.check {
            dc::least(bt, &d)?;
            if dc::tree(bt, &d)?.head != d {
                return Err("compressed form is not a real head".to_string());
            }
            if unroll(bt, &d, t.k, &a, m)? != *t {
                return Err("compression mismatch".to_string());
            }
        }
        let mut b = Vec::new();
        for q in &a {
            b.push(self.tip(q, m)?);
        }
        let z = self.head(&d)?;
        let r = unroll(!bt, &z, t.k, &b, m)?;
        if self.check {
            let (d2, a2) = pack(!bt, &r, m)?;
            if d2 != z || a2 != b {
                return Err("recompression mismatch".to_string());
            }
        }
        Ok(r)
    }

    pub fn resolve(&self, bt: bool, h: &BV) -> Result<BV, String> {
        if *h == border(bt) {
            return Ok(border(!bt));
        }
        if *h < op::border(bt) {
            return op::translate(h, bt, None, true);
        }
        if *h > border(bt) {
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
            let hb = h.bt();
            let mut a = BtForest(vec![Vec::new()]);
            a.extend(copy_forest(
                &BtForest(hb[1..].to_vec()),
                1,
                -1,
                -1,
                &BtForest::new(),
            ));
            let expected = inflate(&a)?;
            if self.check && deflate(&expected)? != a {
                return Err("inflate/deflate cap failed".to_string());
            }
            let mut p = BtForest(vec![tg::head_col()]);
            p.extend(copy_forest(
                &BtForest(expected[1..].to_vec()),
                0,
                1,
                -1,
                &BtForest::new(),
            ));
            pure = BV::Bt(p);
        }
        let g = unpack(bt, &pure)?;
        if self.check && build(bt, &g)? != pure {
            return Err("secondary table cannot be restored".to_string());
        }
        let mut z = Vec::new();
        for t in &g {
            z.push(self.tree(t, m)?);
        }
        let mut r = build(!bt, &z)?;
        if self.check && unpack(!bt, &r)? != z {
            return Err("output secondary table cannot be restored".to_string());
        }
        if !bt {
            let rb = r.bt();
            let mut a = BtForest(vec![Vec::new()]);
            a.extend(copy_forest(
                &BtForest(rb[1..].to_vec()),
                1,
                -1,
                -1,
                &BtForest::new(),
            ));
            let expected = deflate(&a)?;
            if self.check && inflate(&expected)? != a {
                return Err("deflate/inflate cap failed".to_string());
            }
            let mut p = BtForest(vec![tg::head_col()]);
            p.extend(copy_forest(
                &BtForest(expected[1..].to_vec()),
                0,
                1,
                -1,
                &BtForest::new(),
            ));
            r = BV::Bt(p);
        }
        Ok(r)
    }

    pub fn head(&self, h: &BV) -> Result<BV, String> {
        if *h <= op::border(self.bt) {
            return op::translate(h, self.bt, None, self.check);
        }
        if *h > border(self.bt) {
            return Err("missing pair".to_string());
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

pub fn translate(
    z: &BV,
    bt: bool,
    change: Option<&dyn Fn(&BV) -> Result<BV, String>>,
    check: bool,
) -> Result<BV, String> {
    if *z > border(bt) {
        return Err("exceeds specified letter interval".to_string());
    }
    if check {
        dc::least(bt, z)?;
    }
    if *z <= op::border(bt) {
        return op::translate(z, bt, change, check);
    }
    let f = Front::new(bt, check);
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

pub fn _unused() { let _ = st::base_word; }
