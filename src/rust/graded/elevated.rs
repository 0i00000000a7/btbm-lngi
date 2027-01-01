//! Arbitrary double-bare letters inside a three-bare root; see elevated.md.

use super::bt::{copy_forest, BtCol, BtForest};
use super::double_code as dc;
use super::graft_y as gy;
use super::open_front as op;
use super::self_front as sf;
use super::strong as st;
use super::template_charge as ch;
use super::template_graft as tg;
use super::template_promote_y as py;
use super::template_self as s;
use super::template_support as ts;
use super::template_weak as tw;
use super::template_y_weak as yy;
use super::template_y_weak_epsilon as ep;
use super::template_y_weak_epsilon::{Cnf, NameVal};
use super::val::BV;
use super::wy;
use crate::Big;
use std::collections::HashMap;

pub fn g0() -> BtCol {
    sf::bare(&[0, 0, 0])
}

pub fn y1() -> Vec<Big> {
    let mut y = op::fy();
    y.push(Big::from_u64(14));
    y
}

pub fn b1() -> BtForest {
    let mut f = op::fb();
    f.push(sf::bare(&[3, 3, 1]));
    f
}

pub fn border(bt: bool) -> BV {
    if bt {
        BV::Bt(b1())
    } else {
        BV::Y(y1())
    }
}

fn l_addr() -> wy::Addr {
    wy::extend(&wy::bottom(), 0, 0).unwrap()
}

fn b_addr() -> wy::Addr {
    wy::extend(&wy::bottom(), 1, 0).unwrap()
}

#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct Zone {
    pub groups: Vec<Group>,
    pub kids: Vec<BV>,
    pub ordinary: Option<BV>,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Group {
    pub head: Head,
    pub zone: Zone,
}

