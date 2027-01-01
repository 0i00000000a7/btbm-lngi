//! Hand only real heads that return identically after promotion to external algorithms.

use super::bt::{copy_forest, BtForest};
use super::double_code as dc;
use super::embedding;
use super::strong as st;
use super::strong_crown;
use super::template_charge as ch;
use super::template_graft as tg;
use super::template_promote as pb;
use super::template_promote_y as py;
use super::template_weak as tw;
use super::template_y_weak as yy;
use super::template_y_weak_epsilon as ep;
use super::template_y_weak_epsilon::{Cnf, NameVal};
use super::val::BV;
use super::wy;
use crate::Big;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};

pub fn side(bt: bool) -> bool {
    bt
}

pub fn epsilon(bt: bool, i: i64) -> Result<BV, String> {
    ep::epsilon(i, bt)
}

#[derive(Clone)]
pub enum RawCode {
    Bt(tw::Code<BtForest>),
    Y(yy::YCode<Vec<Big>>),
}

pub fn raw(bt: bool, h: &BV) -> Result<RawCode, String> {
    if bt {
        let mut f = BtForest(vec![Vec::new()]);
        f.extend(h.bt().iter().cloned());
        Ok(RawCode::Bt(tw::code0(&f)))
    } else {
        let mut w = st::base_word();
        w.extend_from_slice(h.y());
        Ok(RawCode::Y(yy::code(&w, false)?))
    }
}

fn raw_names(bt: bool, h: &BV) -> Result<Vec<BV>, String> {
    match raw(bt, h)? {
        RawCode::Bt(g) => Ok(tw::names(&g).into_iter().map(BV::Bt).collect()),
        RawCode::Y(g) => Ok(yy::names(&g).into_iter().map(BV::Y).collect()),
    }
}

pub fn leaves(bt: bool, h: &BV) -> Result<Vec<BV>, String> {
    let mut set: BTreeSet<BV> = BTreeSet::new();
    for v in raw_names(bt, h)? {
        let c = ep::cnf(&v, bt)?;
        for z in ep::leaves(&c) {
            if let NameVal::Bv(b) = z {
                set.insert(b);
            }
        }
    }
    Ok(set.into_iter().collect())
}

pub fn rename(bt: bool, h: &BV, table: &HashMap<BV, BV>) -> Result<BV, String> {
    if table.is_empty() {
        return Ok(h.clone());
    }
    let mut nv: HashMap<NameVal, BV> = HashMap::new();
    for (k, v) in table {
        nv.insert(NameVal::Bv(k.clone()), v.clone());
    }
    let names = raw_names(bt, h)?;
    if bt {
        let RawCode::Bt(g) = raw(bt, h)? else {
            unreachable!()
        };
        let mut mapping: HashMap<BtForest, BV> = HashMap::new();
        for v in names {
            let vf = v.into_bt();
            if mapping.contains_key(&vf) {
                continue;
            }
            let c = ep::cnf(&BV::Bt(vf.clone()), true)?;
            let r = ep::restore_cnf(&c, true, Some(&nv))?;
            mapping.insert(vf, r);
        }
        let relabeled = tw::relabel(&g, &mapping);
        let f = tw::build(&relabeled, None, &[], 0)?;
        Ok(BV::Bt(BtForest(f[1..].to_vec())))
    } else {
        let RawCode::Y(g) = raw(bt, h)? else {
            unreachable!()
        };
        let mut mapping: HashMap<Vec<Big>, BV> = HashMap::new();
        for v in names {
            let vy = v.into_y();
            if mapping.contains_key(&vy) {
                continue;
            }
            let c = ep::cnf(&BV::Y(vy.clone()), false)?;
            let r = ep::restore_cnf(&c, false, Some(&nv))?;
            mapping.insert(vy, r);
        }
        let relabeled = yy::relabel(&g, &mapping);
        let y = yy::build(&relabeled, None)?;
        Ok(BV::Y(y[2..].to_vec()))
    }
}

