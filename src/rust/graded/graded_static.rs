//! High-level static transforms driven only by actual columns and cumulative prices.

use super::bt::{copy_forest, BtCol, BtForest, Key};
use super::graded_letters_caps as g;
use super::graded_named as names;
use super::move_caps::{end, first};
use super::pulse_caps as pc;
use std::collections::HashSet;

#[derive(Clone, Debug)]
pub struct Data {
    pub grade: pc::Grade,
    pub mark: Option<(i64, pc::Grade, Vec<(i64, Key)>)>,
}

impl Data {
    pub fn open(&self) -> bool {
        self.mark.is_none()
    }
}

pub fn root_data() -> Data {
    Data {
        grade: pc::base(),
        mark: None,
    }
}

pub fn fine(p: i64, w: &pc::Grade) -> bool {
    for (i, h) in w.iter().enumerate() {
        if g::earlier(h, p) {
            continue;
        }
        let (d, _) = g::split(h);
        if *h > g::ref_key(p, d as i64) {
            return true;
        }
        let n = w.len() - i - 1;
        return n > 1
            || (n == 1
                && (w[w.len() - 1].0.is_empty()
                    || !g::split(&w[w.len() - 1]).1 .0.is_empty()));
    }
    false
}

pub fn line(c: &[(i64, BtForest)], z: i64) -> Data {
    if c.is_empty() {
        return root_data();
    }
    let mut mark = None;
    let mut last_w = pc::Grade::new();
    for (i, ((p, _), w)) in c.iter().zip(pc::weights(c, z).into_iter()).enumerate() {
        if mark.is_none() && fine(*p, &w) {
            mark = Some((*p, w.clone(), g::data(&c[i + 1..], z)));
        }
        last_w = w;
    }
    Data {
        grade: last_w,
        mark,
    }
}

pub fn port(c: &[(i64, BtForest)], z: i64, s: &pc::Grade) -> Option<Vec<(i64, Key)>> {
    if s.as_slice() <= pc::base().as_slice() {
        return None;
    }
    for (i, w) in pc::weights(c, z).into_iter().enumerate() {
        if w == *s {
            return None;
        }
        if w.as_slice() > s.as_slice() {
            return if fine(c[i].0, s) {
                Some(g::data(&c[i..], z))
            } else {
                None
            };
        }
    }
    Some(Vec::new())
}

pub fn append(a: &[Option<Vec<i64>>], c: &BtCol) -> names::Chains {
    let mut out = a.to_vec();
    out.push(names::next_chain(c, a, names::has(c, a)));
    out
}

pub fn paths(t: &BtForest, a: &[Option<Vec<i64>>]) -> names::Chains {
    let mut cur = a.to_vec();
    for c in t.iter() {
        cur = append(&cur, c);
    }
    cur
}

pub fn bare(t: &BtForest, a: &[Option<Vec<i64>>]) -> BtForest {
    let n = a.len();
    let b = paths(t, a);
    let mut t = t.clone();
    while t.len() >= 2 {
        let z = n + t.len() - 2;
        let mark = if b[z].is_some() {
            line(&t[t.len() - 2], z as i64).mark
        } else {
            None
        };
        let (p, s, r) = match mark {
            Some(m) => m,
            None => break,
        };
        if r.is_empty()
            || t[t.len() - 1]
                != g::target(&s, p, &r, z as i64, (z + 1) as i64, true)
        {
            break;
        }
        t.pop();
    }
    if t.is_empty() {
        return BtForest::new();
    }
    let z = n + t.len() - 1;
    let c = t[t.len() - 1].clone();
    let (p, h) = c[c.len() - 1].clone();
    if h.is_empty() || h[0] == vec![(z as i64, BtForest::new())] {
        return t;
    }
    let v = bare(&h, &b[..(z + 1).min(b.len())]);
    if h == v {
        return t;
    }
    let mut nc = c[..c.len() - 1].to_vec();
    nc.push((p, v));
    let mut out: Vec<BtCol> = t[..t.len() - 1].to_vec();
    out.push(nc);
    BtForest(out)
}