impl Default for Group {
    fn default() -> Self {
        Group {
            head: Head::Bt(Vec::new()),
            zone: Zone::default(),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Head {
    Bt(tw::Code<Zone>),
    Y(yy::YCode<Zone>),
}

fn zone_nonempty(z: &Zone) -> bool {
    !z.groups.is_empty() || !z.kids.is_empty() || z.ordinary.is_some()
}

fn mk_ord(v: BV) -> Option<BV> {
    if v.is_empty() {
        None
    } else {
        Some(v)
    }
}

fn ord_bv(o: &Option<BV>, bt: bool) -> BV {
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

fn lookup(stack: &[Option<i64>], p: i64) -> Result<i64, String> {
    if p < 1 || p as usize >= stack.len() || stack[p as usize].is_none() {
        return Err("crossed a sheet or used old root".to_string());
    }
    Ok(stack[p as usize].unwrap())
}

fn bzone(f: &[BtCol], i0: usize, x: i64, base: i64) -> Result<(usize, Zone), String> {
    let mut j = i0;
    while j < f.len() && !f[j].is_empty() && f[j][0].0 >= x {
        j += 1;
    }
    let low = sf::bare(&[x]);
    let mut a: Vec<Group> = Vec::new();
    let mut b: Vec<BV> = Vec::new();
    let mut i = i0;
    while i < j && (f[i] == sf::bare(&[x, 0]) || f[i] == sf::bare(&[x, 0, 0])) {
        let mut k = i + 1;
        while k < j && !f[k].is_empty() && f[k][0].0 > x {
            k += 1;
        }
        let r = base + i as i64;
        let mut v = BtForest(vec![vec![(0, BtForest::new()); f[i].len()]]);
        v.extend(ts::move_block(&BtForest(f[i + 1..k].to_vec()), r, 1));
        if f[i].len() == 3 {
            if !b.is_empty() {
                return Err("three-bare after double-bare".to_string());
            }
            a.push(take_b(&v)?);
        } else {
            b.push(BV::Bt(v));
        }
        i = k;
    }
    if i < j && f[i] != low {
        return Err("strong column after low segment".to_string());
    }
    let mut old_cols: Vec<BtCol> = Vec::new();
    for c in &f[i..j] {
        if *c == low {
            old_cols.push(Vec::new());
        } else {
            let moved = copy_forest(
                &BtForest(vec![c.clone()]),
                0,
                -(base + i as i64),
                -1,
                &BtForest::new(),
            );
            old_cols.push(moved[0].clone());
        }
    }
    Ok((
        j,
        Zone {
            groups: a,
            kids: b,
            ordinary: mk_ord(BV::Bt(BtForest(old_cols))),
        },
    ))
}

fn extract_b(
    f: &[BtCol],
    stack_in: &[Option<i64>],
    n_in: i64,
) -> Result<tw::Code<Zone>, String> {
    let mut i = 0usize;
    let mut out: tw::Code<Zone> = Vec::new();
    let mut stack = stack_in.to_vec();
    let mut n = n_in;
    while i < f.len() {
        let c = &f[i];
        if c.is_empty() {
            return Err("empty column in BT code".to_string());
        }
        let x = c[0].0;
        if *c == sf::bare(&[x]) || *c == sf::bare(&[x, 0]) || *c == sf::bare(&[x, 0, 0]) {
            let (j, w) = bzone(f, i, x, stack.len() as i64 - i as i64)?;
            let parent = lookup(&stack, x)?;
            out.push(tw::Item::Weak(tw::Weak { parent, name: w }));
            for _ in 0..(j - i) {
                stack.push(None);
            }
            i = j;
        } else {
            let mut ns = stack.clone();
            ns.push(Some(n));
            let mut col: Vec<(i64, tw::Code<Zone>)> = Vec::new();
            for (q, h) in c {
                let parent = lookup(&stack, *q)?;
                let code = extract_b(&h[..], &ns, n + 1)?;
                col.push((parent, code));
            }
            out.push(tw::Item::Col(col));
            stack.push(Some(n));
            n += 1;
            i += 1;
        }
    }
    Ok(out)
}

pub fn take_b(a: &BtForest) -> Result<Group, String> {
    if a.is_empty() || a[0] != g0() {
        return Err("must start with three-bare".to_string());
    }
    let mut g: tw::Code<Zone> = vec![tw::Item::Col(Vec::new())];
    g.extend(extract_b(&a[1..], &[None, Some(0)], 1)?);
    if let Some(tw::Item::Weak(w)) = g.last() {
        if w.parent == 0 {
            return Ok(Group {
                head: Head::Bt(g[..g.len() - 1].to_vec()),
                zone: w.name.clone(),
            });
        }
    }
    Ok(Group {
        head: Head::Bt(g),
        zone: Zone::default(),
    })
}

fn install_b(
    g: &tw::Code<Zone>,
    stack: &mut Vec<i64>,
    n: &mut i64,
) -> Result<BtForest, String> {
    let mut out = BtForest::new();
    for a in g {
        match a {
            tw::Item::Weak(w) => {
                let x = stack[w.parent as usize];
                let wzone = &w.name;
                let mut elems: Vec<BtForest> = Vec::new();
                for gr in &wzone.groups {
                    elems.push(give_b(gr)?);
                }
                for k in &wzone.kids {
                    elems.push(k.bt().clone());
                }
                for e in elems {
                    let mut col = sf::bare(&[x]);
                    col.extend(e[0][1..].iter().cloned());
                    out.push(col);
                    let moved = ts::move_block(&BtForest(e[1..].to_vec()), 1, *n);
                    out.extend(moved.iter().cloned());
                    *n += e.len() as i64;
                }
                if let Some(ord) = &wzone.ordinary {
                    for c in ord.bt() {
                        if c.is_empty() {
                            out.push(sf::bare(&[x]));
                        } else {
                            let moved = copy_forest(
                                &BtForest(vec![c.clone()]),
                                0,
                                *n,
                                -1,
                                &BtForest::new(),
                            );
                            out.push(moved[0].clone());
                        }
                    }
                    *n += ord.bt().len() as i64;
                }
            }
            tw::Item::Col(col) => {
                let mut outcol: Vec<(i64, BtForest)> = Vec::new();
                for (p, h) in col {
                    let mut ns = stack.clone();
                    ns.push(*n);
                    let mut cn = *n + 1;
                    let hc = install_b(h, &mut ns, &mut cn)?;
                    outcol.push((stack[*p as usize], hc));
                }
                out.push(outcol);
                stack.push(*n);
                *n += 1;
            }
        }
    }
    Ok(out)
}

pub fn give_b(g: &Group) -> Result<BtForest, String> {
    let code = match &g.head {
        Head::Bt(c) => c,
        _ => return Err("side mismatch".to_string()),
    };
    let mut u: tw::Code<Zone> = code[1..].to_vec();
    if zone_nonempty(&g.zone) {
        u.push(tw::Item::Weak(tw::Weak {
            parent: 0,
            name: g.zone.clone(),
        }));
    }
    let mut stack = vec![1i64];
    let mut n = 2i64;
    let cols = install_b(&u, &mut stack, &mut n)?;
    let mut out = BtForest(vec![g0()]);
    out.extend(cols);
    Ok(out)
}

fn stop_big(d: &[Big], mut j: usize, v: &Big) -> usize {
    while j < d.len() && d[j] > *v {
        j += 1;
    }
    j
}

fn yzone(d: &[Big], i0: usize, m: &Big) -> Result<(usize, Zone), String> {
    let mut gs: Vec<Group> = Vec::new();
    let mut es: Vec<BV> = Vec::new();
    let mut i = i0;
    let m4 = m.add_u64(4);
    while i < d.len() && d[i] == m4 {
        let j = stop_big(d, i + 1, &m4);
        let sub: Vec<Big> = d[i..j].iter().map(|x| x.sub(m).add_u64(4)).collect();
        gs.push(take_y(&sub)?);
        i = j;
    }
    let m3 = m.add_u64(3);
    while i < d.len() && d[i] == m3 {
        let j = stop_big(d, i + 1, &m3);
        let sub: Vec<Big> = d[i..j].iter().map(|x| x.sub(m).add_u64(4)).collect();
        es.push(BV::Y(py::lower(&sub)?));
        i = j;
    }
    let j = stop_big(d, i, m);
    let ord = if j > i {
        let mut w = vec![m.clone()];
        w.extend_from_slice(&d[i..j]);
        let (_, v) = gy::unweak(&w)?;
        BV::Y(v)
    } else {
        BV::Y(Vec::new())
    };
    Ok((
        j,
        Zone {
            groups: gs,
            kids: es,
            ordinary: mk_ord(ord),
        },
    ))
}

pub(crate) fn reindex(h: &wy::Addr, t: &HashMap<i64, i64>) -> Result<wy::Addr, String> {
    if h.is_empty() {
        return Ok(Vec::new());
    }
    let mut out: wy::Addr = Vec::new();
    for (p, d) in wy::pairs(h) {
        let np = *t.get(&p).ok_or_else(|| "missing old index".to_string())?;
        out.push([0, np, d]);
    }
    out.push(wy::END);
    Ok(out)
}

pub fn take_y(d: &[Big]) -> Result<Group, String> {
    if d.is_empty() || d[0] != Big::from_u64(8) {
        return Err("must start with 8".to_string());
    }
    let l = l_addr();
    let b = b_addr();
    let mut w = vec![Big::from_u64(1), Big::from_u64(2), Big::from_u64(4)];
    w.extend_from_slice(d);
    let a = wy::encode(&w, false).map_err(|e| e.to_string())?;
    let mut short: Vec<wy::Column> = vec![Vec::new(), vec![l.clone()]];
    let mut old: HashMap<i64, i64> = HashMap::new();
    old.insert(0, 0);
    old.insert(1, 1);
    let mut retained: Vec<usize> = vec![3];
    let mut stk: Vec<usize> = vec![0];
    let mut marks: Vec<(usize, usize, Zone)> = Vec::new();
    let mut i = 1usize;
    while i < d.len() {
        while !stk.is_empty() && d[*stk.last().unwrap()] >= d[i] {
            stk.pop();
        }
        if stk.is_empty() {
            return Err("empty stack in take_y".to_string());
        }
        let m = d[*stk.last().unwrap()].clone();
        let diff = d[i].sub(&m);
        if diff == Big::from_u64(1) || diff == Big::from_u64(3) || diff == Big::from_u64(4) {
            let (j, z) = yzone(d, i, &m)?;
            let pos = retained
                .iter()
                .position(|x| *x == *stk.last().unwrap() + 3)
                .ok_or_else(|| "retained index missing".to_string())?;
            marks.push((short.len(), pos + 1, z));
            i = j;
        } else {
            let ci = i + 3;
            if ci >= a.len() {
                return Err("table column out of range".to_string());
            }
            let c = &a[ci];
            if c.len() < 3 || c[1] != b || c[2] != b {
                return Err("need two secondary rows".to_string());
            }
            let mut v: wy::Column = vec![l.clone()];
            for k in &retained {
                v.push(reindex(&c[*k], &old)?);
            }
            old.insert(ci as i64, short.len() as i64);
            short.push(v);
            retained.push(ci);
            stk.push(i);
            i += 1;
        }
    }
    let lab_word = wy::decode(&short, true).map_err(|e| e.to_string())?;
    let mut lab: Vec<i64> = Vec::new();
    for x in &lab_word {
        lab.push(x.to_i64().ok_or_else(|| "lab value out of range".to_string())?);
    }
    let mut g: yy::YCode<Zone> = lab.iter().map(|x| yy::YItem::Num(*x)).collect();
    for (j, u, z) in marks.into_iter().rev() {
        let owner = *lab
            .get(u)
            .ok_or_else(|| "label index out of range".to_string())?;
        g.insert(
            j,
            yy::YItem::Weak(yy::WeakY {
                owner,
                name: z,
            }),
        );
    }
    if let Some(yy::YItem::Weak(w)) = g.last() {
        if w.owner == 2 {
            return Ok(Group {
                head: Head::Y(g[..g.len() - 1].to_vec()),
                zone: w.name.clone(),
            });
        }
    }
    Ok(Group {
        head: Head::Y(g),
        zone: Zone::default(),
    })
}

pub fn give_y(g: &Group) -> Result<Vec<Big>, String> {
    let head = match &g.head {
        Head::Y(h) => h,
        _ => return Err("side mismatch".to_string()),
    };
    let l = l_addr();
    let b = b_addr();
    let mut c: Vec<Big> = Vec::new();
    for t in head {
        if let yy::YItem::Num(v) = t {
            c.push(Big::from_u64(*v as u64));
        }
    }
    let a = wy::encode(&c, false).map_err(|e| e.to_string())?;
    let real = wy::encode(
        &[
            Big::from_u64(1),
            Big::from_u64(2),
            Big::from_u64(4),
            Big::from_u64(8),
        ],
        false,
    )
    .map_err(|e| e.to_string())?;
    let mut z = real;
    for w in &a[2..] {
        let mut col: wy::Column = vec![l.clone(), b.clone(), b.clone()];
        for v in &w[1..] {
            col.push(wy::moved(v, 2, 2));
        }
        z.push(col);
    }
    let lab_word = wy::decode(&z, true).map_err(|e| e.to_string())?;
    if lab_word.len() < 2 {
        return Err("decoded label word too short".to_string());
    }
    let lab: Vec<Big> = lab_word[2..].to_vec();
    let mut y: Vec<Big> = Vec::new();
    let mut last: HashMap<i64, Big> = HashMap::new();
    let mut seq: yy::YCode<Zone> = head.clone();
    if zone_nonempty(&g.zone) {
        seq.push(yy::YItem::Weak(yy::WeakY {
            owner: 2,
            name: g.zone.clone(),
        }));
    }
    let mut i = 0usize;
    for item in &seq {
        match item {
            yy::YItem::Weak(w) => {
                let m = last
                    .get(&w.owner)
                    .cloned()
                    .ok_or_else(|| "missing owner label".to_string())?;
                let wzone = &w.name;
                for child in &wzone.groups {
                    for t in give_y(child)? {
                        y.push(t.add(&m).sub_u64(4));
                    }
                }
                for e in &wzone.kids {
                    for t in py::rise(e.y())? {
                        y.push(t.add(&m).sub_u64(4));
                    }
                }
                if let Some(ord) = &wzone.ordinary {
                    if !ord.is_empty() {
                        let f = vec![m.clone()];
                        let ww = gy::weak(&f, ord.y())?;
                        y.extend_from_slice(&ww[1..]);
                    }
                }
            }
            yy::YItem::Num(v) => {
                let lv = lab
                    .get(i)
                    .cloned()
                    .ok_or_else(|| "label index out of range".to_string())?;
                last.insert(*v, lv.clone());
                if i > 0 {
                    y.push(lv);
                }
                i += 1;
            }
        }
    }
    Ok(y)
}

pub fn show(bt: bool, g: &Group) -> Result<BV, String> {
    if bt {
        Ok(BV::Bt(give_b(g)?))
    } else {
        Ok(BV::Y(give_y(g)?))
    }
}

pub fn unpack(bt: bool, h: &BV) -> Result<Vec<Group>, String> {
    let e = op::e(bt);
    if bt {
        let hb = h.bt();
        let eb = e.bt();
        if hb.len() < eb.len() || hb[..eb.len()] != eb[..] {
            return Err("need specified early prefix".to_string());
        }
        let shifted = copy_forest(
            &BtForest(hb[1..].to_vec()),
            1,
            -1,
            -1,
            &BtForest::new(),
        );
        let mut r = BtForest(vec![Vec::new()]);
        r.extend(shifted);
        let bl = ts::blocks(&r)?;
        let mut out = Vec::new();
        for g in &bl[1..] {
            out.push(take_b(g)?);
        }
        Ok(out)
    } else {
        let hw = h.y();
        let ey = e.y();
        if hw.len() < ey.len() || hw[..ey.len()] != ey[..] {
            return Err("need specified early prefix".to_string());
        }
        let mut out = Vec::new();
        let mut i = op::ey().len();
        while i < hw.len() {
            let j = py::stop(hw, i + 1, &Big::from_u64(8));
            out.push(take_y(&hw[i..j])?);
            i = j;
        }
        Ok(out)
    }
}

pub fn build(bt: bool, groups: &[Group]) -> Result<BV, String> {
    if !bt {
        let mut y = op::ey();
        for g in groups {
            y.extend(give_y(g)?);
        }
        Ok(BV::Y(y))
    } else {
        let eb = op::eb();
        let shifted = copy_forest(
            &BtForest(eb[1..].to_vec()),
            1,
            -1,
            -1,
            &BtForest::new(),
        );
        let mut r = BtForest(vec![Vec::new()]);
        r.extend(shifted);
        for g in groups {
            let d = give_b(g)?;
            r = ts::place(&r, &d);
        }
        let moved = copy_forest(
            &BtForest(r[1..].to_vec()),
            0,
            1,
            -1,
            &BtForest::new(),
        );
        let mut out = BtForest(vec![tg::head_col()]);
        out.extend(moved);
        Ok(BV::Bt(out))
    }
}

fn node_letters(n: &dc::Node, out: &mut Vec<BV>) {
    out.push(n.head.clone());
    for u in &n.children {
        node_letters(u, out);
    }
}

fn support(bt: bool, zones: &[Zone]) -> Result<(Vec<BV>, Vec<Head>), String> {
    let mut letters: Vec<BV> = Vec::new();
    let mut heads: Vec<Head> = Vec::new();
    fn one(
        bt: bool,
        w: &Zone,
        letters: &mut Vec<BV>,
        heads: &mut Vec<Head>,
    ) -> Result<(), String> {
        for g in &w.groups {
            if !heads.contains(&g.head) {
                heads.push(g.head.clone());
            }
            one(bt, &g.zone, letters, heads)?;
        }
        for t in &w.kids {
            let n = dc::tree(bt, t)?;
            let mut tmp = Vec::new();
            node_letters(&n, &mut tmp);
            for x in tmp {
                if !letters.contains(&x) {
                    letters.push(x);
                }
            }
        }
        Ok(())
    }
    for w in zones {
        one(bt, w, &mut letters, &mut heads)?;
    }
    letters.sort();
    letters.dedup();
    let mut keyed: Vec<(BV, Head)> = Vec::new();
    for h in heads {
        let k = show(
            bt,
            &Group {
                head: h.clone(),
                zone: Zone::default(),
            },
        )?;
        keyed.push((k, h));
    }
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    let heads = keyed.into_iter().map(|x| x.1).collect();
    Ok((letters, heads))
}

fn ordinary(v: &BV, bt: bool) -> Result<Cnf, String> {
    let q = ep::cnf(v, bt)?;
    let mut map: HashMap<BV, i64> = HashMap::new();
    for w in ep::leaves_bv(&q)? {
        map.insert(w.clone(), s::index(bt, &w)?);
    }
    Ok(ep::rename_cnf(&q, &map))
}

fn low_node(
    n: &dc::Node,
    ids_bv: &HashMap<BV, i64>,
    bt: bool,
) -> Result<Cnf, String> {
    let hid = *ids_bv
        .get(&n.head)
        .ok_or_else(|| "missing letter id".to_string())?;
    let mut kids = Vec::new();
    for x in &n.children {
        kids.push(low_node(x, ids_bv, bt)?);
    }
    let ord = ordinary(&n.exponent, bt)?;
    Ok(ch::step(
        NameVal::Int(hid),
        kids,
        ch::parts(&ord),
    ))
}

fn zone_children(
    w: &Zone,
    ids_bv: &HashMap<BV, i64>,
    ids_head: &HashMap<Head, i64>,
    bt: bool,
) -> Result<Vec<Cnf>, String> {
    let mut out = Vec::new();
    for t in &w.groups {
        let hid = *ids_head
            .get(&t.head)
            .ok_or_else(|| "missing head id".to_string())?;
        let kids = zone_children(&t.zone, ids_bv, ids_head, bt)?;
        let ord = ordinary(&ord_bv(&t.zone.ordinary, bt), bt)?;
        out.push(ch::step(NameVal::Int(hid), kids, ch::parts(&ord)));
    }
    for f in &w.kids {
        let n = dc::tree(bt, f)?;
        out.push(low_node(&n, ids_bv, bt)?);
    }
    Ok(out)
}

fn weight(
    w: &Zone,
    ids_bv: &HashMap<BV, i64>,
    ids_head: &HashMap<Head, i64>,
    bt: bool,
) -> Result<BV, String> {
    let mut seq = zone_children(w, ids_bv, ids_head, bt)?;
    let ord = ordinary(&ord_bv(&w.ordinary, bt), bt)?;
    seq.extend(ch::parts(&ord));
    let v = ch::number(seq);
    let mut map: HashMap<NameVal, BV> = HashMap::new();
    for x in ep::leaves(&v) {
        if let NameVal::Int(i) = x {
            map.insert(NameVal::Int(i), s::epsilon(bt, i)?);
        }
    }
    ep::restore_cnf(&v, bt, Some(&map))
}

pub fn lift(bt: bool, h: &Head, m: i64) -> Result<(Vec<BV>, Vec<BV>, Vec<Head>), String> {
    let op_names: Vec<Zone> = match (bt, h) {
        (true, Head::Bt(c)) => tw::names(c),
        (false, Head::Y(c)) => yy::names(c),
        _ => return Err("side mismatch".to_string()),
    };
    let mut zones: Vec<Zone> = Vec::new();
    for z in op_names {
        if !zones.contains(&z) {
            zones.push(z);
        }
    }
    let (e, g) = support(bt, &zones)?;
    let mut ids_bv: HashMap<BV, i64> = HashMap::new();
    for (j, v) in e.iter().enumerate() {
        ids_bv.insert(v.clone(), m + j as i64);
    }
    let mut ids_head: HashMap<Head, i64> = HashMap::new();
    for (j, v) in g.iter().enumerate() {
        ids_head.insert(v.clone(), m + e.len() as i64 + j as i64);
    }
    if bt {
        let Head::Bt(code) = h else {
            return Err("side mismatch".to_string());
        };
        let mut mapping: HashMap<Zone, BtForest> = HashMap::new();
        for w in &zones {
            mapping.insert(w.clone(), weight(w, &ids_bv, &ids_head, bt)?.into_bt());
        }
        let rel = tw::relabel(code, &mapping);
        let t = tw::build(&rel, None, &[], 0)?;
        let blocks = ts::blocks(&t)?.into_iter().map(BV::Bt).collect();
        Ok((blocks, e, g))
    } else {
        let Head::Y(code) = h else {
            return Err("side mismatch".to_string());
        };
        let mut mapping: HashMap<Zone, Vec<Big>> = HashMap::new();
        for w in &zones {
            mapping.insert(w.clone(), weight(w, &ids_bv, &ids_head, bt)?.into_y());
        }
        let rel = yy::relabel(code, &mapping);
        let t = yy::build(&rel, None)?;
        let blocks = st::pieces_y(&t).into_iter().map(BV::Y).collect();
        Ok((blocks, e, g))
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

fn lower_zone(
    v: &Cnf,
    bt: bool,
    m: i64,
    e: &[BV],
    g: &[Head],
) -> Result<Zone, String> {
    let z = ch::parts(v);
    let mut i = 0usize;
    let mut a: Vec<Group> = Vec::new();
    let mut b: Vec<BV> = Vec::new();
    while i < z.len() && cnf_top(&z[i]) >= m {
        let j = cnf_top(&z[i]);
        let mut seq = ch::parts(&z[i]);
        if !seq.is_empty() && seq[0] == Cnf::atom_int(j) {
            seq.remove(0);
        }
        let w = lower_zone(&ch::number(seq), bt, m, e, g)?;
        if j < m + e.len() as i64 {
            if !w.groups.is_empty() {
                return Err("three-bare subgroup under double-bare tree".to_string());
            }
            let mut children = Vec::new();
            for h in &w.kids {
                children.push(dc::tree(bt, h)?);
            }
            let n = dc::Node {
                head: e[(j - m) as usize].clone(),
                children,
                exponent: ord_bv(&w.ordinary, bt),
            };
            b.push(dc::pack(bt, &n)?);
        } else {
            if !b.is_empty() {
                return Err("three-bare group after double-bare tree".to_string());
            }
            let idx = (j - m - e.len() as i64) as usize;
            a.push(Group {
                head: g[idx].clone(),
                zone: w,
            });
        }
        i += 1;
    }
    let tail = ch::number(z[i..].to_vec());
    let mut map: HashMap<NameVal, BV> = HashMap::new();
    for x in ep::leaves(&tail) {
        if let NameVal::Int(j) = x {
            map.insert(NameVal::Int(j), s::epsilon(bt, j)?);
        }
    }
    let old = ep::restore_cnf(&tail, bt, Some(&map))?;
    Ok(Zone {
        groups: a,
        kids: b,
        ordinary: mk_ord(old),
    })
}

fn unpacked_zone(
    w: &BV,
    bt: bool,
    m: i64,
    e: &[BV],
    g: &[Head],
) -> Result<Zone, String> {
    let v = ep::cnf(w, bt)?;
    let mut map: HashMap<BV, i64> = HashMap::new();
    for u in ep::leaves_bv(&v)? {
        map.insert(u.clone(), s::index(bt, &u)?);
    }
    let renamed = ep::rename_cnf(&v, &map);
    lower_zone(&renamed, bt, m, e, g)
}

pub fn lower(
    bt: bool,
    blocks: &[BV],
    e: &[BV],
    g: &[Head],
    m: i64,
) -> Result<Head, String> {
    if bt {
        let mut t = BtForest(vec![Vec::new()]);
        for b in blocks {
            t = ts::place(&t, b.bt());
        }
        let skeleton = tw::code0(&t);
        let mut names: Vec<BtForest> = Vec::new();
        for n in tw::names(&skeleton) {
            if !names.contains(&n) {
                names.push(n);
            }
        }
        let mut mapping: HashMap<BtForest, Zone> = HashMap::new();
        for w in names {
            let z = unpacked_zone(&BV::Bt(w.clone()), bt, m, e, g)?;
            mapping.insert(w, z);
        }
        Ok(Head::Bt(tw::relabel(&skeleton, &mapping)))
    } else {
        let mut t = vec![Big::from_u64(1), Big::from_u64(2)];
        for b in blocks {
            t.extend_from_slice(b.y());
        }
        let skeleton = yy::code(&t, false)?;
        let mut names: Vec<Vec<Big>> = Vec::new();
        for n in yy::names(&skeleton) {
            if !names.contains(&n) {
                names.push(n);
            }
        }
        let mut mapping: HashMap<Vec<Big>, Zone> = HashMap::new();
        for w in names {
            let z = unpacked_zone(&BV::Y(w.clone()), bt, m, e, g)?;
            mapping.insert(w, z);
        }
        Ok(Head::Y(yy::relabel(&skeleton, &mapping)))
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

    pub fn move_small(&self, v: &BV) -> Result<BV, String> {
        self.tr.move_small(v)
    }

    fn change_group(&self, g: &Group, bt: bool, m: i64) -> Result<Group, String> {
        let w = &g.zone;
        let mut groups = Vec::new();
        for x in &w.groups {
            groups.push(self.change_group(x, bt, m)?);
        }
        let hd = |h: &BV| self.head(h);
        let ms = |e: &BV| self.tr.move_small(e);
        let kids = s::map_word(&w.kids, bt, &hd, &ms)?;
        let ordinary = s::map_cnf(&ord_bv(&w.ordinary, bt), bt, &ms)?;
        let head = self.core(&g.head, m)?;
        Ok(Group {
            head,
            zone: Zone {
                groups,
                kids,
                ordinary: mk_ord(ordinary),
            },
        })
    }

    pub fn core(&self, h: &Head, m: i64) -> Result<Head, String> {
        let bt = self.bt;
        let (w, a, b) = lift(bt, h, m)?;
        if self.check {
            for d in &w {
                dc::least(bt, d)?;
            }
            if w.windows(2).any(|z| z[0] < z[1]) {
                return Err("double-bare columns out of order".to_string());
            }
            if lower(bt, &w, &a, &b, m)? != *h {
                return Err("lower(lift) mismatch".to_string());
            }
        }
        let mut a1 = Vec::new();
        for x in &a {
            a1.push(self.head(x)?);
        }
        let mut b1 = Vec::new();
        for t in &b {
            b1.push(self.core(t, m)?);
        }
        let hd = |x: &BV| self.head(x);
        let ms = |e: &BV| self.tr.move_small(e);
        let y = s::map_word(&w, bt, &hd, &ms)?;
        let r = lower(!bt, &y, &a1, &b1, m)?;
        if self.check {
            let (rw, ra, rb) = lift(!bt, &r, m)?;
            if rw != y || ra != a1 || rb != b1 {
                return Err("reverse reading did not preserve groups".to_string());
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
        let groups = unpack(bt, h)?;
        if self.check && build(bt, &groups)? != *h {
            return Err("group shape reverse reading failed".to_string());
        }
        let mut mapped = Vec::new();
        for g in &groups {
            mapped.push(self.change_group(g, bt, m)?);
        }
        build(!bt, &mapped)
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

pub fn _unused(_: &BtCol) {
    let _ = st::base_word;
}