pub fn count(bt: bool, h: &BV) -> Result<i64, String> {
    match raw(bt, h)? {
        RawCode::Y(g) => {
            let c = g
                .iter()
                .filter(|x| matches!(x, yy::YItem::Num(_)))
                .count() as i64;
            Ok(c - 2)
        }
        RawCode::Bt(g) => {
            fn size<N>(z: &[tw::Item<N>]) -> i64 {
                let mut out = 0i64;
                for item in z {
                    if let tw::Item::Col(c) = item {
                        for (_, k) in c {
                            out += 1 + size(k);
                        }
                    }
                }
                out
            }
            Ok(size(&g))
        }
    }
}

pub fn last_bare(bt: bool, h: &BV) -> Result<bool, String> {
    if bt {
        if h.bt().len() < 2 {
            return Ok(false);
        }
        let mut c = h.bt()[h.bt().len() - 1].clone();
        while !c.last().unwrap().1.is_empty() {
            let hf = c.last().unwrap().1.clone();
            c = hf[hf.len() - 1].clone();
        }
        Ok(c.len() == 2
            && c[0].1.is_empty()
            && c[1].0 == 1
            && c[1].1.is_empty())
    } else {
        if h.y().len() < 2 {
            return Ok(false);
        }
        let mut t = st::base_word();
        t.extend_from_slice(h.y());
        let ev = py::events(&t, 3);
        Ok(ev.last().map(|(_, _, d)| *d == 3).unwrap_or(false))
    }
}

pub fn stable(bt: bool, h: &BV) -> Result<bool, String> {
    if bt {
        if h.bt().len() < 2 || last_bare(bt, h)? {
            return Ok(false);
        }
        let low_double = vec![(1, BtForest::new()), (1, BtForest::new())];
        if h.bt()[1..].contains(&low_double) {
            return Ok(false);
        }
        let g = pb::promote(h.bt())?;
        for w in tw::names(&g) {
            if !w.kids.is_empty() {
                return Ok(false);
            }
        }
        Ok(true)
    } else {
        if h.y().len() < 2 || last_bare(bt, h)? {
            return Ok(false);
        }
        if !h.y()[1..].iter().all(|x| *x >= Big::from_u64(8)) {
            return Ok(false);
        }
        let mut t = st::base_word();
        t.extend_from_slice(h.y());
        Ok(py::level_word(&t))
    }
}

#[derive(Clone)]
pub struct Lift {
    pub word: Vec<BV>,
    pub old: Vec<BV>,
    pub high: Vec<BV>,
}

pub fn lift(bt: bool, h: &BV) -> Result<Lift, String> {
    let (g, old, high) = ch::code(bt, h)?;
    let mut table: HashMap<NameVal, BV> = HashMap::new();
    for i in 0..(old.len() + high.len()) {
        table.insert(NameVal::Int(i as i64), epsilon(bt, i as i64)?);
    }
    let z = ep::build(&g, bt, Some(&table))?;
    let word = if bt {
        dc::encode(true, &z, false)?
    } else {
        py::encode(z.y(), false)?.into_iter().map(BV::Y).collect()
    };
    Ok(Lift { word, old, high })
}

pub fn unpack(bt: bool, a: &Lift) -> Result<BV, String> {
    let z = dc::decode(bt, &a.word, false)?;
    ch::unpack(bt, &z, &a.old, &a.high)
}

pub fn unit(bt: bool) -> BV {
    if bt {
        BV::Bt(BtForest(vec![tg::head_col()]))
    } else {
        BV::Y(vec![Big::from_u64(4)])
    }
}

fn walk(d: &dc::Node, out: &mut Vec<BV>) {
    out.push(d.head.clone());
    for k in &d.children {
        walk(k, out);
    }
}

pub fn pieces(bt: bool, u: &Lift) -> Result<Vec<BV>, String> {
    let mut out = Vec::new();
    for d in &u.word {
        let node = dc::tree(bt, d)?;
        walk(&node, &mut out);
    }
    Ok(out)
}

pub fn atoms(bt: bool, h: &BV) -> Result<Vec<BV>, String> {
    if stable(bt, h)? {
        return Ok(vec![h.clone()]);
    }
    let u = lift(bt, h)?;
    let mut out = Vec::new();
    for f in u.high.iter() {
        out.extend(atoms(bt, f)?);
    }
    for f in pieces(bt, &u)? {
        out.extend(atoms(bt, &f)?);
    }
    Ok(out)
}

