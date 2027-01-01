//! Number only true first segments in epsilon leaves; recursive subtrees use CNF.

use super::bt::BtForest;
use super::double_code as dc;
use super::strong as st;
use super::template_graft as tg;
use super::template_promote as pb;
use super::template_promote_y as py;
use super::template_weak as tw;
use super::template_y_weak as yy;
use super::template_y_weak_epsilon as ep;
use super::template_y_weak_epsilon::{Cnf, NameVal};
use super::val::BV;
use crate::Big;
use std::collections::{BTreeSet, HashMap, HashSet};

pub fn parts(t: &Cnf) -> Vec<Cnf> {
    match t {
        Cnf::Atom(_) => vec![t.clone()],
        Cnf::List(v) => v.clone(),
    }
}

pub fn number(s: Vec<Cnf>) -> Cnf {
    if s.len() == 1 && matches!(s[0], Cnf::Atom(_)) {
        s.into_iter().next().unwrap()
    } else {
        Cnf::List(s)
    }
}

pub fn step(head: NameVal, kids: Vec<Cnf>, tail: Vec<Cnf>) -> Cnf {
    let v = Cnf::Atom(head);
    let mut seq = kids;
    seq.extend(parts(&Cnf::List(tail)));
    if !seq.is_empty() && ep::compare_cnf(&seq[0], &v) > 0 {
        return number(seq);
    }
    let mut out = vec![v];
    out.extend(seq);
    number(out)
}

pub enum ChargeCode {
    Bt(tw::Code<pb::Layer>),
    Y(yy::YCode<py::LayerY>),
}

fn cnf_bv_leaves(t: &Cnf) -> Result<Vec<BV>, String> {
    ep::leaves_bv(t)
}

pub fn scan(bt: bool, d: &BV) -> Result<(ChargeCode, Vec<BV>, Vec<BV>), String> {
    let mut lo: BTreeSet<BV> = BTreeSet::new();
    let mut hi: BTreeSet<BV> = BTreeSet::new();
    let row = |t: &BV, lo: &mut BTreeSet<BV>| -> Result<(), String> {
        let c = ep::cnf(t, bt)?;
        for z in cnf_bv_leaves(&c)? {
            lo.insert(z);
        }
        Ok(())
    };
    fn visit(
        bt: bool,
        k: &dc::Node,
        lo: &mut BTreeSet<BV>,
        hi: &mut BTreeSet<BV>,
    ) -> Result<(), String> {
        hi.insert(k.head.clone());
        let c = ep::cnf(&k.exponent, bt)?;
        for z in cnf_bv_leaves(&c)? {
            lo.insert(z);
        }
        for t in &k.children {
            visit(bt, t, lo, hi)?;
        }
        Ok(())
    }
    let g = if bt {
        let g = pb::promote(d.bt())?;
        let mut seen: HashSet<pb::Layer> = HashSet::new();
        for w in tw::names(&g) {
            if !seen.insert(w.clone()) {
                continue;
            }
            row(&BV::Bt(w.ordinary.clone()), &mut lo)?;
            for e in &w.kids {
                let node = dc::tree(true, &BV::Bt(e.clone()))?;
                visit(true, &node, &mut lo, &mut hi)?;
            }
        }
        ChargeCode::Bt(g)
    } else {
        let g = py::cut(d.y())?;
        let mut seen: HashSet<py::LayerY> = HashSet::new();
        for w in yy::names(&g) {
            if !seen.insert(w.clone()) {
                continue;
            }
            row(&BV::Y(w.ordinary.clone()), &mut lo)?;
            for e in &w.kids {
                let node = dc::tree(false, &BV::Y(e.clone()))?;
                visit(false, &node, &mut lo, &mut hi)?;
            }
        }
        ChargeCode::Y(g)
    };
    Ok((
        g,
        lo.into_iter().collect(),
        hi.into_iter().collect(),
    ))
}

