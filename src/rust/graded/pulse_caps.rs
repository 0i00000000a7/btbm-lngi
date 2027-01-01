//! Per-level moves with inherited top prices.

use super::bt::{copy_forest, key as bt_key, BtCol, BtForest, Idx, Key, Tag};
use super::move_caps::{end, first};
use std::collections::HashSet;

pub type Grade = Vec<Key>;

pub fn zero() -> Grade {
    Vec::new()
}

pub fn base() -> Grade {
    vec![Key::default(), Key::default()]
}

pub fn single() -> Grade {
    vec![Key::default()]
}

pub fn price(h: &BtForest, x: i64) -> Key {
    bt_key(h, x)
}

pub fn mount(a: &Key, x: i64) -> BtForest {
    let mut cols: Vec<BtCol> = Vec::new();
    for c in &a.0 {
        let mut col: BtCol = Vec::new();
        for (tag, h) in c {
            let p = match tag.1 {
                Idx::Int(p) => p,
                Idx::Pair(_, _) => continue,
            };
            col.push((p + x * tag.0, mount(h, x)));
        }
        cols.push(col);
    }
    BtForest(cols)
}

pub fn raise_grade(c: &[Key], u: Key) -> Grade {
    let mut j = c.len();
    while j > 0 && c[j - 1] < u {
        j -= 1;
    }
    let mut out = c[..j].to_vec();
    out.push(u);
    out
}

pub fn term(x: i64, q: i64, s: &Grade) -> BtCol {
    s.iter().map(|u| (x, mount(u, q))).collect()
}

pub fn weights(c: &[(i64, BtForest)], x: i64) -> Vec<Grade> {
    let mut out: Grade = Vec::new();
    let mut res = Vec::new();
    for (_, w) in c {
        out = raise_grade(&out, price(w, x));
        res.push(out.clone());
    }
    res
}

pub fn grade(c: &[(i64, BtForest)], x: i64) -> Grade {
    let mut out: Grade = Vec::new();
    for (_, w) in c {
        out = raise_grade(&out, price(w, x));
    }
    out
}

pub fn active<T>(c: &BtCol, old: &[Option<T>]) -> bool {
    if c.is_empty() {
        return false;
    }
    for (i, (p, w)) in c.iter().enumerate() {
        if !w.is_empty() || i == 2 {
            return old[*p as usize].is_some();
        }
    }
    false
}

pub(crate) fn force(c: &BtCol, x: i64, z: i64) -> Grade {
    let mut k = 0usize;
    while k < c.len() && c[k].0 == x {
        k += 1;
    }
    grade(&c[..k], z)
}

pub fn high(t: &BtForest, j0: usize, x: i64, s: &Grade, base: i64) -> usize {
    let mut j = j0;
    while j < t.len()
        && (t[j][0].0 > x || force(&t[j], x, j as i64 + base).as_slice() > s.as_slice())
    {
        j += 1;
    }
    j
}

pub fn k_tree(x: i64, z: i64) -> BtForest {
    let inner_col: BtCol = vec![(z, BtForest::new()), (x, BtForest::new())];
    let inner = BtForest(vec![inner_col]);
    let col: BtCol = vec![(x, inner)];
    BtForest(vec![col])
}

pub(crate) fn last(t: &BtForest, x: i64, s: &Grade, base: i64) -> BtForest {
    let col = &t[t.len() - 1];
    let (p, h) = &col[col.len() - 1];
    let q = base + t.len() as i64 - 1;
    let mut new_col: BtCol = col[..col.len() - 1].to_vec();
    if !h.is_empty() {
        new_col.push((*p, last(h, x, s, q + 1)));
    } else if *p != x + 1 || grade(col, q).as_slice() > s.as_slice() {
        return t.clone();
    } else {
        new_col.push((x, BtForest::new()));
    }
    let mut out: Vec<BtCol> = t[..t.len() - 1].to_vec();
    out.push(new_col);
    BtForest(out)
}

pub fn hat(t: &BtForest, x: i64, s: &Grade) -> BtForest {
    let mut out = BtForest(vec![term(x, x + 1, s)]);
    let moved = copy_forest(t, x, 1, -1, &BtForest::new());
    out.extend(last(&moved, x, s, x + 2));
    out
}

