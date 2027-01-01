//! Split weak-region names into Cantor normal forms with epsilon leaves.

use super::blocks;
use super::bt::{BtForest, BtCol};
use super::fan_epsilon as fe;
use super::normal_y;
use super::ordinal_y as oy;
use super::strong as st;
use super::template_weak as tw;
use super::template_y_weak as yy;
use super::val::BV;
use super::wy;
use crate::Big;
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum NameVal {
    Bv(BV),
    Int(i64),
}

impl NameVal {
    pub fn bv(&self) -> Option<&BV> {
        match self {
            NameVal::Bv(b) => Some(b),
            NameVal::Int(_) => None,
        }
    }
    pub fn from_bv(b: BV) -> NameVal {
        NameVal::Bv(b)
    }
    pub fn int(i: i64) -> NameVal {
        NameVal::Int(i)
    }
}

impl tw::NameToBt for Cnf {
    fn to_bt(&self) -> Option<BtForest> {
        None
    }
}
impl yy::NameToWord for Cnf {
    fn to_word(&self) -> Option<Vec<Big>> {
        None
    }
}
impl tw::NameToBt for BV {
    fn to_bt(&self) -> Option<BtForest> {
        match self {
            BV::Bt(b) => Some(b.clone()),
            _ => None,
        }
    }
}
impl yy::NameToWord for BV {
    fn to_word(&self) -> Option<Vec<Big>> {
        match self {
            BV::Y(y) => Some(y.clone()),
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Cnf {
    Atom(NameVal),
    List(Vec<Cnf>),
}

impl Cnf {
    pub fn atom_bv(b: BV) -> Cnf {
        Cnf::Atom(NameVal::Bv(b))
    }
    pub fn atom_int(i: i64) -> Cnf {
        Cnf::Atom(NameVal::Int(i))
    }
}

pub fn compare_cnf(x: &Cnf, y: &Cnf) -> i64 {
    if let (Cnf::Atom(a), Cnf::Atom(b)) = (x, y) {
        return if a > b {
            1
        } else if a < b {
            -1
        } else {
            0
        };
    }
    let a: Vec<&Cnf> = match x {
        Cnf::Atom(_) => vec![x],
        Cnf::List(v) => v.iter().collect(),
    };
    let b: Vec<&Cnf> = match y {
        Cnf::Atom(_) => vec![y],
        Cnf::List(v) => v.iter().collect(),
    };
    for (u, v) in a.iter().zip(b.iter()) {
        let c = compare_cnf(u, v);
        if c != 0 {
            return c;
        }
    }
    if a.len() > b.len() {
        1
    } else if a.len() < b.len() {
        -1
    } else {
        0
    }
}

pub fn valid_cnf(t: &Cnf) -> bool {
    match t {
        Cnf::Atom(_) => true,
        Cnf::List(v) => {
            !(v.len() == 1 && matches!(v[0], Cnf::Atom(_)))
                && v.iter().all(valid_cnf)
                && v.windows(2).all(|w| compare_cnf(&w[0], &w[1]) >= 0)
        }
    }
}

pub fn leaves(t: &Cnf) -> Vec<NameVal> {
    let mut out = Vec::new();
    fn rec(t: &Cnf, out: &mut Vec<NameVal>) {
        match t {
            Cnf::Atom(a) => out.push(a.clone()),
            Cnf::List(v) => {
                for x in v {
                    rec(x, out);
                }
            }
        }
    }
    rec(t, &mut out);
    out
}

pub fn leaves_bv(t: &Cnf) -> Result<Vec<BV>, String> {
    leaves(t)
        .into_iter()
        .map(|x| match x {
            NameVal::Bv(b) => Ok(b),
            NameVal::Int(_) => Err("expected BV atom".to_string()),
        })
        .collect()
}

pub fn rename_cnf(t: &Cnf, mapping: &HashMap<BV, i64>) -> Cnf {
    match t {
        Cnf::Atom(NameVal::Bv(b)) => Cnf::Atom(NameVal::Int(mapping[b])),
        Cnf::Atom(NameVal::Int(i)) => Cnf::Atom(NameVal::Int(*i)),
        Cnf::List(v) => Cnf::List(v.iter().map(|x| rename_cnf(x, mapping)).collect()),
    }
}

pub fn cnf(v: &BV, bt: bool) -> Result<Cnf, String> {
    let mut exps: Vec<Cnf> = Vec::new();
    if !bt {
        let w = v.y();
        let chunks = blocks::split_y(w, false)?;
        for t in chunks {
            let thin = oy::thin(&t)?;
            let a = if oy::log_digits(&thin) == thin {
                t.clone()
            } else {
                fe::log_y(&t)?
            };
            if a == t {
                exps.push(Cnf::atom_bv(BV::Y(t)));
            } else {
                if a > t {
                    return Err("omega logarithm did not decrease".to_string());
                }
                exps.push(cnf(&BV::Y(a), false)?);
            }
        }
    } else {
        let chunks = blocks::split_bt(v.bt(), false)?;
        for t in chunks {
            let a = fe::log_bt(&t, false)?;
            if a == t {
                exps.push(Cnf::atom_bv(BV::Bt(t)));
            } else {
                if a > t {
                    return Err("omega logarithm did not decrease".to_string());
                }
                exps.push(cnf(&BV::Bt(a), true)?);
            }
        }
    }
    if exps.len() == 1 && matches!(exps[0], Cnf::Atom(_)) {
        Ok(exps.remove(0))
    } else {
        Ok(Cnf::List(exps))
    }
}

pub fn restore_cnf(
    t: &Cnf,
    bt: bool,
    mapping: Option<&HashMap<NameVal, BV>>,
) -> Result<BV, String> {
    match t {
        Cnf::Atom(a) => match mapping {
            Some(m) => m
                .get(a)
                .cloned()
                .ok_or_else(|| "missing epsilon leaf".to_string()),
            None => match a {
                NameVal::Bv(b) => Ok(b.clone()),
                NameVal::Int(_) => Err("missing epsilon leaf".to_string()),
            },
        },
        Cnf::List(v) => {
            let mut out: Vec<BV> = Vec::new();
            for z in v {
                let val = restore_cnf(z, bt, mapping)?;
                if matches!(z, Cnf::Atom(_)) {
                    out.push(val);
                } else if !bt {
                    out.push(BV::Y(oy::exp_omega(val.y())?));
                } else {
                    out.push(BV::Bt(fe::exp_bt(val.bt(), false)?));
                }
            }
            if !bt {
                let words: Vec<Vec<Big>> = out.iter().map(|x| x.y().clone()).collect();
                Ok(BV::Y(blocks::pack_y(&words)))
            } else {
                let forests: Vec<BtForest> = out.iter().map(|x| x.bt().clone()).collect();
                Ok(BV::Bt(blocks::pack_bt(&forests)))
            }
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum EpCode<N> {
    Bt(tw::Code<N>),
    Y(yy::YCode<N>),
}

pub fn ep_names<N: Clone>(g: &EpCode<N>) -> Vec<N> {
    match g {
        EpCode::Bt(c) => tw::names(c),
        EpCode::Y(c) => yy::names(c),
    }
}

pub fn ep_relabel<N: Eq + std::hash::Hash + Clone, M: Clone>(
    g: &EpCode<N>,
    mapping: &HashMap<N, M>,
) -> EpCode<M> {
    match g {
        EpCode::Bt(c) => EpCode::Bt(tw::relabel(c, mapping)),
        EpCode::Y(c) => EpCode::Y(yy::relabel(c, mapping)),
    }
}

fn unique_names<N: Clone + Eq + std::hash::Hash>(g: &EpCode<N>) -> Vec<N> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for x in ep_names(g) {
        if seen.insert(x.clone()) {
            out.push(x);
        }
    }
    out
}

pub fn code(t: &BV, bt: bool) -> Result<EpCode<Cnf>, String> {
    if !bt {
        let y = t.y();
        if y.len() < 3 || !st::standard(y) {
            return Err("need a nontrivial relative standard strong word".to_string());
        }
        let g = yy::code(y, true)?;
        let mut mapping: HashMap<Vec<Big>, Cnf> = HashMap::new();
        for v in yy::names(&g) {
            mapping.insert(v.clone(), cnf(&BV::Y(v), false)?);
        }
        Ok(EpCode::Y(yy::relabel(&g, &mapping)))
    } else {
        let b = t.bt();
        if !super::embedding::bt_standard(b) || !fe::is_epsilon(b) {
            return Err("need a true standard BT epsilon number".to_string());
        }
        let g = tw::code0(b);
        let mut mapping: HashMap<BtForest, Cnf> = HashMap::new();
        for v in tw::names(&g) {
            mapping.insert(v.clone(), cnf(&BV::Bt(v), true)?);
        }
        Ok(EpCode::Bt(tw::relabel(&g, &mapping)))
    }
}

pub fn support(g: &EpCode<Cnf>, bt: bool) -> Result<Vec<NameVal>, String> {
    let mut set: BTreeSet<NameVal> = BTreeSet::new();
    for v in ep_names(g) {
        for z in leaves(&v) {
            set.insert(z);
        }
    }
    let _ = bt;
    Ok(set.into_iter().collect())
}

pub fn support_bv(g: &EpCode<Cnf>, bt: bool) -> Result<Vec<BV>, String> {
    support(g, bt)?
        .into_iter()
        .map(|x| match x {
            NameVal::Bv(b) => Ok(b),
            NameVal::Int(_) => Err("expected BV support".to_string()),
        })
        .collect()
}

pub fn build(
    g: &EpCode<Cnf>,
    bt: bool,
    mapping: Option<&HashMap<NameVal, BV>>,
) -> Result<BV, String> {
    let mut words: HashMap<Cnf, BV> = HashMap::new();
    for v in unique_names(g) {
        let w = restore_cnf(&v, bt, mapping)?;
        words.insert(v, w);
    }
    let mapped = ep_relabel(g, &words);
    if !bt {
        if let EpCode::Y(c) = mapped {
            let w = yy::build(&c, None)?;
            return Ok(BV::Y(w));
        }
        return Err("side mismatch".to_string());
    } else {
        if let EpCode::Bt(c) = mapped {
            let f = tw::build(&c, None, &[], 0)?;
            return Ok(BV::Bt(f));
        }
        return Err("side mismatch".to_string());
    }
}

fn ranked(
    bt: bool,
    words: &[&EpCode<Cnf>],
) -> Result<Vec<EpCode<i64>>, String> {
    let mut vs: Vec<Cnf> = Vec::new();
    let mut seen: HashSet<Cnf> = HashSet::new();
    for g in words {
        for v in ep_names(g) {
            if seen.insert(v.clone()) {
                vs.push(v);
            }
        }
    }
    if vs.iter().any(|v| matches!(v, Cnf::List(l) if l.is_empty()))
        || !vs.iter().all(valid_cnf)
    {
        return Err("weak region must have a nonzero standard epsilon-leaf normal form".to_string());
    }
    vs.sort_by(|a, b| compare_cnf(a, b).cmp(&0));
    let mut tab: HashMap<Cnf, i64> = HashMap::new();
    for (j, v) in vs.into_iter().enumerate() {
        tab.insert(v, (j + 1) as i64);
    }
    Ok(words.iter().map(|g| ep_relabel(g, &tab)).collect())
}

pub fn admissible(g: &EpCode<Cnf>, bt: bool) -> bool {
    let h = match ranked(bt, &[g]) {
        Ok(v) => v.into_iter().next().unwrap(),
        Err(_) => return false,
    };
    if !bt {
        if let EpCode::Y(ref c) = g {
            if c.len() <= 2 {
                return false;
            }
        } else {
            return false;
        }
        if let EpCode::Y(ref c) = h {
            return yy::admissible(c);
        }
        false
    } else {
        if let EpCode::Bt(ref c) = h {
            if c.iter().any(|item| {
                matches!(item, tw::Item::Weak(w) if w.parent == 0)
            }) {
                return false;
            }
        } else {
            return false;
        }
        if let EpCode::Bt(ref c) = g {
            if c.len() <= 1 {
                return false;
            }
        } else {
            return false;
        }
        if let EpCode::Bt(ref c) = h {
            return tw::admissible(c).unwrap_or(false);
        }
        false
    }
}

pub fn compare(g: &EpCode<Cnf>, h: &EpCode<Cnf>, bt: bool) -> Result<i64, String> {
    let r = ranked(bt, &[g, h])?;
    if bt {
        match (&r[0], &r[1]) {
            (EpCode::Bt(a), EpCode::Bt(b)) => tw::compare(a, b),
            _ => Err("side mismatch".to_string()),
        }
    } else {
        match (&r[0], &r[1]) {
            (EpCode::Y(a), EpCode::Y(b)) => yy::compare(a, b),
            _ => Err("side mismatch".to_string()),
        }
    }
}

pub fn epsilon(j: i64, bt: bool) -> Result<BV, String> {
    if j < 0 {
        return Err("index must be a natural number".to_string());
    }
    if !bt {
        let mut w = st::base_word();
        for _ in 0..=j {
            w.push(Big::from_u64(4));
        }
        Ok(BV::Y(normal_y::normalize(&w).map_err(|e| e.to_string())?))
    } else {
        let mut r = fe::root_forest();
        for _ in 0..=j {
            r.extend(fe::strong_forest());
        }
        Ok(BV::Bt(r))
    }
}

pub fn finite_leaves(
    g: &EpCode<Cnf>,
    bt: bool,
) -> Result<HashMap<NameVal, BV>, String> {
    let xs = support(g, bt)?;
    let mut out = HashMap::new();
    for (j, x) in xs.into_iter().enumerate() {
        out.insert(x, epsilon(j as i64, bt)?);
    }
    Ok(out)
}

fn is_epsilon(v: &BV, bt: bool) -> bool {
    if !bt {
        let y = v.y();
        !y.is_empty()
            && wy::standard(y)
            && !y[1..].iter().any(|x| *x == Big::one())
            && fe::log_y(y).map(|z| z == y.to_vec()).unwrap_or(false)
    } else {
        super::embedding::bt_standard(v.bt()) && fe::is_epsilon(v.bt())
    }
}

pub fn realize(
    g: &EpCode<Cnf>,
    bt: bool,
    mapping: Option<&HashMap<NameVal, BV>>,
    check: bool,
) -> Result<BV, String> {
    if check && !admissible(g, bt) {
        return Err("finite realization is invalid".to_string());
    }
    let xs = support(g, bt)?;
    let mut vs: Vec<BV> = Vec::new();
    for x in &xs {
        let v = match mapping {
            Some(m) => m
                .get(x)
                .cloned()
                .ok_or_else(|| "missing epsilon leaf".to_string())?,
            None => match x {
                NameVal::Bv(b) => b.clone(),
                NameVal::Int(_) => return Err("missing epsilon leaf".to_string()),
            },
        };
        vs.push(v);
    }
    if vs.windows(2).any(|w| w[0] >= w[1]) {
        return Err("epsilon-leaf substitution must be strictly order-preserving".to_string());
    }
    if check && !vs.iter().all(|v| is_epsilon(v, bt)) {
        return Err("given letter is not a standard epsilon number".to_string());
    }
    let t = build(g, bt, mapping)?;
    if bt && t.bt() >= super::embedding::limit_ref() {
        return Err("reconstruction exceeds the BT upper bound".to_string());
    }
    if !vs.is_empty() {
        let last = &vs[vs.len() - 1];
        let cmp = if !bt {
            let marker = st::form(last.y(), false)?;
            marker >= t.y().to_vec()
        } else {
            let marker = last.bt().clone();
            marker >= *t.bt()
        };
        if cmp {
            return Err("the whole term does not strictly cover the largest epsilon leaf".to_string());
        }
    }
    Ok(t)
}

pub fn rename_cnf_bv(t: &Cnf, mapping: &HashMap<BV, i64>) -> Cnf {
    rename_cnf(t, mapping)
}

pub fn _unused(_: &BtCol) {}