pub fn code(
    bt: bool,
    d: &BV,
) -> Result<(ep::EpCode<Cnf>, Vec<BV>, Vec<BV>), String> {
    let (g, old, high) = scan(bt, d)?;
    let mut a: HashMap<BV, i64> = HashMap::new();
    for (i, z) in old.iter().enumerate() {
        a.insert(z.clone(), i as i64);
    }
    let mut b: HashMap<BV, i64> = HashMap::new();
    for (i, z) in high.iter().enumerate() {
        b.insert(z.clone(), old.len() as i64 + i as i64);
    }
    let label = |v: &BV| -> Result<Cnf, String> {
        Ok(ep::rename_cnf(&ep::cnf(v, bt)?, &a))
    };
    fn visit(
        bt: bool,
        k: &dc::Node,
        b: &HashMap<BV, i64>,
        label: &impl Fn(&BV) -> Result<Cnf, String>,
    ) -> Result<Cnf, String> {
        let kids: Vec<Cnf> = k
            .children
            .iter()
            .map(|c| visit(bt, c, b, label))
            .collect::<Result<Vec<_>, _>>()?;
        let tail = parts(&label(&k.exponent)?);
        let head = b[&k.head];
        Ok(step(NameVal::Int(head), kids, tail))
    }
    let out = match g {
        ChargeCode::Bt(g) => {
            let mut mapping: HashMap<pb::Layer, Cnf> = HashMap::new();
            for w in tw::names(&g) {
                if mapping.contains_key(&w) {
                    continue;
                }
                let mut vals: Vec<Cnf> = Vec::new();
                for e in &w.kids {
                    let node = dc::tree(true, &BV::Bt(e.clone()))?;
                    vals.push(visit(true, &node, &b, &label)?);
                }
                vals.extend(parts(&label(&BV::Bt(w.ordinary.clone()))?));
                mapping.insert(w, number(vals));
            }
            ep::EpCode::Bt(tw::relabel(&g, &mapping))
        }
        ChargeCode::Y(g) => {
            let mut mapping: HashMap<py::LayerY, Cnf> = HashMap::new();
            for w in yy::names(&g) {
                if mapping.contains_key(&w) {
                    continue;
                }
                let mut vals: Vec<Cnf> = Vec::new();
                for e in &w.kids {
                    let node = dc::tree(false, &BV::Y(e.clone()))?;
                    vals.push(visit(false, &node, &b, &label)?);
                }
                vals.extend(parts(&label(&BV::Y(w.ordinary.clone()))?));
                mapping.insert(w, number(vals));
            }
            ep::EpCode::Y(yy::relabel(&g, &mapping))
        }
    };
    Ok((out, old, high))
}

pub fn up(bt: bool, d: &BV) -> Result<(BV, Vec<BV>, Vec<BV>), String> {
    let (g, old, high) = code(bt, d)?;
    if !bt {
        let mut m: HashMap<NameVal, BV> = HashMap::new();
        for i in 0..(old.len() + high.len()) {
            m.insert(NameVal::Int(i as i64), ep::epsilon(i as i64, false)?);
        }
        let mut tab: HashMap<Cnf, BV> = HashMap::new();
        for w in ep::ep_names(&g) {
            if tab.contains_key(&w) {
                continue;
            }
            let v = ep::restore_cnf(&w, false, Some(&m))?;
            tab.insert(w, v);
        }
        let relabeled = ep::ep_relabel(&g, &tab);
        let t = match relabeled {
            ep::EpCode::Y(c) => yy::build(&c, None)?,
            _ => return Err("side mismatch".to_string()),
        };
        let blocks = py::encode(&t, true)?;
        let blocks_bv: Vec<BV> = blocks.into_iter().map(BV::Y).collect();
        let res = dc::decode(false, &blocks_bv, true)?;
        Ok((res, old, high))
    } else {
        if let ep::EpCode::Bt(ref c) = g {
            if c.len() == 1 {
                return Ok((
                    BV::Bt(BtForest(vec![Vec::new()])),
                    old,
                    high,
                ));
            }
        }
        let fl = ep::finite_leaves(&g, true)?;
        let res = ep::realize(&g, true, Some(&fl), true)?;
        Ok((res, old, high))
    }
}