pub fn close(t: &BtForest, a: &[Option<Vec<i64>>]) -> BtForest {
    if t.is_empty() {
        return BtForest::new();
    }
    let n = a.len();
    let mut b = paths(t, a);
    let mut t = t.clone();
    let mut z = n + t.len() - 1;
    let mut c = t[t.len() - 1].clone();
    let (p, h) = c[c.len() - 1].clone();
    if !h.is_empty() && h[0] != vec![(z as i64, BtForest::new())] {
        let v = close(&h, &b);
        if h != v {
            let mut nc = c[..c.len() - 1].to_vec();
            nc.push((p, v));
            c = nc;
            let mut nt: Vec<BtCol> = t[..t.len() - 1].to_vec();
            nt.push(c.clone());
            t = BtForest(nt);
            b = append(&b[..b.len() - 1], &c);
        }
    }
    while b[z].is_some() {
        let mark = line(&c, z as i64).mark;
        let (p, s, r) = match mark {
            Some(m) => m,
            None => break,
        };
        if r.is_empty() {
            break;
        }
        c = g::target(&s, p, &r, z as i64, (z + 1) as i64, true);
        t.push(c.clone());
        z += 1;
        b = append(&b, &c);
    }
    t
}

pub fn cover(a: &BtForest, q: i64, s: &pc::Grade, chains: &[Option<Vec<i64>>]) -> BtForest {
    let t = g::cutthrough(a, q, s);
    if t == *a {
        t
    } else {
        close(&t, chains)
    }
}

pub fn intro(
    a: &BtForest,
    q: i64,
    s: &pc::Grade,
    r: &[(i64, Key)],
    w: i64,
    chains: &[Option<Vec<i64>>],
) -> BtForest {
    let u = q + 1;
    let b = g::target(s, q, r, q, u, false);
    let mut shifted = copy_forest(&bare(a, chains), q, 1, -1, &BtForest::new());
    if !shifted.is_empty() {
        shifted = pc::last(&shifted, q, s, q + 2);
    }
    let nb = append(chains, &b);
    let cl = close(&shifted, &nb);
    let mut tree = BtForest(vec![b]);
    tree.extend(cl);
    copy_forest(&tree, u, w - u, -1, &BtForest::new())
}

pub fn shift(
    t: &BtForest,
    i: usize,
    q: i64,
    s: &pc::Grade,
    r: &[(i64, Key)],
    chains: &[Option<Vec<i64>>],
    back: bool,
) -> BtForest {
    let j = pc::high(t, i + 1, q, s, q - i as i64);
    let a = BtForest(t[i + 1..j].to_vec());
    let u = q + j as i64 - i as i64;
    if !back {
        let p = cover(&a, q, s, chains);
        if p == a {
            return t.clone();
        }
        let l = i + 1 + p.len();
        let w = q + l as i64 - i as i64;
        let mut z = intro(&a, q, s, r, w, chains);
        if j < t.len() && t[j][0].0 == q {
            let k = end(t, j + 1, q + 1);
            if z < copy_forest(
                &BtForest(t[j..k].to_vec()),
                u,
                w - u,
                -1,
                &BtForest::new(),
            ) {
                z = BtForest::new();
            }
        }
        let mut out: Vec<BtCol> = t[..i + 1].to_vec();
        out.extend(p.iter().cloned());
        out.extend(z.iter().cloned());
        let moved = copy_forest(
            &BtForest(t[j..].to_vec()),
            u,
            l as i64 + z.len() as i64 - j as i64,
            -1,
            &BtForest::new(),
        );
        out.extend(moved.iter().cloned());
        return BtForest(out);
    }
    if j == t.len() || t[j] != g::target(s, q, r, q, u, false) {
        return t.clone();
    }
    let k = pc::high(t, j + 1, u, s, q - i as i64);
    let v = copy_forest(
        &BtForest(t[j + 1..k].to_vec()),
        u,
        q + 1 - u,
        -1,
        &BtForest::new(),
    );
    let (fv, _) = first(&v, q);
    let p = close(&fv, chains);
    if p <= a {
        return t.clone();
    }
    if cover(&p, q, s, chains) != a {
        panic!("wrong protection");
    }
    let end_i = end(t, k, u);
    let cut = if intro(&p, q, s, r, u, chains)
        == BtForest(t[j..end_i].to_vec())
    {
        end_i
    } else {
        j
    };
    let mut out: Vec<BtCol> = t[..i + 1].to_vec();
    out.extend(p.iter().cloned());
    let moved = copy_forest(
        &BtForest(t[cut..].to_vec()),
        q + cut as i64 - i as i64,
        i as i64 + 1 + p.len() as i64 - cut as i64,
        -1,
        &BtForest::new(),
    );
    out.extend(moved.iter().cloned());
    BtForest(out)
}

