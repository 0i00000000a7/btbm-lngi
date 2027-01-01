//! Minimal support of BT root blocks.

use super::bt::{copy_forest, key, prefix, word0, BtCol, BtForest, Key};
use super::embedding::limit_ref;
use crate::Big;
use std::collections::HashSet;

pub fn root() -> BtForest {
    BtForest(vec![Vec::new()])
}

pub fn move_block(f: &BtForest, r: i64, s: i64) -> BtForest {
    copy_forest(f, r, s - r, -1, &BtForest::new())
}

pub fn place(a: &BtForest, d: &BtForest) -> BtForest {
    let mut out = a.clone();
    let moved = move_block(d, 1, a.len() as i64);
    out.extend(moved);
    out
}

pub fn blocks(f: &BtForest) -> Result<Vec<BtForest>, String> {
    if f.is_empty() || !f[0].is_empty() || f[1..].iter().any(|c| c.is_empty()) {
        return Err("should be a single-root table".to_string());
    }
    let mut starts: Vec<usize> = f
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.is_empty() && c[0].0 == 0)
        .map(|(j, _)| j)
        .collect();
    starts.push(f.len());
    if f.len() > 1 && starts[0] != 1 {
        return Err("missing first root child".to_string());
    }
    let mut out = Vec::new();
    for w in starts.windows(2) {
        let i = w[0];
        let j = w[1];
        out.push(move_block(&BtForest(f[i..j].to_vec()), i as i64, 1));
    }
    Ok(out)
}

pub fn keys_col(c: &BtCol, t: i64) -> Vec<Key> {
    c.iter().map(|(_, h)| key(h, t)).collect()
}

pub fn cursor(src: &[Key], w: &[Key]) -> usize {
    let mut i = 0usize;
    let mut j = 0usize;
    while i < src.len() && j < w.len() {
        let a = &src[i];
        let b = &w[j];
        if a <= b {
            i += 1;
        }
        if a >= b {
            j += 1;
        }
    }
    i
}

pub fn append_key(mut w: Vec<Key>, a: Key) -> Vec<Key> {
    while !w.is_empty() && w[w.len() - 1] < a {
        w.pop();
    }
    w.push(a);
    w
}

pub fn legal(f: &BtForest, stack: &[BtCol], hosts: &[Option<Key>]) -> bool {
    let mut stack = stack.to_vec();
    let mut hosts = hosts.to_vec();
    let base = stack.len();
    for (i, c) in f.iter().enumerate() {
        let x = (base + i) as i64;
        if base > 0 && (c.is_empty() || c[0].0 < base as i64 - 1) {
            return false;
        }
        let mut query: Vec<Key> = Vec::new();
        let mut start = x - 1;
        let keys = keys_col(c, x);
        for (j, ((p, h), a)) in c.iter().zip(keys.iter()).enumerate() {
            if *p < 0 || *p >= x || (j > 0 && c[j - 1] < (*p, h.clone())) {
                return false;
            }
            if (*p as usize) < hosts.len() {
                if let Some(hp) = &hosts[*p as usize] {
                    if a >= hp {
                        return false;
                    }
                }
            }
            while start > *p {
                let b = &stack[start as usize];
                let k = cursor(&keys_col(b, start), &query);
                if k == b.len() || !(0 <= b[k].0 && b[k].0 < start) {
                    return false;
                }
                start = b[k].0;
            }
            if start != *p {
                return false;
            }
            if !h.is_empty() {
                let mut ns = stack.clone();
                ns.push(c.clone());
                let mut nh = hosts.clone();
                while nh.len() < x as usize {
                    nh.push(None);
                }
                nh.push(Some(a.clone()));
                if !legal(h, &ns, &nh) {
                    return false;
                }
            }
            start = *p;
            query = append_key(query, a.clone());
        }
        stack.push(c.clone());
    }
    true
}

fn positions(
    f: &BtForest,
    base: i64,
    address: &[usize],
    out: &mut Vec<(i64, BtCol, BtForest, Vec<usize>)>,
) {
    for (i, c) in f.iter().enumerate() {
        let t = base + i as i64;
        if !c.is_empty() {
            let mut addr = address.to_vec();
            addr.push(i);
            out.push((t, c.clone(), BtForest(f[i + 1..].to_vec()), addr));
        }
        for (j, (_, h)) in c.iter().enumerate() {
            if !h.is_empty() {
                let mut addr = address.to_vec();
                addr.push(i);
                addr.push(j);
                positions(h, t + 1, &addr, out);
            }
        }
    }
}

