//! Local capping on a shared table with three active rows.

use super::bt::{copy_forest, BtCol, BtForest};

fn run(c: &BtCol, x: i64, s: usize) -> bool {
    c.len() >= s && c[..s].iter().all(|(p, h)| *p == x && h.is_empty())
}

fn sat(c: &BtCol, old: &[bool]) -> bool {
    c.len() >= 3
        && c[..3].iter().all(|(_, h)| h.is_empty())
        && old[c[2].0 as usize]
}

fn last(t: &BtForest, x: i64, s: usize) -> BtForest {
    let col = &t[t.len() - 1];
    let (p, h) = &col[col.len() - 1];
    let mut new_col: BtCol = col[..col.len() - 1].to_vec();
    if !h.is_empty() {
        new_col.push((*p, last(h, x, s)));
        let mut out: Vec<BtCol> = t[..t.len() - 1].to_vec();
        out.push(new_col);
        return BtForest(out);
    }
    if *p != x + 1 || col.len() > s {
        return t.clone();
    }
    new_col.push((x, BtForest::new()));
    let mut out: Vec<BtCol> = t[..t.len() - 1].to_vec();
    out.push(new_col);
    BtForest(out)
}

fn hat(b: &BtForest, x: i64, s: usize) -> BtForest {
    let mut first: BtCol = Vec::new();
    for _ in 0..s {
        first.push((x, BtForest::new()));
    }
    let mut out = BtForest(vec![first]);
    let rest = last(&copy_forest(b, x, 1, -1, &BtForest::new()), x, s);
    out.extend(rest);
    out
}

pub fn first(t: &BtForest, x: i64) -> (BtForest, bool) {
    let mut out: Vec<BtCol> = Vec::new();
    for c in t.iter() {
        let mut a: BtCol = Vec::new();
        for (p, h) in c.iter() {
            if *p == x {
                a.push((x, BtForest::new()));
                out.push(a);
                return (BtForest(out), true);
            }
            let (v, stop) = first(h, x);
            a.push((*p - if *p > x { 1 } else { 0 }, v));
            if stop {
                out.push(a);
                return (BtForest(out), true);
            }
        }
        out.push(a);
    }
    (BtForest(out), false)
}

pub fn end(t: &BtForest, mut i: usize, x: i64) -> usize {
    while i < t.len() && t[i][0].0 >= x {
        i += 1;
    }
    i
}

fn high(t: &BtForest, mut i: usize, x: i64, s: usize) -> usize {
    while i < t.len() && (t[i][0].0 > x || run(&t[i], x, s + 1)) {
        i += 1;
    }
    i
}

pub fn up(t: &BtForest, i: usize, x: i64) -> BtForest {
    let s = t[i].len() + 1;
    let j = high(t, i + 1, x, s);
    if j <= i + 1 {
        return t.clone();
    }
    let mut hat_v = hat(&BtForest(t[i + 1..j].to_vec()), x, s);
    let k = if j < t.len() { end(t, j + 1, x + 1) } else { j };
    if j < t.len()
        && t[j][0].0 == x
        && hat_v < copy_forest(&BtForest(t[j..k].to_vec()), x + j as i64 - i as i64, (i as i64 + 1 - j as i64), -1, &BtForest::new())
    {
        hat_v = BtForest::new();
    }
    let mut out: Vec<BtCol> = t[..i + 1].to_vec();
    out.extend(hat_v.iter().cloned());
    let moved = copy_forest(
        &BtForest(t[j..].to_vec()),
        x + j as i64 - i as i64,
        i as i64 + 1 + hat_v.len() as i64 - j as i64,
        -1,
        &BtForest::new(),
    );
    out.extend(moved.iter().cloned());
    BtForest(out)
}

pub fn down(t: &BtForest, i: usize, x: i64) -> BtForest {
    let s = t[i].len() + 1;
    let mut crown: BtCol = Vec::new();
    for _ in 0..s {
        crown.push((x, BtForest::new()));
    }
    if i + 1 == t.len() || t[i + 1] != crown {
        return t.clone();
    }
    let j = high(t, i + 2, x + 1, s);
    if j == i + 2 {
        return t.clone();
    }
    let (b, _) = first(&BtForest(t[i + 2..j].to_vec()), x);
    let k = end(t, j, x + 1);
    let hat_v = hat(&b, x, s);
    let cut = if hat_v == BtForest(t[i + 1..k].to_vec()) { k } else { i + 1 };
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

pub fn wave(
    t: &BtForest,
    stack: &[bool],
    h: usize,
    step: fn(&BtForest, usize, i64) -> BtForest,
) -> BtForest {
    let mut out: Vec<BtCol> = Vec::new();
    let k = stack.len();
    let mut stack: Vec<bool> = stack.to_vec();
    for c in t.iter() {
        let a = sat(c, &stack);
        stack.push(a);
        if a {
            out.push(c.clone());
        } else {
            let mut col: BtCol = Vec::new();
            for (p, v) in c.iter() {
                col.push((*p, wave(v, &stack, h, step)));
            }
            out.push(col);
        }
    }
    let mut z = BtForest(out);
    for i in (0..z.len()).rev() {
        if stack[k + i] && z[i].len() == h {
            z = step(&z, i, (k + i) as i64);
        }
    }
    z
}

pub fn height(t: &BtForest, stack: &[bool]) -> usize {
    let mut n = 3usize;
    let mut stack: Vec<bool> = stack.to_vec();
    for c in t.iter() {
        let a = sat(c, &stack);
        stack.push(a);
        if a {
            n = n.max(c.len());
        } else {
            for (_, h) in c.iter() {
                if !h.is_empty() {
                    n = n.max(height(h, &stack));
                }
            }
        }
    }
    n
}

pub fn waved(t: &BtForest, step: fn(&BtForest, usize, i64) -> BtForest, up_step: bool) -> BtForest {
    let k = height(&BtForest(t[1..].to_vec()), &[true]);
    let levels: Vec<usize> = if up_step {
        (3..k).collect()
    } else {
        (3..k).rev().collect()
    };
    let mut cur = t.clone();
    for h in levels {
        let mut out = BtForest(vec![Vec::new()]);
        out.extend(wave(&BtForest(cur[1..].to_vec()), &[true], h, step));
        cur = out;
    }
    cur
}

pub fn inflate(t: &BtForest) -> BtForest {
    waved(t, up, true)
}

pub fn deflate(t: &BtForest) -> BtForest {
    waved(t, down, false)
}