pub fn act(
    t: &BtForest,
    i: usize,
    q: i64,
    s: &pc::Grade,
    chains: &[Option<Vec<i64>>],
    back: bool,
) -> BtForest {
    let r = port(&t[i], q, s);
    let ln = line(&t[i], q);
    if r.is_none()
        || (r.as_ref().unwrap().is_empty()
            && g::pure_top(t, i, q, ln.open(), &ln.grade).as_ref() == Some(s))
    {
        return t.clone();
    }
    let rv = r.unwrap();
    shift(
        t,
        i,
        q,
        s,
        &rv,
        &chains[..((q as usize + 1).min(chains.len()))],
        back,
    )
}

pub fn top_step(t: &BtForest, i: usize, q: i64, back: bool) -> BtForest {
    let r = line(&t[i], q);
    if let Some((p, s, rr)) = r.mark {
        return g::process(t, i, q, p, &s, &rr, !rr.is_empty(), false, back, &[]);
    }
    let s = match g::pure_top(t, i, q, r.open(), &r.grade) {
        Some(s) => s,
        None => return t.clone(),
    };
    g::process(t, i, q, q, &s, &[], false, false, back, &[])
}

pub fn layer(
    t: &BtForest,
    chains: &[Option<Vec<i64>>],
    h: Option<&pc::Grade>,
    back: bool,
) -> BtForest {
    if t.is_empty() {
        return t.clone();
    }
    let mut z = t.clone();
    let base = chains.len();
    let mut chains = chains.to_vec();
    let mut i = 0usize;
    let first = if h.is_some() { back } else { !back };
    let step = |z: &BtForest, i: usize, chains: &[Option<Vec<i64>>]| -> BtForest {
        let q = base + i;
        let path = match &chains[q] {
            Some(p) => p,
            None => return z.clone(),
        };
        if h.is_none() {
            return top_step(z, i, q as i64, back);
        }
        let key = names::local(h.unwrap(), &path[..path.len() - 1]);
        match key {
            None => z.clone(),
            Some(k) => act(z, i, q as i64, &k, chains, back),
        }
    };
    while i < z.len() {
        let c = z[i].clone();
        chains = append(&chains, &c);
        if first {
            z = step(&z, i, &chains);
        }
        if c.iter().any(|(_, hh)| !hh.is_empty()) {
            let mut col = BtCol::new();
            for (p, hh) in c.iter() {
                if !hh.is_empty() {
                    col.push((*p, layer(hh, &chains, h, back)));
                } else {
                    col.push((*p, BtForest::new()));
                }
            }
            if col != c {
                let mut nz: Vec<BtCol> = z[..i].to_vec();
                nz.push(col);
                nz.extend(z[i + 1..].iter().cloned());
                z = BtForest(nz);
            }
        }
        i += 1;
    }
    if !first {
        for i in (0..z.len()).rev() {
            z = step(&z, i, &chains);
        }
    }
    z
}

pub fn wave(t: &BtForest, h: Option<&pc::Grade>, back: bool) -> BtForest {
    let key = match h {
        Some(hv) => names::local(hv, &[]),
        None => None,
    };
    let begin = |t: &BtForest| -> BtForest {
        match h {
            None => top_step(t, 0, 0, back),
            Some(_) => match &key {
                None => t.clone(),
                Some(k) => act(t, 0, 0, k, &names::root_chains(), back),
            },
        }
    };
    let first = if h.is_some() { back } else { !back };
    let mut t = t.clone();
    if first {
        t = begin(&t);
    }
    let mut v = BtForest(vec![Vec::new()]);
    v.extend(layer(
        &BtForest(t[1..].to_vec()),
        &names::root_chains(),
        h,
        back,
    ));
    if first {
        v
    } else {
        begin(&v)
    }
}

