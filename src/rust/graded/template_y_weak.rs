//! Whole weak regions relative to strong words on the omega-Y side.

use super::graft_y as gy;
use super::ordinal_y as oy;
use super::strong as st;
use super::wy;
use crate::Big;
use std::collections::{BTreeSet, HashMap};

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct WeakY<N> {
    pub owner: i64,
    pub name: N,
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum YItem<N> {
    Weak(WeakY<N>),
    Num(i64),
}

pub type YCode<N> = Vec<YItem<N>>;

pub trait NameToWord {
    fn to_word(&self) -> Option<Vec<Big>>;
}

impl NameToWord for Vec<Big> {
    fn to_word(&self) -> Option<Vec<Big>> {
        Some(self.clone())
    }
}
impl NameToWord for i64 {
    fn to_word(&self) -> Option<Vec<Big>> {
        None
    }
}

pub fn names<N: Clone>(g: &YCode<N>) -> Vec<N> {
    let mut out = Vec::new();
    for a in g {
        if let YItem::Weak(w) = a {
            out.push(w.name.clone());
        }
    }
    out
}

pub fn relabel<N: Eq + std::hash::Hash + Clone, M: Clone>(
    g: &YCode<N>,
    mapping: &HashMap<N, M>,
) -> YCode<M> {
    g.iter()
        .map(|a| match a {
            YItem::Weak(w) => YItem::Weak(WeakY {
                owner: w.owner,
                name: mapping[&w.name].clone(),
            }),
            YItem::Num(n) => YItem::Num(*n),
        })
        .collect()
}

pub fn thin_code(t: &[Big], check: bool) -> Result<YCode<Vec<Big>>, String> {
    if !st::legal(t) || (check && !st::standard(t)) {
        return Err("input must be a relative standard strong word".to_string());
    }
    let mut out: YCode<Vec<Big>> = Vec::new();
    out.push(YItem::Num(1));
    out.push(YItem::Num(2));
    let mut stack: Vec<Big> = vec![Big::from_u64(2)];
    let mut i = 2usize;
    while i < t.len() {
        while stack.last().map(|x| *x >= t[i]).unwrap_or(false) {
            stack.pop();
        }
        let m = stack.last().cloned().unwrap_or_else(Big::zero);
        if t[i] == m.add_u64(1) {
            let mut j = i + 1;
            while j < t.len() && t[j] > m {
                j += 1;
            }
            let mut z: Vec<Big> = vec![Big::one()];
            for x in &t[i..j] {
                z.push(x.sub(&m).add_u64(1));
            }
            out.push(YItem::Weak(WeakY {
                owner: m.to_i64().unwrap_or(0),
                name: z,
            }));
            i = j;
        } else {
            out.push(YItem::Num(t[i].to_i64().unwrap_or(0)));
            stack.push(t[i].clone());
            i += 1;
        }
    }
    Ok(out)
}

pub fn code(t: &[Big], check: bool) -> Result<YCode<Vec<Big>>, String> {
    let g = thin_code(t, check)?;
    let mut mapping: HashMap<Vec<Big>, Vec<Big>> = HashMap::new();
    for z in names(&g) {
        mapping.insert(z.clone(), oy::log_omega(&z)?);
    }
    Ok(relabel(&g, &mapping))
}

pub fn thin_build<N: Clone + Eq + std::hash::Hash + NameToWord>(
    g: &YCode<N>,
    mapping: Option<&HashMap<N, Vec<Big>>>,
) -> Result<Vec<Big>, String> {
    let mut w: Vec<Big> = Vec::new();
    for a in g {
        match a {
            YItem::Weak(weak) => {
                let z = match mapping {
                    Some(m) => m
                        .get(&weak.name)
                        .cloned()
                        .ok_or_else(|| "missing weak name".to_string())?,
                    None => weak
                        .name
                        .to_word()
                        .ok_or_else(|| "missing weak name".to_string())?,
                };
                if z.len() < 2 {
                    return Err("non-empty weak region cannot be emptied".to_string());
                }
                for x in &z[1..] {
                    w.push(x.add_u64((weak.owner - 1) as u64));
                }
            }
            YItem::Num(n) => w.push(Big::from_u64(*n as u64)),
        }
    }
    Ok(w)
}

fn thin_labels<N: Clone + Eq + std::hash::Hash + Ord + NameToWord>(
    g: &YCode<N>,
    mapping: Option<&HashMap<N, Vec<Big>>>,
    check: bool,
) -> Result<HashMap<N, Vec<Big>>, String> {
    let mut set = BTreeSet::new();
    for x in names(g) {
        set.insert(x);
    }
    let labels: Vec<N> = set.into_iter().collect();
    let mut v: Vec<Vec<Big>> = Vec::new();
    for x in &labels {
        let y = match mapping {
            Some(m) => m
                .get(x)
                .cloned()
                .ok_or_else(|| "missing weak name".to_string())?,
            None => x
                .to_word()
                .ok_or_else(|| "missing weak name".to_string())?,
        };
        v.push(y);
    }
    if v.iter().any(|t| t.is_empty()) || v.windows(2).any(|w| w[0] >= w[1]) {
        return Err("substitution must be strictly order-preserving and every letter non-empty".to_string());
    }
    if check && !v.iter().all(|t| wy::standard(t)) {
        return Err("actual letters must be ordinary standard words".to_string());
    }
    let mut out = HashMap::new();
    for (x, y) in labels.into_iter().zip(v.into_iter()) {
        out.insert(x, gy::thin_power(&y)?);
    }
    Ok(out)
}

pub fn build<N: Clone + Eq + std::hash::Hash + Ord + NameToWord>(
    g: &YCode<N>,
    mapping: Option<&HashMap<N, Vec<Big>>>,
) -> Result<Vec<Big>, String> {
    let labels = thin_labels(g, mapping, false)?;
    thin_build(g, Some(&labels))
}

pub fn finite_labels<N: Ord + Clone + std::hash::Hash>(words: &[&YCode<N>]) -> HashMap<N, Vec<Big>> {
    let mut set: BTreeSet<N> = BTreeSet::new();
    for w in words {
        for x in names(w) {
            set.insert(x);
        }
    }
    let mut out = HashMap::new();
    for (j, x) in set.into_iter().enumerate() {
        out.insert(x, vec![Big::one(); j + 1]);
    }
    out
}

pub fn finite_thin_labels<N: Ord + Clone + std::hash::Hash>(words: &[&YCode<N>]) -> HashMap<N, Vec<Big>> {
    let base = finite_labels(words);
    let mut out = HashMap::new();
    for (x, t) in base {
        let mut v = vec![Big::one()];
        for _ in 0..t.len() {
            v.push(Big::from_u64(2));
        }
        out.insert(x, v);
    }
    out
}

pub fn admissible<N: Clone + Eq + std::hash::Hash + Ord + NameToWord>(g: &YCode<N>) -> bool {
    let u = finite_thin_labels(&[g]);
    let w = match thin_build(g, Some(&u)) {
        Ok(w) => w,
        Err(_) => return false,
    };
    if !st::standard(&w) {
        return false;
    }
    match thin_code(&w, false) {
        Ok(tc) => tc == relabel(g, &u),
        Err(_) => false,
    }
}

pub fn compare<N: Clone + Eq + std::hash::Hash + Ord + NameToWord>(
    g: &YCode<N>,
    h: &YCode<N>,
) -> Result<i64, String> {
    let u = finite_thin_labels(&[g, h]);
    let x = thin_build(g, Some(&u))?;
    let y = thin_build(h, Some(&u))?;
    Ok(if x > y {
        1
    } else if x < y {
        -1
    } else {
        0
    })
}

pub fn thin_allows<N: Clone + Eq + std::hash::Hash + Ord + NameToWord>(
    g: &YCode<N>,
    mapping: Option<&HashMap<N, Vec<Big>>>,
    check: bool,
) -> Result<bool, String> {
    let mut set = BTreeSet::new();
    for x in names(g) {
        set.insert(x);
    }
    let labels: Vec<N> = set.into_iter().collect();
    let mut z: Vec<Vec<Big>> = Vec::new();
    for x in &labels {
        let y = match mapping {
            Some(m) => m
                .get(x)
                .cloned()
                .ok_or_else(|| "missing weak name".to_string())?,
            None => x
                .to_word()
                .ok_or_else(|| "missing weak name".to_string())?,
        };
        z.push(y);
    }
    if check
        && (!admissible(g)
            || z.iter().any(|t| t.len() < 2 || !gy::thin_standard(t))
            || z.windows(2).any(|w| w[0] >= w[1]))
    {
        return Ok(false);
    }
    let t = thin_build(g, mapping)?;
    Ok(z.is_empty() || z[z.len() - 1] < t)
}

pub fn realize<N: Clone + Eq + std::hash::Hash + Ord + NameToWord>(
    g: &YCode<N>,
    mapping: Option<&HashMap<N, Vec<Big>>>,
    check: bool,
) -> Result<Vec<Big>, String> {
    if check && !admissible(g) {
        return Err("finite realization or weak-region cut is invalid".to_string());
    }
    let labels = thin_labels(g, mapping, check)?;
    let t = thin_build(g, Some(&labels))?;
    if !labels.is_empty() && labels.values().max().unwrap() >= &t {
        return Err("actual strong word does not literally strictly cover each thin word".to_string());
    }
    Ok(t)
}

pub fn verify(t: &[Big]) -> bool {
    if !st::legal(t) {
        return false;
    }
    match thin_code(t, false) {
        Ok(g) => thin_allows(&g, None, true).unwrap_or(false),
        Err(_) => false,
    }
}