fn trace(f: &BtForest, address: &[usize]) -> (Vec<BtCol>, HashSet<usize>) {
    let mut stack: Vec<BtCol> = Vec::new();
    let mut active: HashSet<usize> = HashSet::new();
    let mut f = f.clone();
    let mut address = address.to_vec();
    while address.len() > 1 {
        let i = address[0];
        let k = address[1];
        for c in &f[..i] {
            stack.push(c.clone());
        }
        stack.push(f[i][..=k].to_vec());
        active.insert(stack.len() - 1);
        f = f[i][k].1.clone();
        address = address[2..].to_vec();
    }
    for c in &f[..address[0]] {
        stack.push(c.clone());
    }
    (stack, active)
}

fn parents(stack: &[BtCol], active: &HashSet<usize>, q0: i64, w: &[Key]) -> Vec<i64> {
    let mut out = Vec::new();
    let mut q = q0;
    loop {
        out.push(q);
        let col = &stack[q as usize];
        let src = keys_col(col, q);
        let slice = if active.contains(&(q as usize)) && !src.is_empty() {
            &src[..src.len() - 1]
        } else {
            &src[..]
        };
        let j = cursor(slice, w);
        if j == col.len() {
            return out;
        }
        q = col[j].0;
    }
}

fn cut(f: &BtForest, address: &[usize], k: usize, p: i64) -> BtForest {
    let i = address[0];
    let c = &f[i];
    if address.len() == 1 {
        let mut out = BtForest(f[..i].to_vec());
        let mut col = c[..k].to_vec();
        col.push((p, BtForest::new()));
        out.push(col);
        return out;
    }
    let j = address[1];
    let (a, h) = &c[j];
    let g = cut(h, &address[2..], k, p);
    let mut out = BtForest(f[..i].to_vec());
    let mut col = c[..j].to_vec();
    col.push((*a, g));
    out.push(col);
    out
}

fn kernel(v: &BtForest, address: &[usize], k: usize, p: i64, y: &BtForest) -> Option<BtForest> {
    let top = cut(v, address, k, p);
    let mut path: Vec<(i64, BtForest)> = vec![(0, top)];
    loop {
        let last = &path[path.len() - 1].1;
        let last_col = &last[last.len() - 1];
        let h = &last_col[last_col.len() - 1].1;
        if h.is_empty() {
            break;
        }
        let base = path[path.len() - 1].0;
        path.push((base + last.len() as i64, h.clone()));
    }
    let (start, f) = path[path.len() - 1].clone();
    let t = start + f.len() as i64 - 1;
    let last_col = &f[f.len() - 1];
    let query: BtCol = last_col[..last_col.len() - 1].to_vec();
    let level = path
        .iter()
        .enumerate()
        .filter(|(_, (a, _))| *a <= p)
        .map(|(i, _)| i)
        .max()?;
    let depth = path.len() - 1 - level;
    let (origin, frame) = path[level].clone();
    let col = &frame[(p - origin) as usize];
    let i = cursor(&keys_col(col, p), &keys_col(&query, t));
    let restore: BtCol = col[i..].to_vec();
    let body: BtForest = BtForest(frame[(p - origin + 1) as usize..].to_vec());
    let shift = t - p;
    let splice = copy_forest(y, p, shift, -1, &BtForest::new());
    if !body.is_empty() {
        let add: BtCol = restore
            .iter()
            .map(|(a, h)| (*a, copy_forest(h, p, shift, -1, &BtForest::new())))
            .collect();
        let mut first = query.clone();
        first.extend(add);
        let mut out = BtForest(vec![first]);
        out.extend(copy_forest(
            &body,
            p,
            shift,
            depth as i64,
            &splice,
        ));
        Some(out)
    } else {
        if restore.is_empty() {
            return None;
        }
        let (a, h) = restore[restore.len() - 1].clone();
        let add: BtCol = restore[..restore.len() - 1]
            .iter()
            .map(|(b, g)| (*b, copy_forest(g, p, shift, -1, &BtForest::new())))
            .collect();
        let mut col = query.clone();
        col.extend(add);
        col.push((a, copy_forest(&h, p, shift, depth as i64 - 1, &splice)));
        Some(BtForest(vec![col]))
    }
}

pub fn replace_last_pub(m: &BtForest, p: i64) -> BtForest {
    replace_last(m, p)
}

fn replace_last(m: &BtForest, p: i64) -> BtForest {
    let c = &m[m.len() - 1];
    let (q, h) = &c[c.len() - 1];
    let e = if !h.is_empty() {
        (*q, replace_last(h, p))
    } else {
        (p, BtForest::new())
    };
    let mut out = BtForest(m[..m.len() - 1].to_vec());
    let mut col = c[..c.len() - 1].to_vec();
    col.push(e);
    out.push(col);
    out
}

