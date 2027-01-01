//! Weak-region replacement and finite-support alphabet for single-root BT tables.

use super::bt::{copy_forest, BtForest};
use super::embedding::{bt_standard, limit_ref};
use super::template_support::{analyze, place};
use crate::Big;
use std::collections::{BTreeSet, HashMap};

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Weak<N> {
    pub parent: i64,
    pub name: N,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Item<N> {
    Weak(Weak<N>),
    Col(Vec<(i64, Vec<Item<N>>)>),
}

pub type Code<N> = Vec<Item<N>>;

pub trait NameToBt {
    fn to_bt(&self) -> Option<BtForest>;
}

impl NameToBt for BtForest {
    fn to_bt(&self) -> Option<BtForest> {
        Some(self.clone())
    }
}
impl NameToBt for i64 {
    fn to_bt(&self) -> Option<BtForest> {
        None
    }
}

pub fn code(f: &BtForest, stack: &[Option<i64>], n: i64) -> Code<BtForest> {
    let mut i = 0usize;
    let mut out: Code<BtForest> = Vec::new();
    let mut stack = stack.to_vec();
    let mut n = n;
    while i < f.len() {
        let c = &f[i];
        if c.len() == 1 && c[0].1.is_empty() {
            let p = c[0].0;
            let mut j = i + 1;
            while j < f.len() && !f[j].is_empty() && f[j][0].0 >= p {
                j += 1;
            }
            let mut w: BtForest = BtForest::new();
            for a in &f[i..j] {
                if *a == *c {
                    w.push(Vec::new());
                } else {
                    let moved = copy_forest(
                        &BtForest(vec![a.clone()]),
                        0,
                        -(stack.len() as i64),
                        -1,
                        &BtForest::new(),
                    );
                    w.push(moved[0].clone());
                }
            }
            let parent = stack[p as usize].expect("weak parent must be regular");
            out.push(Item::Weak(Weak { parent, name: w }));
            for _ in 0..(j - i) {
                stack.push(None);
            }
            i = j;
        } else {
            let mut ns = stack.clone();
            ns.push(Some(n));
            let mut col: Vec<(i64, Code<BtForest>)> = Vec::new();
            for (p, h) in c {
                col.push((stack[*p as usize].expect("parent must be regular"), code(h, &ns, n + 1)));
            }
            out.push(Item::Col(col));
            stack.push(Some(n));
            n += 1;
            i += 1;
        }
    }
    out
}

pub fn code0(f: &BtForest) -> Code<BtForest> {
    code(f, &[], 0)
}

pub fn names<N: Clone>(g: &Code<N>) -> Vec<N> {
    let mut out = Vec::new();
    for item in g {
        match item {
            Item::Weak(w) => out.push(w.name.clone()),
            Item::Col(c) => {
                for (_, h) in c {
                    out.extend(names(h));
                }
            }
        }
    }
    out
}

pub fn relabel<N: Eq + std::hash::Hash + Clone, M: Clone>(
    g: &Code<N>,
    mapping: &HashMap<N, M>,
) -> Code<M> {
    let mut out = Vec::new();
    for item in g {
        match item {
            Item::Weak(w) => out.push(Item::Weak(Weak {
                parent: w.parent,
                name: mapping[&w.name].clone(),
            })),
            Item::Col(c) => out.push(Item::Col(
                c.iter()
                    .map(|(p, h)| (*p, relabel(h, mapping)))
                    .collect(),
            )),
        }
    }
    out
}

pub fn build<N: Clone + Eq + std::hash::Hash + NameToBt>(
    g: &Code<N>,
    rename: Option<&HashMap<N, BtForest>>,
    stack: &[i64],
    n: i64,
) -> Result<BtForest, String> {
    let mut out: BtForest = BtForest::new();
    let mut stack = stack.to_vec();
    let mut n = n;
    for item in g {
        match item {
            Item::Weak(w) => {
                let word = match rename {
                    Some(m) => m
                        .get(&w.name)
                        .cloned()
                        .ok_or_else(|| "missing weak name".to_string())?,
                    None => w
                        .name
                        .to_bt()
                        .ok_or_else(|| "missing weak name".to_string())?,
                };
                if word.is_empty() {
                    return Err("non-empty weak region cannot be replaced by an empty table".to_string());
                }
                let p = stack[w.parent as usize];
                for a in &word {
                    if a.is_empty() {
                        out.push(vec![(p, BtForest::new())]);
                    } else {
                        let moved = copy_forest(
                            &BtForest(vec![a.clone()]),
                            0,
                            n,
                            -1,
                            &BtForest::new(),
                        );
                        out.push(moved[0].clone());
                    }
                }
                n += word.len() as i64;
            }
            Item::Col(c) => {
                let mut ns = stack.clone();
                ns.push(n);
                let mut col: Vec<(i64, BtForest)> = Vec::new();
                for (p, h) in c {
                    col.push((stack[*p as usize], build(h, rename, &ns, n + 1)?));
                }
                out.push(col);
                stack.push(n);
                n += 1;
            }
        }
    }
    Ok(out)
}

pub fn finite_labels<N: Ord + std::hash::Hash + Clone>(words: &[&Code<N>]) -> HashMap<N, BtForest> {
    let mut vs: BTreeSet<N> = BTreeSet::new();
    for g in words {
        for v in names(g) {
            vs.insert(v);
        }
    }
    let mut out = HashMap::new();
    for (i, v) in vs.into_iter().enumerate() {
        let mut f: BtForest = BtForest::new();
        for _ in 0..=i {
            f.push(Vec::new());
        }
        out.insert(v, f);
    }
    out
}

pub fn compare<N: Clone + Eq + std::hash::Hash + Ord + NameToBt>(
    g: &Code<N>,
    h: &Code<N>,
) -> Result<i64, String> {
    let s = finite_labels(&[g, h]);
    let x = build(g, Some(&s), &[], 0)?;
    let y = build(h, Some(&s), &[], 0)?;
    Ok(if x > y {
        1
    } else if x < y {
        -1
    } else {
        0
    })
}

pub fn admissible<N: Clone + Eq + std::hash::Hash + Ord + NameToBt>(g: &Code<N>) -> Result<bool, String> {
    let s = finite_labels(&[g]);
    let t = build(g, Some(&s), &[], 0)?;
    Ok(!t.is_empty()
        && t[0].is_empty()
        && t[1..].iter().all(|c| !c.is_empty())
        && bt_standard(&t)
        && code0(&t) == relabel(g, &s))
}

pub fn realize<N: Clone + Eq + std::hash::Hash + Ord + NameToBt>(
    g: &Code<N>,
    mapping: Option<&HashMap<N, BtForest>>,
    check: bool,
) -> Result<BtForest, String> {
    let mut labels = BTreeSet::new();
    for v in names(g) {
        labels.insert(v);
    }
    let labels: Vec<N> = labels.into_iter().collect();
    let mut vs: Vec<BtForest> = Vec::new();
    for v in &labels {
        let x = match mapping {
            Some(m) => m
                .get(v)
                .cloned()
                .ok_or_else(|| "missing weak name".to_string())?,
            None => v
                .to_bt()
                .ok_or_else(|| "missing weak name".to_string())?,
        };
        vs.push(x);
    }
    if vs.windows(2).any(|w| w[0] >= w[1]) || vs.iter().any(|x| x.is_empty()) {
        return Err("weak region names must be strictly order-preserving and non-empty".to_string());
    }
    if check {
        if !admissible(g)? || !vs.iter().all(bt_standard) {
            return Err("abstract code or one of the letters is not standard".to_string());
        }
    }
    let t = build(g, mapping, &[], 0)?;
    if t >= *limit_ref() || (!vs.is_empty() && vs[vs.len() - 1] >= t) {
        return Err("after reconstruction, support is not strictly covered or the total bound is reached".to_string());
    }
    Ok(t)
}

pub fn root_letter<N: Clone + Eq + std::hash::Hash + Ord + NameToBt>(g: &Code<N>) -> bool {
    if g.len() < 2 {
        return false;
    }
    match &g[0] {
        Item::Col(c) if c.is_empty() => {}
        _ => return false,
    }
    if matches!(g[1], Item::Weak(_)) {
        return false;
    }
    let s = finite_labels(&[g]);
    let t = match build(g, Some(&s), &[], 0) {
        Ok(t) => t,
        Err(_) => return false,
    };
    let tail = BtForest(t[1..].to_vec());
    if analyze(&tail, true).is_err() {
        return false;
    }
    code0(&t) == relabel(g, &s)
}

pub fn strong_letter(d: &BtForest) -> Result<Code<BtForest>, String> {
    if d.is_empty()
        || d[0].is_empty()
        || (d[0].len() == 1 && d[0][0].1.is_empty())
    {
        return Err("block head is not a strong column".to_string());
    }
    let mut f: BtForest = BtForest::new();
    f.push(Vec::new());
    f.extend(d.iter().cloned());
    Ok(code0(&f))
}

pub fn anchor<N: Clone + Eq + std::hash::Hash + Ord + NameToBt>(
    g: &Code<N>,
    mapping: Option<&HashMap<N, BtForest>>,
    check: bool,
) -> Result<(BtForest, BtForest), String> {
    let mut labels = BTreeSet::new();
    for v in names(g) {
        labels.insert(v);
    }
    let labels: Vec<N> = labels.into_iter().collect();
    let mut vs: Vec<BtForest> = Vec::new();
    for v in &labels {
        let x = match mapping {
            Some(m) => m
                .get(v)
                .cloned()
                .ok_or_else(|| "missing weak name".to_string())?,
            None => v
                .to_bt()
                .ok_or_else(|| "missing weak name".to_string())?,
        };
        vs.push(x);
    }
    if vs.windows(2).any(|w| w[0] >= w[1]) || vs.iter().any(|x| x.is_empty()) {
        return Err("name substitution must be strictly order-preserving and non-empty".to_string());
    }
    if check && (!root_letter(g) || !vs.iter().all(bt_standard)) {
        return Err("strong root block or name is invalid".to_string());
    }
    let fl = finite_labels(&[g]);
    let small = build(g, Some(&fl), &[], 0)?;
    let small_tail = BtForest(small[1..].to_vec());
    let mut bound = analyze(&small_tail, true)?.witness();
    for v in &vs {
        if *v > bound {
            bound = v.clone();
        }
    }
    let full = build(g, mapping, &[], 0)?;
    let tail = BtForest(full[1..].to_vec());
    let mut n = 0i64;
    loop {
        let a = super::bt::bt_step(limit_ref(), n)?;
        if a > bound {
            return Ok((a.clone(), place(&a, &tail)));
        }
        n += 1;
    }
}

pub fn _unused(_: &Big) {}