pub fn index(bt: bool, e: &BV) -> Result<i64, String> {
    ch::finite_index(bt, e)
}

pub fn map_cnf(
    v: &BV,
    bt: bool,
    transfer: &dyn Fn(&BV) -> Result<BV, String>,
) -> Result<BV, String> {
    let a = ep::cnf(v, bt)?;
    let mut leaf_map: HashMap<NameVal, BV> = HashMap::new();
    for e in ep::leaves(&a) {
        if let NameVal::Bv(b) = e {
            leaf_map.insert(NameVal::Bv(b.clone()), transfer(&b)?);
        }
    }
    ep::restore_cnf(&a, !bt, Some(&leaf_map))
}

pub fn map_word(
    w: &[BV],
    bt: bool,
    transform: &dyn Fn(&BV) -> Result<BV, String>,
    transfer: &dyn Fn(&BV) -> Result<BV, String>,
) -> Result<Vec<BV>, String> {
    fn rec(
        a: &dc::Node,
        bt: bool,
        transform: &dyn Fn(&BV) -> Result<BV, String>,
        transfer: &dyn Fn(&BV) -> Result<BV, String>,
    ) -> Result<dc::Node, String> {
        let head = transform(&a.head)?;
        let mut children = Vec::new();
        for b in &a.children {
            children.push(rec(b, bt, transform, transfer)?);
        }
        let exponent = map_cnf(&a.exponent, bt, transfer)?;
        Ok(dc::Node {
            head,
            children,
            exponent,
        })
    }
    let mut out = Vec::new();
    for d in w {
        let node = dc::tree(bt, d)?;
        let r = rec(&node, bt, transform, transfer)?;
        out.push(dc::pack(!bt, &r)?);
    }
    Ok(out)
}

pub fn witness(bt: bool, y: &BV) -> Result<BV, String> {
    let ys = y.y();
    if ys.len() < 2 || ys[1..].iter().any(|x| *x == Big::one()) {
        return Err("must be a nontrivial single-root word".to_string());
    }
    if bt {
        let f = embedding::embed(ys, true)?;
        let mut out = BtForest(vec![tg::head_col()]);
        let moved = copy_forest(
            &BtForest(f[1..].to_vec()),
            0,
            1,
            -1,
            &BtForest::new(),
        );
        out.extend(moved);
        out.push(vec![
            (1, BtForest::new()),
            (1, BtForest::new()),
            (1, BtForest::new()),
        ]);
        Ok(BV::Bt(out))
    } else {
        let a = wy::encode(ys, true).map_err(|e| e.to_string())?;
        let z = wy::encode(&py::p_word(), false).map_err(|e| e.to_string())?;
        let mut table = z.clone();
        let last = z[z.len() - 1].clone();
        for c in &a[1..] {
            let mut col = last.clone();
            for q in c {
                col.push(wy::moved(q, 0, 2));
            }
            table.push(col);
        }
        let word = wy::decode(&table, true).map_err(|e| e.to_string())?;
        Ok(BV::Y(word[2..].to_vec()))
    }
}

pub struct Translator {
    pub bt: bool,
    pub check: bool,
    cache: RefCell<HashMap<BV, BV>>,
    value_cache: RefCell<HashMap<BV, BV>>,
    pub requests: RefCell<Vec<BV>>,
}

impl Translator {
    pub fn new(bt: bool, check: bool) -> Self {
        Translator {
            bt,
            check,
            cache: RefCell::new(HashMap::new()),
            value_cache: RefCell::new(HashMap::new()),
            requests: RefCell::new(Vec::new()),
        }
    }

    pub fn move_small(&self, v: &BV) -> Result<BV, String> {
        let i = index(self.bt, v)?;
        epsilon(!self.bt, i)
    }

