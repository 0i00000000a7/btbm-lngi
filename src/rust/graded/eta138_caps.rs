//! Finite-height eta row capping and terminal same-source chains.

use super::bt::{copy_forest, BtCol, BtForest};
use super::move_caps::{end, first};
use super::pulse_caps as pc;

pub fn receipt(c: &BtCol, z: i64) -> Option<(i64, usize, usize)> {
    if c.len() < 2 || !c[c.len() - 1].1.is_empty() {
        return None;
    }
    let x = c[c.len() - 1].0;
    let mut i = c.len();
    while i > 0 && c[i - 1] == (x, BtForest::new()) {
        i -= 1;
    }
    let n = c.len() - i;
    let mut j = i;
    while j > 0 && c[j - 1].1.is_empty() {
        j -= 1;
    }
    if j > 0
        && c[j - 1].1
            == BtForest(vec![vec![
                (z, BtForest::new()),
                (x, BtForest::new()),
            ]])
    {
        return Some((x, i - j, n));
    }
    None
}

pub fn crown(q: i64, x: i64, s: &pc::Grade, n: usize) -> BtCol {
    let mut out = pc::term(q, q + 1, s);
    for _ in 1..n {
        out.push((x, BtForest::new()));
    }
    out
}

pub fn hat(a: &BtForest, q: i64, x: i64, s: &pc::Grade, n: usize) -> BtForest {
    let mut lead = BtForest(vec![crown(q, x, s, n)]);
    if a.is_empty() {
        return lead;
    }
    let moved = copy_forest(a, q, 1, -1, &BtForest::new());
    lead.extend(pc::last(&moved, q, s, q + 2));
    lead
}

pub fn up(t: &BtForest, i: usize, q: i64, x: i64, s: &pc::Grade, n: usize) -> BtForest {
    let j = pc::high(t, i + 1, q, s, q - i as i64);
    if j == i + 1 && n == 1 {
        return t.clone();
    }
    let mut z = hat(&BtForest(t[i + 1..j].to_vec()), q, x, s, n);
    let k = if j < t.len() { end(t, j + 1, q + 1) } else { j };
    if j < t.len()
        && t[j][0].0 == q
        && z < copy_forest(
            &BtForest(t[j..k].to_vec()),
            q + j as i64 - i as i64,
            i as i64 + 1 - j as i64,
            -1,
            &BtForest::new(),
        )
    {
        z = BtForest::new();
    }
    let mut out: Vec<BtCol> = t[..i + 1].to_vec();
    out.extend(z.iter().cloned());
    let moved = copy_forest(
        &BtForest(t[j..].to_vec()),
        q + j as i64 - i as i64,
        i as i64 + 1 + z.len() as i64 - j as i64,
        -1,
        &BtForest::new(),
    );
    out.extend(moved.iter().cloned());
    BtForest(out)
}

pub fn down(
    t: &BtForest,
    i: usize,
    q: i64,
    x: i64,
    s: &pc::Grade,
    n: usize,
) -> Result<BtForest, String> {
    let crown_col = crown(q, x, s, n);
    if i + 1 >= t.len() || t[i + 1] != crown_col {
        if n > 1 {
            return Err("missing full chain slot".to_string());
        }
        return Ok(t.clone());
    }
    let j = pc::high(t, i + 2, q + 1, s, q - i as i64);
    if j == i + 2 && n == 1 {
        return Ok(t.clone());
    }
    let (b, _) = first(&BtForest(t[i + 2..j].to_vec()), q);
    let k = end(t, j, q + 1);
    let cut = if hat(&b, q, x, s, n) == BtForest(t[i + 1..k].to_vec()) {
        k
    } else {
        i + 1
    };
    let mut out: Vec<BtCol> = t[..i + 1].to_vec();
    out.extend(b.iter().cloned());
    let moved = copy_forest(
        &BtForest(t[cut..].to_vec()),
        q + cut as i64 - i as i64,
        i as i64 + 1 + b.len() as i64 - cut as i64,
        -1,
        &BtForest::new(),
    );
    out.extend(moved.iter().cloned());
    Ok(BtForest(out))
}

pub fn wave(
    t: &BtForest,
    stack: &[Option<pc::Grade>],
    e: i64,
    back: bool,
) -> Result<BtForest, String> {
    let mut out: Vec<BtCol> = Vec::new();
    let k = stack.len();
    let mut stack: Vec<Option<pc::Grade>> = stack.to_vec();
    for c in t.iter() {
        let a = pc::active(c, &stack);
        let x = stack.len() as i64;
        stack.push(if a { Some(pc::grade(c, x)) } else { None });
        let mut col: BtCol = Vec::new();
        for (p, v) in c.iter() {
            col.push((*p, wave(v, &stack, e, back)?));
        }
        out.push(col);
    }
    let mut z = BtForest(out);
    for i in (0..z.len()).rev() {
        let q = match &stack[k + i] {
            Some(q) => q.clone(),
            None => continue,
        };
        if let Some(p) = receipt(&z[i], (k + i) as i64) {
            if p.1 == e as usize {
                let (x, _, n) = p;
                let s: pc::Grade = q[..(e as usize + 2).min(q.len())].to_vec();
                z = if back {
                    down(&z, i, (k + i) as i64, x, &s, n)?
                } else {
                    up(&z, i, (k + i) as i64, x, &s, n)
                };
            }
        }
    }
    Ok(z)
}

pub fn limit(t: &BtForest) -> usize {
    let mut best = 0usize;
    for c in t.iter() {
        let mut m = c.len();
        for (_, v) in c.iter() {
            if !v.is_empty() {
                m = m.max(limit(v));
            }
        }
        best = best.max(m);
    }
    best
}

pub fn inflate(t: &BtForest) -> Result<BtForest, String> {
    let lim = limit(t);
    let mut cur = t.clone();
    for e in 0..lim {
        let mut out = BtForest(vec![Vec::new()]);
        out.extend(wave(
            &BtForest(cur[1..].to_vec()),
            &[Some(pc::base())],
            e as i64,
            false,
        )?);
        cur = out;
    }
    pc::inflate(&cur)
}

pub fn deflate(t: &BtForest) -> Result<BtForest, String> {
    let mut cur = pc::deflate(t)?;
    let lim = limit(&cur);
    for e in (0..lim).rev() {
        let mut out = BtForest(vec![Vec::new()]);
        out.extend(wave(
            &BtForest(cur[1..].to_vec()),
            &[Some(pc::base())],
            e as i64,
            true,
        )?);
        cur = out;
    }
    Ok(cur)
}