pub fn handle(bt: bool, i: i64) -> BV {
    if !bt {
        let mut w = vec![Big::from_u64(4)];
        for _ in 0..i {
            w.push(Big::from_u64(7));
        }
        BV::Y(w)
    } else {
        let mut f: BtForest = BtForest(vec![tg::head_col()]);
        for _ in 0..i {
            f.push(vec![
                (1, BtForest::new()),
                (1, BtForest::new()),
            ]);
        }
        BV::Bt(f)
    }
}

pub fn handle_rank(bt: bool, h: &BV) -> Result<i64, String> {
    let len = if bt { h.bt().len() } else { h.y().len() } as i64;
    let i = len - 1;
    if *h != handle(bt, i) {
        return Err("a segment starting with non-consecutive siblings appears".to_string());
    }
    Ok(i)
}

pub fn finite_handles(bt: bool, d: &BV) -> Result<Vec<i64>, String> {
    let (_, low, high) = scan(bt, d)?;
    if !low.is_empty() {
        return Err("still contains an ordinary epsilon leaf".to_string());
    }
    high.iter().map(|x| handle_rank(bt, x)).collect()
}

fn index_handle(bt: bool, x: &BV) -> Result<i64, String> {
    if bt {
        let f = x.bt();
        if f.len() < 2
            || f[1..].iter().any(|z| *z != tg::head_col())
        {
            return Err("epsilon point with infinite index appears".to_string());
        }
        Ok(f.len() as i64 - 2)
    } else {
        let y = st::form(x.y(), false)?;
        if y.len() < 3 || y[2..].iter().any(|z| *z != Big::from_u64(4)) {
            return Err("epsilon point with infinite index appears".to_string());
        }
        Ok(y.len() as i64 - 3)
    }
}

pub fn insert_handles(bt: bool, t: &BV) -> Result<BV, String> {
    let support = if *t == dc::first(bt) {
        Vec::new()
    } else {
        let c = ep::code(t, bt)?;
        ep::support_bv(&c, bt)?
    };
    let mut sizes: Vec<i64> = Vec::new();
    for x in &support {
        sizes.push(index_handle(bt, x)?);
    }
    let mut ranks: HashMap<NameVal, BV> = HashMap::new();
    for (i, x) in support.iter().enumerate() {
        ranks.insert(
            NameVal::Bv(x.clone()),
            ep::epsilon(i as i64, bt)?,
        );
    }
    let shrink = |w: &BV| -> Result<BV, String> {
        let c = ep::cnf(w, bt)?;
        ep::restore_cnf(&c, bt, Some(&ranks))
    };
    let finite = if bt {
        let g = tw::code0(t.bt());
        let mut mapping: HashMap<BtForest, BV> = HashMap::new();
        for w in tw::names(&g) {
            mapping
                .entry(w.clone())
                .or_insert(shrink(&BV::Bt(w))?);
        }
        let relabeled = tw::relabel(&g, &mapping);
        let mut mp: HashMap<BV, BtForest> = HashMap::new();
        for item in &relabeled {
            if let tw::Item::Weak(w) = item {
                if let BV::Bt(f) = &w.name {
                    mp.insert(w.name.clone(), f.clone());
                }
            }
        }
        let f = tw::build(&relabeled, Some(&mp), &[], 0)?;
        BV::Bt(f)
    } else {
        let g = yy::code(t.y(), true)?;
        let mut mapping: HashMap<Vec<Big>, BV> = HashMap::new();
        for w in yy::names(&g) {
            mapping
                .entry(w.clone())
                .or_insert(shrink(&BV::Y(w))?);
        }
        let relabeled = yy::relabel(&g, &mapping);
        let mut mp: HashMap<BV, Vec<Big>> = HashMap::new();
        for item in &relabeled {
            if let yy::YItem::Weak(w) = item {
                if let BV::Y(y) = &w.name {
                    mp.insert(w.name.clone(), y.clone());
                }
            }
        }
        let y = yy::build(&relabeled, Some(&mp))?;
        BV::Y(y)
    };
    let handles: Vec<BV> = sizes.into_iter().map(|i| handle(bt, i)).collect();
    unpack(bt, &finite, &[], &handles)
}