pub fn ordered(t: &BtForest, back: bool) -> BtForest {
    let mut t = t.clone();
    let mut last: Option<(Key, pc::Grade, i64)> = None;
    loop {
        let mut set: HashSet<pc::Grade> = HashSet::new();
        for k in names::keys(&BtForest(t[1..].to_vec()), &names::root_chains()) {
            set.insert(k);
        }
        let mut keys: Vec<pc::Grade> = set.into_iter().collect();
        keys.sort_by(|a, b| {
            if back {
                pc::key(a).cmp(&pc::key(b))
            } else {
                pc::key(b).cmp(&pc::key(a))
            }
        });
        let mut changed = false;
        for h in keys {
            let k = pc::key(&h);
            if let Some(l) = &last {
                if if back { k <= *l } else { k >= *l } {
                    continue;
                }
            }
            let v = wave(&t, Some(&h), back);
            last = Some(k);
            if v != t {
                t = v;
                changed = true;
                break;
            }
        }
        if !changed {
            return t;
        }
    }
}

pub fn by_waves(t: &BtForest, back: bool) -> BtForest {
    if back {
        wave(&ordered(t, true), None, true)
    } else {
        ordered(&wave(t, None, false), false)
    }
}

pub fn letter_candidates(t: &BtForest, base: i64, q: i64) -> Vec<pc::Grade> {
    let mut out = Vec::new();
    for (zi, c) in t.iter().enumerate() {
        let z = base + zi as i64;
        for s in pc::weights(c, z) {
            if s.as_slice() > pc::base().as_slice()
                && s.iter().all(|h| g::earlier(h, q))
            {
                out.push(s.clone());
            }
            let (d, h) = g::split(&s[s.len() - 1]);
            if !h.0.is_empty() && h.0[0].len() >= 2 {
                let alt =
                    pc::raise_grade(&s[..s.len() - 1], g::l_key(d as i64 + 1));
                if alt.iter().all(|x| g::earlier(x, q)) {
                    out.push(alt);
                }
            }
        }
        for (_, hh) in c.iter() {
            if !hh.is_empty() {
                out.extend(letter_candidates(hh, z + 1, q));
            }
        }
    }
    out
}

pub fn local_list(t: &BtForest, i: usize, q: i64) -> HashSet<pc::Grade> {
    let j = end(t, i + 1, q);
    let cand = letter_candidates(&BtForest(t[i + 1..j].to_vec()), q + 1, q);
    cand.into_iter().collect()
}

pub fn local_pass(
    t: &BtForest,
    i: usize,
    chains: &[Option<Vec<i64>>],
    back: bool,
) -> BtForest {
    let q = chains.len() as i64 - 1;
    if chains[q as usize].is_none() || i + 1 == t.len() || t[i + 1][0].0 != q {
        return t.clone();
    }
    let mut t = t.clone();
    let mut list: Vec<pc::Grade> = local_list(&t, i, q).into_iter().collect();
    list.sort();
    if !back {
        list.reverse();
    }
    for s in list {
        let v = act(&t, i, q, &s, chains, back);
        if v != t {
            t = v;
        }
    }
    t
}

pub fn post(
    t: &BtForest,
    back: bool,
    chains: &[Option<Vec<i64>>],
    root: bool,
) -> BtForest {
    let base = if root { 0 } else { chains.len() };
    let mut chains = chains.to_vec();
    let mut t = t.clone();
    let mut i = 0usize;
    while i < t.len() {
        let c = t[i].clone();
        if i + base > 0 {
            chains = append(&chains, &c);
        }
        if back {
            t = local_pass(&t, i, &chains, true);
        }
        if c.iter().any(|(_, h)| !h.is_empty()) {
            let mut col = BtCol::new();
            for (p, h) in c.iter() {
                if !h.is_empty() {
                    col.push((*p, post(h, back, &chains, false)));
                } else {
                    col.push((*p, BtForest::new()));
                }
            }
            if col != c {
                let mut nt: Vec<BtCol> = t[..i].to_vec();
                nt.push(col);
                nt.extend(t[i + 1..].iter().cloned());
                t = BtForest(nt);
            }
        }
        i += 1;
    }
    if !back {
        for i in (0..t.len()).rev() {
            let lim = (base + i + 1).min(chains.len());
            t = local_pass(&t, i, &chains[..lim], false);
        }
    }
    t
}