fn clip(f: &BtForest, base: i64, x: i64, s: &Grade, types: &mut Vec<bool>) -> (BtForest, bool) {
    let mut out: Vec<BtCol> = Vec::new();
    for (i, c) in f.iter().enumerate() {
        let k = base + i as i64;
        if base == x + 1 && c[0].0 == x {
            if weights(c, k).iter().any(|w| w == s) {
                return (BtForest(out), true);
            }
        }
        let mut n: Grade = zero();
        let mut full = false;
        let mut a: BtCol = Vec::new();
        for (p, w) in c.iter() {
            let relevant = *p >= x && types[(*p - x) as usize];
            n = raise_grade(&n, price(w, k));
            if !w.is_empty() && w[0] != vec![(k, BtForest::new())] {
                let mut child_types = types.clone();
                child_types.push(false);
                let (v, stop) = clip(w, k + 1, x, s, &mut child_types);
                a.push((*p, v));
                if stop {
                    out.push(a);
                    return (BtForest(out), true);
                }
            } else {
                a.push((*p, w.clone()));
            }
            if relevant {
                if n == *s {
                    out.push(a);
                    return (BtForest(out), true);
                }
                if n.as_slice() > s.as_slice() {
                    full = true;
                }
            }
        }
        out.push(a);
        types.push(full);
    }
    (BtForest(out), false)
}

pub fn through(t: &BtForest, x: i64, s: &Grade) -> BtForest {
    let mut types = vec![true];
    clip(t, x + 1, x, s, &mut types).0
}

pub fn up(t: &BtForest, i: usize, x: i64, s: &Grade) -> BtForest {
    let base = x - i as i64;
    let j = high(t, i + 1, x, s, base);
    if j == i + 1 {
        return t.clone();
    }
    let a = BtForest(t[i + 1..j].to_vec());
    let p = through(&a, x, s);
    if p == a {
        return t.clone();
    }
    let k = if j < t.len() { end(t, j + 1, x + 1) } else { j };
    let mut z = hat(&a, x, s);
    if j < t.len()
        && t[j][0].0 == x
        && z < copy_forest(
            &BtForest(t[j..k].to_vec()),
            x + j as i64 - i as i64,
            i as i64 + 1 - j as i64,
            -1,
            &BtForest::new(),
        )
    {
        z = BtForest::new();
    }
    let mut b = p;
    let z_moved = copy_forest(&z, x + 1, b.len() as i64, -1, &BtForest::new());
    b.extend(z_moved);
    let mut out: Vec<BtCol> = t[..i + 1].to_vec();
    out.extend(b.iter().cloned());
    let moved = copy_forest(
        &BtForest(t[j..].to_vec()),
        x + j as i64 - i as i64,
        i as i64 + 1 + b.len() as i64 - j as i64,
        -1,
        &BtForest::new(),
    );
    out.extend(moved.iter().cloned());
    BtForest(out)
}

pub fn down(t: &BtForest, i: usize, x: i64, s: &Grade) -> Result<BtForest, String> {
    let a = high(t, i + 1, x, s, x - i as i64);
    let u = x + a as i64 - i as i64;
    let mut term_col: BtCol = term(x, u, s);
    let term_tree = BtForest(vec![term_col.clone()]);
    if a == t.len() || t[a] != term_col {
        return Ok(t.clone());
    }
    let j = high(t, a + 1, u, s, x - i as i64);
    if j == a + 1 {
        return Ok(t.clone());
    }
    let moved = copy_forest(
        &BtForest(t[a + 1..j].to_vec()),
        u,
        x + 1 - u,
        -1,
        &BtForest::new(),
    );
    let (p, _) = first(&moved, x);
    let h = BtForest(t[i + 1..a].to_vec());
    if p <= h {
        return Ok(t.clone());
    }
    if through(&p, x, s) != h {
        return Err(format!("protected prefix differs at x={x}"));
    }
    let k = end(t, j, u);
    let z = hat(&p, x, s);
    let cut = if z == copy_forest(
        &BtForest(t[a..k].to_vec()),
        u,
        x + 1 - u,
        -1,
        &BtForest::new(),
    ) {
        k
    } else {
        a
    };
    let mut out: Vec<BtCol> = t[..i + 1].to_vec();
    out.extend(p.iter().cloned());
    let moved2 = copy_forest(
        &BtForest(t[cut..].to_vec()),
        x + cut as i64 - i as i64,
        i as i64 + 1 + p.len() as i64 - cut as i64,
        -1,
        &BtForest::new(),
    );
    out.extend(moved2.iter().cloned());
    Ok(BtForest(out))
}