fn material(t: i64, tail: &BtForest) -> BtForest {
    let mut m = root();
    m.extend(copy_forest(tail, 0, -t, -1, &BtForest::new()));
    for (i, (_, _, p)) in word0(&m).iter().enumerate() {
        if *p < 0 {
            let pref = prefix(&m, (i + 1) as i64);
            return replace_last(&pref, 0);
        }
    }
    m
}

fn inspect(d: &BtForest, verify: bool) -> Result<Vec<(Vec<usize>, BtForest)>, String> {
    let mut v = root();
    v.extend(d.iter().cloned());
    if d.is_empty()
        || !d.iter().all(|c| !c.is_empty())
        || d[0][0].0 != 0
        || d[1..].iter().any(|c| c[0].0 == 0)
    {
        return Err("template must have exactly one root child tree".to_string());
    }
    if v >= *limit_ref() {
        return Err("root block reached the limit".to_string());
    }
    if !legal(&v, &[], &[]) {
        return Err("not legal after moving to first position".to_string());
    }
    if verify {
        let nword = word0(&v).len();
        for n in 2..nword {
            if !legal(&prefix(&v, n as i64), &[], &[]) {
                return Err(format!("compact prefix {n} not legal"));
            }
        }
    }
    let mut pos = Vec::new();
    positions(&v, 0, &[], &mut pos);
    let mut out = Vec::new();
    for (t, c, tail, address) in pos {
        let (stack, active) = trace(&v, &address);
        let mut w: Vec<Key> = Vec::new();
        let keys = keys_col(&c, t);
        for k in 0..=c.len() {
            if verify || k == c.len() {
                let start = if k > 0 { c[k - 1].0 } else { t - 1 };
                for p in parents(&stack, &active, start, &w) {
                    if k < c.len() && p <= c[k].0 {
                        break;
                    }
                    if p == 0 {
                        if !tail.is_empty() {
                            out.push((address.clone(), material(t, &tail)));
                        }
                    } else if verify {
                        let mut y = BtForest(vec![c.clone()]);
                        y.extend(tail.iter().cloned());
                        let larger = kernel(&v, &address, k, p, &y);
                        if larger.is_none() || larger.unwrap() <= y {
                            return Err(format!(
                                "internal payment not covered at {:?} slot {k} parent {p}",
                                address
                            ));
                        }
                    }
                }
            }
            if k < c.len() {
                w = append_key(w, keys[k].clone());
            }
        }
    }
    Ok(out)
}

pub fn floor(r: &BtForest, d: &BtForest) -> BtForest {
    let mut p = root();
    for e in blocks(r).unwrap_or_default() {
        if e < *d {
            break;
        }
        p = place(&p, &e);
    }
    p
}

#[derive(Clone, Debug)]
pub struct Support {
    pub block: BtForest,
    pub materials: Vec<(Vec<usize>, BtForest)>,
    pub greatest: BtForest,
    pub minimum: BtForest,
}

impl Support {
    pub fn witness(&self) -> BtForest {
        place(&self.minimum, &self.block)
    }
    pub fn allows(&self, a: &BtForest) -> bool {
        if !(a >= &self.minimum) {
            return false;
        }
        if *a == root() {
            return true;
        }
        match blocks(a) {
            Ok(b) => b.last().map(|x| *x >= self.block).unwrap_or(false),
            Err(_) => false,
        }
    }
}

pub fn analyze(d: &BtForest, verify: bool) -> Result<Support, String> {
    let materials = inspect(d, verify)?;
    let mut greatest = root();
    for (_, x) in &materials {
        if *x > greatest {
            greatest = x.clone();
        }
    }
    if greatest >= *limit_ref() {
        return Err("necessary internal material reached limit".to_string());
    }
    let minimum = floor(&greatest, d);
    Ok(Support {
        block: BtForest(d.to_vec()),
        materials,
        greatest,
        minimum,
    })
}

pub fn decompose(a: &BtForest) -> Result<Vec<Support>, String> {
    let mut prefix = root();
    let mut out = Vec::new();
    for d in blocks(a)? {
        let s = analyze(&d, true)?;
        if !s.allows(&prefix) {
            return Err("root block support or previous-block condition failed".to_string());
        }
        prefix = place(&prefix, &d);
        out.push(s);
    }
    if prefix != *a {
        return Err("root block references internal names of another root block".to_string());
    }
    Ok(out)
}