pub fn upper(t: &BtForest, back: bool) -> BtForest {
    if back {
        wave(&post(t, true, &names::root_chains(), true), None, true)
    } else {
        post(&wave(t, None, false), false, &names::root_chains(), true)
    }
}

pub fn low_gate(c: &BtCol, z: i64, parent: &BtCol) -> Option<bool> {
    if c.is_empty() || c[0].1.is_empty() {
        return None;
    }
    let q = c[0].0;
    let mut n = 1usize;
    while n < c.len() && c[n].0 == q {
        n += 1;
    }
    let u: pc::Grade = c[..n].iter().map(|(_, h)| pc::price(h, z)).collect();
    for (i, a) in u.iter().enumerate() {
        if g::earlier(a, q) {
            continue;
        }
        let (d, _) = g::split(a);
        if *a > g::ref_key(q, d as i64) {
            return None;
        }
        if i + 1 == n {
            return Some(n < c.len());
        }
        let h = &u[i + 1];
        let (j, v) = g::split(h);
        if j > 0 && v.0.is_empty() && i + 2 == n {
            return Some(true);
        }
        if d == 0 || *h >= g::l_key(d as i64) {
            return None;
        }
        let cut = i + 1 + if j > 0 && v.0.is_empty() { 1 } else { 0 };
        return Some(!u[cut].0.is_empty() || cut + 1 < c.len());
    }
    if g::split(&u[u.len() - 1]).1 .0.is_empty() {
        return None;
    }
    let r = line(parent, q);
    if let Some((_, w, _)) = &r.mark {
        if *w == u {
            return Some(n < c.len());
        }
    }
    if u.as_slice() > r.grade.as_slice() {
        return Some(false);
    }
    if port(parent, q, &u).is_some() {
        Some(n < c.len())
    } else {
        None
    }
}

pub fn low(t: &BtForest, back: bool, chains: &[Option<Vec<i64>>]) -> BtForest {
    if t.is_empty() {
        return BtForest::new();
    }
    let base = chains.len();
    let mut chains = chains.to_vec();
    let mut t = t.clone();
    let mut out: Vec<BtCol> = Vec::new();
    let mut i = 0usize;
    while i < t.len() {
        let c = t[i].clone();
        chains = append(&chains, &c);
        if back {
            t = move_low(&t, i, base, &chains, back);
        }
        if c.iter().any(|(_, h)| !h.is_empty()) {
            let mut col = BtCol::new();
            for (p, h) in c.iter() {
                if !h.is_empty() {
                    col.push((*p, low(h, back, &chains)));
                } else {
                    col.push((*p, BtForest::new()));
                }
            }
            out.push(col);
        } else {
            out.push(c.clone());
        }
        i += 1;
    }
    let mut z = BtForest(out);
    if !back {
        for i in (0..z.len()).rev() {
            z = move_low(&z, i, base, &chains, back);
        }
    }
    z
}

fn move_low(
    f: &BtForest,
    i: usize,
    base: usize,
    chains: &[Option<Vec<i64>>],
    back: bool,
) -> BtForest {
    let z = base + i;
    if chains[z].is_none() || f[i][0].1.is_empty() {
        return f.clone();
    }
    let q = f[i][0].0;
    let empty = BtCol::new();
    let parent = if q != 0 && q >= base as i64 && ((q - base as i64) as usize) < f.len() {
        &f[(q - base as i64) as usize]
    } else {
        &empty
    };
    let force = low_gate(&f[i], z as i64, parent);
    match force {
        None => f.clone(),
        Some(force) => g::wrap(f, i, z as i64, &f[i], force, back).expect("wrap"),
    }
}

pub fn inflate(t: &BtForest) -> BtForest {
    let b = upper(t, false);
    let mut out = BtForest(vec![Vec::new()]);
    out.extend(low(&BtForest(b[1..].to_vec()), false, &names::root_chains()));
    out
}

pub fn deflate(t: &BtForest) -> BtForest {
    let mut z = BtForest(vec![Vec::new()]);
    z.extend(low(&BtForest(t[1..].to_vec()), true, &names::root_chains()));
    upper(&z, true)
}