    pub fn head(
        &self,
        h: &BV,
        resolve: &dyn Fn(bool, &BV) -> Result<BV, String>,
    ) -> Result<BV, String> {
        if super::budget::expired() {
            return Err(super::budget::exceeded());
        }
        if let Some(v) = self.cache.borrow().get(h).cloned() {
            return Ok(v);
        }
        let bt = self.bt;
        let out = if stable(bt, h)? {
            self.requests.borrow_mut().push(h.clone());
            let out = resolve(bt, h)?;
            if self.check && !stable(!bt, &out)? {
                return Err("given pair did not return to itself unchanged".to_string());
            }
            out
        } else {
            let a = lift(bt, h)?;
            let mut f: Vec<BV> = Vec::new();
            for x in &a.high {
                f.push(self.head(x, resolve)?);
            }
            if f.windows(2).any(|w| w[0] >= w[1]) {
                return Err("high-name order is not preserved".to_string());
            }
            let head_c = |x: &BV| self.head(x, resolve);
            let ms = |v: &BV| self.move_small(v);
            let w = map_word(&a.word, bt, &head_c, &ms)?;
            let mut old_moved: Vec<BV> = Vec::new();
            for x in &a.old {
                old_moved.push(self.move_small(x)?);
            }
            unpack(
                !bt,
                &Lift {
                    word: w,
                    old: old_moved,
                    high: f,
                },
            )?
        };
        if self.check {
            dc::least(!bt, &out)?;
            if dc::tree(!bt, &out)?.head != out {
                return Err("output is not a real head".to_string());
            }
            let mut left = Vec::new();
            for e in leaves(bt, h)? {
                left.push(self.move_small(&e)?);
            }
            if left != leaves(!bt, &out)? {
                return Err("support mismatch".to_string());
            }
        }
        self.cache.borrow_mut().insert(h.clone(), out.clone());
        Ok(out)
    }

    pub fn alphabet(
        &self,
        h: &BV,
        change: &dyn Fn(&BV) -> Result<BV, String>,
        resolve: &dyn Fn(bool, &BV) -> Result<BV, String>,
    ) -> Result<BV, String> {
        let bt = self.bt;
        let a = leaves(bt, h)?;
        let mut table1: HashMap<BV, BV> = HashMap::new();
        for (i, e) in a.iter().enumerate() {
            table1.insert(e.clone(), epsilon(bt, i as i64)?);
        }
        let z = rename(bt, h, &table1)?;
        let hz = self.head(&z, resolve)?;
        let mut table2: HashMap<BV, BV> = HashMap::new();
        for (i, e) in a.iter().enumerate() {
            table2.insert(epsilon(!bt, i as i64)?, change(e)?);
        }
        rename(!bt, &hz, &table2)
    }

    pub fn value(
        &self,
        x: &BV,
        resolve: &dyn Fn(bool, &BV) -> Result<BV, String>,
    ) -> Result<BV, String> {
        if super::budget::expired() {
            return Err(super::budget::exceeded());
        }
        if let Some(v) = self.value_cache.borrow().get(x).cloned() {
            return Ok(v);
        }
        let out = self.value_uncached(x, resolve)?;
        {
            let mut cache = self.value_cache.borrow_mut();
            if cache.len() >= 4096 {
                cache.clear();
            }
            cache.insert(x.clone(), out.clone());
        }
        Ok(out)
    }

    fn value_uncached(
        &self,
        x: &BV,
        resolve: &dyn Fn(bool, &BV) -> Result<BV, String>,
    ) -> Result<BV, String> {
        let bt = self.bt;
        if x.is_empty() {
            return Ok(if bt {
                BV::Bt(BtForest::new())
            } else {
                BV::Y(Vec::new())
            });
        }
        let a = ep::cnf(x, bt)?;
        if !matches!(a, Cnf::Atom(_)) {
            let vc = |e: &BV| self.value(e, resolve);
            return map_cnf(x, bt, &vc);
        }
        let t = if bt {
            x.clone()
        } else {
            BV::Y(strong_crown::open_crown(x.y(), self.check)?)
        };
        let w = dc::encode(bt, &t, self.check)?;
        let lower = |e: &BV| -> Result<BV, String> {
            if e >= x {
                return Err("ordinary leaf did not descend".to_string());
            }
            self.value(e, resolve)
        };
        let alpha = |h: &BV| self.alphabet(h, &lower, resolve);
        let r = map_word(&w, bt, &alpha, &lower)?;
        let y = dc::decode(!bt, &r, self.check)?;
        if bt {
            Ok(BV::Y(strong_crown::crown(y.y(), self.check)?))
        } else {
            Ok(y)
        }
    }
}