pub fn erase_handles(bt: bool, d: &BV) -> Result<BV, String> {
    let ns = finite_handles(bt, d)?;
    let (t, _lo, _hi) = up(bt, d)?;
    if ns.is_empty() {
        return Ok(t);
    }
    let mut change: HashMap<NameVal, BV> = HashMap::new();
    for (j, i) in ns.iter().enumerate() {
        change.insert(
            NameVal::Bv(ep::epsilon(j as i64, bt)?),
            ep::epsilon(*i, bt)?,
        );
    }
    let c = ep::code(&t, bt)?;
    ep::realize(&c, bt, Some(&change), false)
}

pub fn finite_index(bt: bool, x: &BV) -> Result<i64, String> {
    index_handle(bt, x)
}

pub fn unpack(
    bt: bool,
    t: &BV,
    old: &[BV],
    high: &[BV],
) -> Result<BV, String> {
    let low_bound = old.len() as i64;
    let mut rank: HashMap<BV, i64> = HashMap::new();
    for i in 0..(old.len() + high.len()) {
        rank.insert(ep::epsilon(i as i64, bt)?, i as i64);
    }
    let mut low_map: HashMap<NameVal, BV> = HashMap::new();
    for (i, v) in old.iter().enumerate() {
        low_map.insert(NameVal::Int(i as i64), v.clone());
    }
    let low = |v: &Cnf| -> Result<BV, String> {
        ep::restore_cnf(&number(parts(v)), bt, Some(&low_map))
    };
    let top = |t: &Cnf| -> i64 {
        let mut best: Option<i64> = None;
        for z in ep::leaves(t) {
            if let NameVal::Int(i) = z {
                best = Some(best.map(|b: i64| b.max(i)).unwrap_or(i));
            }
        }
        best.unwrap_or(-1)
    };
    fn read(
        bt: bool,
        t: &Cnf,
        low_bound: i64,
        high: &[BV],
        top: &impl Fn(&Cnf) -> i64,
        low: &impl Fn(&Cnf) -> Result<BV, String>,
    ) -> Result<(Vec<dc::Node>, BV), String> {
        let seq = parts(t);
        let mut i = 0usize;
        let mut kids: Vec<dc::Node> = Vec::new();
        while i < seq.len() && top(&seq[i]) >= low_bound {
            let e = &seq[i];
            let h = top(e);
            let mut atoms = parts(e);
            if !atoms.is_empty() && atoms[0] == Cnf::Atom(NameVal::Int(h)) {
                atoms = atoms[1..].to_vec();
            }
            let (children, v) = read(
                bt,
                &number(atoms),
                low_bound,
                high,
                top,
                low,
            )?;
            kids.push(dc::Node {
                head: high[(h - low_bound) as usize].clone(),
                children,
                exponent: v,
            });
            i += 1;
        }
        Ok((kids, low(&number(seq[i..].to_vec()))?))
    }
    if bt {
        let g = tw::code0(t.bt());
        let mut mapping: HashMap<BtForest, pb::Layer> = HashMap::new();
        for w in tw::names(&g) {
            if mapping.contains_key(&w) {
                continue;
            }
            let e = ep::rename_cnf(&ep::cnf(&BV::Bt(w.clone()), true)?, &rank);
            let (children, v) = read(true, &e, low_bound, high, &top, &low)?;
            let mut kids: Vec<BtForest> = Vec::new();
            for x in children {
                kids.push(dc::pack(true, &x)?.into_bt());
            }
            mapping.insert(
                w,
                pb::Layer {
                    kids,
                    ordinary: v.into_bt(),
                },
            );
        }
        let local = tw::relabel(&g, &mapping);
        Ok(BV::Bt(pb::install(&local)?))
    } else {
        let blocks = dc::encode(false, t, false)?;
        let mut words: Vec<Vec<Big>> = Vec::new();
        for b in &blocks {
            words.push(b.y().clone());
        }
        let g = py::restore(&words)?;
        let mut mapping: HashMap<Vec<Big>, py::LayerY> = HashMap::new();
        for w in yy::names(&g) {
            if mapping.contains_key(&w) {
                continue;
            }
            let e = ep::rename_cnf(&ep::cnf(&BV::Y(w.clone()), false)?, &rank);
            let (children, v) = read(false, &e, low_bound, high, &top, &low)?;
            let mut kids: Vec<Vec<Big>> = Vec::new();
            for x in children {
                kids.push(dc::pack(false, &x)?.into_y());
            }
            mapping.insert(
                w,
                py::LayerY {
                    kids,
                    ordinary: v.into_y(),
                },
            );
        }
        let local = yy::relabel(&g, &mapping);
        Ok(BV::Y(py::join(&local)?))
    }
}