pub fn wrap(t: &BtForest, i: usize, x: i64) -> BtForest {
    let j = high(t, i + 1, x, &single(), x - i as i64);
    if j == i + 1 {
        return t.clone();
    }
    let q = t[i][0].0;
    let mut first_col: BtCol = vec![(x, BtForest::new())];
    first_col.extend(term(q, x + 1, &grade(&t[i], x)));
    let mut a = BtForest(vec![first_col]);
    let moved = copy_forest(&BtForest(t[i + 1..j].to_vec()), x, 1, -1, &BtForest::new());
    a.extend(moved);
    let k = if j < t.len() { end(t, j + 1, x + 1) } else { j };
    if j < t.len()
        && t[j][0].0 == x
        && a < copy_forest(
            &BtForest(t[j..k].to_vec()),
            x + j as i64 - i as i64,
            i as i64 + 1 - j as i64,
            -1,
            &BtForest::new(),
        )
    {
        a = BtForest::new();
    }
    let mut out: Vec<BtCol> = t[..i + 1].to_vec();
    out.extend(a.iter().cloned());
    let moved2 = copy_forest(
        &BtForest(t[j..].to_vec()),
        x + j as i64 - i as i64,
        i as i64 + 1 + a.len() as i64 - j as i64,
        -1,
        &BtForest::new(),
    );
    out.extend(moved2.iter().cloned());
    BtForest(out)
}

pub fn unwrap(t: &BtForest, i: usize, x: i64) -> BtForest {
    if i + 1 == t.len() {
        return t.clone();
    }
    let q = t[i][0].0;
    let mut expected = BtForest(vec![vec![(x, BtForest::new())]]);
    let tc = term(q, x + 1, &grade(&t[i], x));
    expected[0].extend(tc);
    if t[i + 1] != expected[0] {
        return t.clone();
    }
    let j = high(t, i + 2, x + 1, &single(), x - i as i64);
    if j == i + 2 {
        return t.clone();
    }
    let b = copy_forest(&BtForest(t[i + 2..j].to_vec()), x + 1, -1, -1, &BtForest::new());
    let k = end(t, j, x + 1);
    let cut = if k == j { k } else { i + 1 };
    let mut out: Vec<BtCol> = t[..i + 1].to_vec();
    out.extend(b.iter().cloned());
    let moved = copy_forest(
        &BtForest(t[cut..].to_vec()),
        x + cut as i64 - i as i64,
        i as i64 + 1 + b.len() as i64 - cut as i64,
        -1,
        &BtForest::new(),
    );
    out.extend(moved.iter().cloned());
    BtForest(out)
}

fn marked(c: &BtCol, stack: &[Option<Grade>], x: i64) -> bool {
    if c.is_empty() || c[c.len() - 1].1.is_empty() || c[0].0 != c[c.len() - 1].0 {
        return false;
    }
    let q = c[0].0;
    let a = grade(c, x);
    let s = match &stack[q as usize] {
        Some(s) => s,
        None => return false,
    };
    raise_grade(s, a[a.len() - 1].clone()) == a
}

pub fn earlier(h: &Key, x: i64) -> bool {
    h.0.is_empty() || h.0[0].len() < 2 || h.0[0][1].0 < Tag(0, Idx::Int(x))
}

