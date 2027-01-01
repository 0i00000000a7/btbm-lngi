//! Global keys using only the rank of the actual second-row parent chain.

use super::bt::{Idx, Key};
use super::graded_coordinates as co;
use super::graded_letters_caps as g;
use super::pulse_caps as pc;
use super::wy;

pub type Chains = Vec<Option<Vec<i64>>>;

pub fn root_chains() -> Chains {
    vec![Some(vec![0])]
}

pub fn next_chain(
    c: &super::bt::BtCol,
    chains: &[Option<Vec<i64>>],
    active: bool,
) -> Option<Vec<i64>> {
    if !active {
        return None;
    }
    let p = if !c[0].1.is_empty() {
        c[0].0
    } else {
        c[1].0
    };
    let prev = chains[p as usize].as_ref()?;
    let mut out = prev.clone();
    out.push(chains.len() as i64);
    Some(out)
}

pub fn encode(h: &Key, early: &[i64]) -> Key {
    if h.0.is_empty() {
        return Key(Vec::new());
    }
    let mut names = std::collections::HashMap::new();
    for (i, z) in early.iter().enumerate() {
        names.insert(*z, i as i64);
    }
    let mut f = |idx: &Idx| -> Idx {
        let v = match idx {
            Idx::Int(v) => *v,
            Idx::Pair(a, _) => *a,
        };
        match names.get(&v) {
            Some(i) => Idx::Int(*i),
            None => panic!("missing early name"),
        }
    };
    co::remap(h, &mut f)
}

pub fn local(key: &[Key], early: &[i64]) -> Option<Vec<Key>> {
    let mut out = Vec::new();
    for h in key {
        let mut f = |idx: &Idx| -> Idx {
            let v = match idx {
                Idx::Int(v) => *v,
                Idx::Pair(a, _) => *a,
            };
            if v < 0 || v as usize >= early.len() {
                return Idx::Int(i64::MIN);
            }
            Idx::Int(early[v as usize])
        };
        let mut bad = false;
        let mapped = {
            let mut f2 = |idx: &Idx| -> Idx {
                let v = match idx {
                    Idx::Int(v) => *v,
                    Idx::Pair(a, _) => *a,
                };
                if v < 0 || v as usize >= early.len() {
                    bad = true;
                    return Idx::Int(0);
                }
                Idx::Int(early[v as usize])
            };
            co::remap(h, &mut f2)
        };
        let _ = &mut f;
        if bad {
            return None;
        }
        out.push(mapped);
    }
    Some(out)
}

pub fn has(c: &super::bt::BtCol, chains: &[Option<Vec<i64>>]) -> bool {
    for (i, (p, h)) in c.iter().enumerate() {
        if !h.is_empty() || i == 2 {
            return chains[*p as usize].is_some();
        }
    }
    false
}

pub fn columns(t: &super::bt::BtForest, chains: &[Option<Vec<i64>>]) -> Vec<(Vec<i64>, super::bt::BtCol)> {
    let mut out = Vec::new();
    let mut chains = chains.to_vec();
    for c in t.iter() {
        let z = chains.len();
        let path = next_chain(c, &chains, has(c, &chains));
        chains.push(path.clone());
        if let Some(p) = path {
            out.push((p, c.clone()));
        }
        for (_, h) in c.iter() {
            if !h.is_empty() {
                out.extend(columns(h, &chains));
            }
        }
    }
    out
}

pub fn keys(t: &super::bt::BtForest, chains: &[Option<Vec<i64>>]) -> Vec<pc::Grade> {
    let mut out = Vec::new();
    for (path, c) in columns(t, chains) {
        let early = path[..path.len() - 1].to_vec();
        let mut a: pc::Grade = Vec::new();
        let last = *path.last().unwrap();
        for (_, v) in c.iter() {
            let p = encode(&pc::price(v, last), &early);
            a = pc::raise_grade(&a, p);
            out.push(a.clone());
            let (d, h) = g::split(&a[a.len() - 1]);
            if !h.0.is_empty() && h.0[0].len() >= 2 {
                out.push(pc::raise_grade(
                    &a[..a.len() - 1],
                    g::l_key(d as i64 + 1),
                ));
            }
        }
    }
    out
}

pub fn wave(
    t: &super::bt::BtForest,
    stack: &[Option<g::Row>],
    h: &pc::Grade,
    chains: &[Option<Vec<i64>>],
    back: bool,
    read: &g::ReadFn,
) -> super::bt::BtForest {
    if t.is_empty() {
        return t.clone();
    }
    let mut out: Vec<super::bt::BtCol> = Vec::new();
    let base = stack.len();
    let mut stack = stack.to_vec();
    let mut cur = t.clone();
    let mut chains_local = chains.to_vec();
    let mut i = 0usize;
    while i < cur.len() {
        let z = stack.len() as i64;
        let c = cur[i].clone();
        let active = pc::active(&c, &stack);
        let path = next_chain(&c, &chains_local, active);
        chains_local.push(path.clone());
        let v = if c.iter().any(|(_, hh)| !hh.is_empty()) {
            let mut sub = stack.clone();
            sub.push(if active { Some(g::root_row()) } else { None });
            let mut col = super::bt::BtCol::new();
            for (p, hh) in c.iter() {
                if !hh.is_empty() {
                    col.push((*p, wave(hh, &sub, h, &chains_local, back, read)));
                } else {
                    col.push((*p, hh.clone()));
                }
            }
            col
        } else {
            c.clone()
        };
        out.push(v.clone());
        let row = if active {
            read(if back { &c } else { &v }, z, &stack)
        } else {
            None
        };
        stack.push(row.clone());
        if back {
            if let Some(p) = &path {
                let key = local(h, &p[..p.len() - 1]);
                if let Some(k) = key {
                    cur = g::action(&cur, i, z, &k, row.as_ref(), &stack, true);
                }
            }
        }
        i += 1;
    }
    let mut z = super::bt::BtForest(out);
    if !back {
        for i in (0..z.len()).rev() {
            let q = base + i;
            let path = match &chains_local[q] {
                Some(p) => p,
                None => continue,
            };
            let key = local(h, &path[..path.len() - 1]);
            if let Some(k) = key {
                z = g::action(&z, i, q as i64, &k, stack[q].as_ref(), &stack, false);
            }
        }
    }
    z
}

pub fn once(
    t: &super::bt::BtForest,
    h: &pc::Grade,
    back: bool,
    read: &g::ReadFn,
) -> super::bt::BtForest {
    let key = local(h, &[]);
    let mut t = t.clone();
    if back {
        if let Some(k) = &key {
            t = g::action(
                &t,
                0,
                0,
                k,
                Some(&g::root_row()),
                &[Some(g::root_row())],
                true,
            );
        }
    }
    let mut z = super::bt::BtForest(vec![Vec::new()]);
    z.extend(wave(
        &super::bt::BtForest(t[1..].to_vec()),
        &[Some(g::root_row())],
        h,
        &root_chains(),
        back,
        read,
    ));
    if !back {
        if let Some(k) = &key {
            z = g::action(
                &z,
                0,
                0,
                k,
                Some(&g::root_row()),
                &[Some(g::root_row())],
                false,
            );
        }
    }
    z
}

pub fn once_tiers(
    t: &super::bt::BtForest,
    h: &pc::Grade,
    back: bool,
    read: &g::ReadFn,
) -> super::bt::BtForest {
    super::graded_tiers::once(t, h, back, read)
}

pub fn keys_tiers(t: &super::bt::BtForest) -> Vec<pc::Grade> {
    super::graded_tiers::keys(t)
}

pub fn _unused(_w: &wy::Word) {}