pub fn expand_pure(bt: bool, t: &BV) -> Result<BV, String> {
    fn item(bt: bool, a: &Cnf) -> Result<dc::Node, String> {
        let mut xs = parts(a);
        let mut keys: BTreeSet<BV> = BTreeSet::new();
        for z in ep::leaves_bv(a)? {
            keys.insert(z);
        }
        let mut j = 0i64;
        if let Some(h) = keys.iter().next_back() {
            j = 1 + finite_index(bt, h)?;
            if !xs.is_empty() && xs[0] == Cnf::Atom(NameVal::Bv(h.clone())) {
                xs = xs[1..].to_vec();
            }
        }
        let mut kids: Vec<dc::Node> = Vec::new();
        for u in &xs {
            kids.push(item(bt, u)?);
        }
        Ok(dc::Node {
            head: handle(bt, j),
            children: kids,
            exponent: if bt {
                BV::Bt(BtForest::new())
            } else {
                BV::Y(Vec::new())
            },
        })
    }
    if bt {
        let g = tw::code0(t.bt());
        let mut mp: HashMap<BtForest, pb::Layer> = HashMap::new();
        for name in tw::names(&g) {
            if mp.contains_key(&name) {
                continue;
            }
            let a2 = ep::cnf(&BV::Bt(name.clone()), true)?;
            let ps2 = parts(&a2);
            let mut kb: Vec<BtForest> = Vec::new();
            for u in &ps2 {
                kb.push(dc::pack(true, &item(true, u)?)?.into_bt());
            }
            mp.insert(
                name,
                pb::Layer {
                    kids: kb,
                    ordinary: BtForest::new(),
                },
            );
        }
        let local = tw::relabel(&g, &mp);
        Ok(BV::Bt(pb::install(&local)?))
    } else {
        let blocks = dc::encode(false, t, false)?;
        let mut words: Vec<Vec<Big>> = Vec::new();
        for b in &blocks {
            words.push(b.y().clone());
        }
        let g = py::restore(&words)?;
        let mut mp: HashMap<Vec<Big>, py::LayerY> = HashMap::new();
        for name in yy::names(&g) {
            if mp.contains_key(&name) {
                continue;
            }
            let a2 = ep::cnf(&BV::Y(name.clone()), false)?;
            let ps2 = parts(&a2);
            let mut kb: Vec<Vec<Big>> = Vec::new();
            for u in &ps2 {
                kb.push(dc::pack(false, &item(false, u)?)?.into_y());
            }
            mp.insert(
                name,
                py::LayerY {
                    kids: kb,
                    ordinary: Vec::new(),
                },
            );
        }
        let local = yy::relabel(&g, &mp);
        Ok(BV::Y(py::join(&local)?))
    }
}