pub fn wave(
    t: &BtForest,
    stack: &[Option<Grade>],
    h: Option<&Grade>,
    backward: bool,
) -> Result<BtForest, String> {
    let mut out: Vec<BtCol> = Vec::new();
    let k = stack.len();
    let mut stack: Vec<Option<Grade>> = stack.to_vec();
    for c in t.iter() {
        let a = active(c, &stack);
        let x = stack.len() as i64;
        stack.push(if a { Some(grade(c, x)) } else { None });
        let mut col: BtCol = Vec::new();
        for (p, v) in c.iter() {
            col.push((*p, wave(v, &stack, h, backward)?));
        }
        out.push(col);
        if a && h.is_none() {
            let n = stack.len();
            let g = grade(&out[out.len() - 1], n as i64 - 1);
            stack[n - 1] = Some(g);
        }
    }
    let mut z = BtForest(out);
    for i in (0..z.len()).rev() {
        let q = match &stack[k + i] {
            Some(q) => q.clone(),
            None => continue,
        };
        match h {
            None => {
                if marked(&z[i], &stack, (k + i) as i64) {
                    z = if backward {
                        unwrap(&z, i, (k + i) as i64)
                    } else {
                        wrap(&z, i, (k + i) as i64)
                    };
                }
            }
            Some(hv) => {
                if earlier(&hv[hv.len() - 1], (k + i) as i64)
                    && raise_grade(&q, hv[hv.len() - 1].clone()) == *hv
                {
                    z = if backward {
                        down(&z, i, (k + i) as i64, hv)?
                    } else {
                        up(&z, i, (k + i) as i64, hv)
                    };
                }
            }
        }
    }
    Ok(z)
}

pub fn available(t: &BtForest, stack: &[Option<Grade>]) -> Vec<Grade> {
    let mut res = Vec::new();
    let mut stack: Vec<Option<Grade>> = stack.to_vec();
    for c in t.iter() {
        if active(c, &stack) {
            let x = stack.len() as i64;
            for a in weights(c, x) {
                for i in 1..=a.len() {
                    res.push(a[..i].to_vec());
                }
            }
            stack.push(Some(grade(c, x)));
        } else {
            stack.push(None);
        }
        for (_, w) in c.iter() {
            if !w.is_empty() {
                res.extend(available(w, &stack));
            }
        }
    }
    res
}

pub fn key(s: &Grade) -> (Key, Grade, i64) {
    let q = s[s.len() - 1].clone();
    let mut i = s.len() - 1;
    while i > 0 && s[i - 1] == q {
        i -= 1;
    }
    (q, s[..i].to_vec(), i as i64 - s.len() as i64)
}

pub fn cuts(t: &BtForest) -> Vec<Grade> {
    let mut set: HashSet<Grade> = HashSet::new();
    let avail = available(&BtForest(t[1..].to_vec()), &[Some(base())]);
    for g in avail {
        set.insert(g);
    }
    let mut v: Vec<Grade> = set.into_iter().collect();
    v.sort_by(|a, b| key(b).cmp(&key(a)));
    v
}

pub fn scan(t: &BtForest, backward: bool) -> Result<BtForest, String> {
    let mut cur = t.clone();
    let mut edge: Option<(Key, Grade, i64)> = None;
    loop {
        let mut z = cuts(&cur);
        if backward {
            z.reverse();
        }
        let mut changed = false;
        for h in z {
            let p = key(&h);
            if let Some(e) = &edge {
                let ok = if backward { p > *e } else { p < *e };
                if !ok {
                    continue;
                }
            }
            edge = Some(p);
            let mut v = BtForest(vec![Vec::new()]);
            let w = wave(
                &BtForest(cur[1..].to_vec()),
                &[Some(base())],
                Some(&h),
                backward,
            )?;
            v.extend(w);
            if earlier(&h[h.len() - 1], 0)
                && raise_grade(&base(), h[h.len() - 1].clone()) == h
            {
                v = if backward {
                    down(&v, 0, 0, &h)?
                } else {
                    up(&v, 0, 0, &h)
                };
            }
            if v != cur {
                cur = v;
                changed = true;
                break;
            }
        }
        if !changed {
            return Ok(cur);
        }
    }
}

pub fn inflate(t: &BtForest) -> Result<BtForest, String> {
    let t = scan(t, false)?;
    let mut out = BtForest(vec![Vec::new()]);
    out.extend(wave(&BtForest(t[1..].to_vec()), &[Some(base())], None, false)?);
    Ok(out)
}

pub fn deflate(t: &BtForest) -> Result<BtForest, String> {
    let mut out = BtForest(vec![Vec::new()]);
    out.extend(wave(&BtForest(t[1..].to_vec()), &[Some(base())], None, true)?);
    scan(&out, true)
}