pub fn contract_pure(bt: bool, d: &BV) -> Result<BV, String> {
    fn read(bt: bool, t: &dc::Node) -> Result<Cnf, String> {
        if !t.exponent.is_empty() {
            return Err("still has an ordinary weak region".to_string());
        }
        let j = handle_rank(bt, &t.head)?;
        let mut kids: Vec<Cnf> = Vec::new();
        for u in &t.children {
            kids.push(read(bt, u)?);
        }
        if j != 0 {
            Ok(step(
                NameVal::Bv(ep::epsilon(j - 1, bt)?),
                kids,
                Vec::new(),
            ))
        } else {
            Ok(number(kids))
        }
    }
    if bt {
        let g = pb::promote(d.bt())?;
        let mut mapping: HashMap<pb::Layer, BV> = HashMap::new();
        for w in tw::names(&g) {
            if mapping.contains_key(&w) {
                continue;
            }
            if !w.ordinary.is_empty() {
                return Err("still has an ordinary weak region".to_string());
            }
            let mut vals: Vec<Cnf> = Vec::new();
            for e in &w.kids {
                let node = dc::tree(true, &BV::Bt(e.clone()))?;
                vals.push(read(true, &node)?);
            }
            let v = number(vals);
            mapping.insert(w, ep::restore_cnf(&v, true, None)?);
        }
        let local = tw::relabel(&g, &mapping);
        let z = tw::build(&local, None, &[], 0)?;
        Ok(BV::Bt(z))
    } else {
        let g = py::cut(d.y())?;
        let mut mapping: HashMap<py::LayerY, BV> = HashMap::new();
        for w in yy::names(&g) {
            if mapping.contains_key(&w) {
                continue;
            }
            if !w.ordinary.is_empty() {
                return Err("still has an ordinary weak region".to_string());
            }
            let mut vals: Vec<Cnf> = Vec::new();
            for e in &w.kids {
                let node = dc::tree(false, &BV::Y(e.clone()))?;
                vals.push(read(false, &node)?);
            }
            let v = number(vals);
            mapping.insert(w, ep::restore_cnf(&v, false, None)?);
        }
        let local = yy::relabel(&g, &mapping);
        let z = yy::build(&local, None)?;
        let blocks = py::encode(&z, true)?;
        let blocks_bv: Vec<BV> = blocks.into_iter().map(BV::Y).collect();
        dc::decode(false, &blocks_bv, true)
    }
}

pub fn pure_indices(bt: bool, d: &BV) -> Result<BTreeSet<i64>, String> {
    fn add(bt: bool, t: &dc::Node, indices: &mut BTreeSet<i64>) -> Result<(), String> {
        if !t.exponent.is_empty() {
            return Err("has an ordinary weak region".to_string());
        }
        let j = handle_rank(bt, &t.head)?;
        if j != 0 {
            indices.insert(j - 1);
        }
        for u in &t.children {
            add(bt, u, indices)?;
        }
        Ok(())
    }
    let mut indices: BTreeSet<i64> = BTreeSet::new();
    if bt {
        let g = pb::promote(d.bt())?;
        let mut seen: HashSet<pb::Layer> = HashSet::new();
        for w in tw::names(&g) {
            if !seen.insert(w.clone()) {
                continue;
            }
            if !w.ordinary.is_empty() {
                return Err("has an ordinary weak region".to_string());
            }
            for e in &w.kids {
                let node = dc::tree(true, &BV::Bt(e.clone()))?;
                add(true, &node, &mut indices)?;
            }
        }
    } else {
        let g = py::cut(d.y())?;
        let mut seen: HashSet<py::LayerY> = HashSet::new();
        for w in yy::names(&g) {
            if !seen.insert(w.clone()) {
                continue;
            }
            if !w.ordinary.is_empty() {
                return Err("has an ordinary weak region".to_string());
            }
            for e in &w.kids {
                let node = dc::tree(false, &BV::Y(e.clone()))?;
                add(false, &node, &mut indices)?;
            }
        }
    }
    Ok(indices)
}

