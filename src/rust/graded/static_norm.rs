//! Normalize ordered static parent tables with exact limit cut handling.

use super::bt::BtForest;
use super::val::Val;

pub type VTable = Vec<Vec<(i64, Val)>>;
pub type Exp = Val;
pub type Strength = Vec<Exp>;
pub type Row = Vec<Strength>;
pub type Table = Vec<Row>;

fn empty_val() -> Val {
    Val::Tup(Vec::new())
}

fn zero() -> Strength {
    Vec::new()
}

fn one() -> Strength {
    vec![empty_val()]
}

fn succ(a: &Strength) -> Strength {
    let mut out = a.clone();
    out.push(empty_val());
    out
}

fn is_successor(a: &Strength) -> bool {
    !a.is_empty() && a[a.len() - 1].is_empty()
}

fn clip(c: &[Strength], h: &Strength) -> Row {
    c.iter()
        .map(|x| if x < h { x.clone() } else { h.clone() })
        .collect()
}

fn top(c: &[Strength]) -> Strength {
    c.iter().max().cloned().unwrap_or_default()
}

fn last(c: &[Strength], k: &Strength) -> usize {
    for i in (0..c.len()).rev() {
        if c[i] == *k {
            return i;
        }
    }
    0
}

fn winner(c: &[Strength]) -> Result<(usize, Strength), String> {
    let h = top(c);
    if h.is_empty() {
        return Err("no positive strength".to_string());
    }
    Ok((last(c, &h), h))
}

fn higher(c: &[Strength], d: &[Strength]) -> bool {
    let a: Vec<&Strength> = c.iter().rev().collect();
    let b: Vec<&Strength> = d.iter().rev().collect();
    a > b
}

fn rise(w: &Strength, h: &Exp) -> Strength {
    let mut i = w.len();
    while i > 0 && w[i - 1] < *h {
        i -= 1;
    }
    let mut out = w[..i].to_vec();
    out.push(h.clone());
    out
}

pub fn rows(g: &VTable) -> Result<Table, String> {
    let mut a: Table = Vec::new();
    for (j, p) in g.iter().enumerate() {
        let mut col: Row = vec![zero(); j];
        let mut w = zero();
        for (i, h) in p.iter() {
            let i = *i;
            if i < 0 || i as usize >= j {
                return Err(format!("invalid parent {i} in column {j}"));
            }
            w = rise(&w, h);
            col[i as usize] = w.clone();
            for k in 0..i as usize {
                let m = if w < a[i as usize][k] {
                    w.clone()
                } else {
                    a[i as usize][k].clone()
                };
                if col[k] < m {
                    col[k] = m;
                }
            }
        }
        a.push(col);
    }
    Ok(a)
}

pub fn parents(a: &Table) -> VTable {
    let mut g: VTable = Vec::new();
    for c in a {
        let mut old = zero();
        let mut p: Vec<(i64, Val)> = Vec::new();
        for i in (0..c.len()).rev() {
            let h = &c[i];
            if *h > old {
                let mut k = 0usize;
                while k < old.len() && h[k] == old[k] {
                    k += 1;
                }
                for v in &h[k..] {
                    p.push((i as i64, v.clone()));
                }
                old = h.clone();
            }
        }
        g.push(p);
    }
    g
}

fn check(a: &Table) -> bool {
    for (j, c) in a.iter().enumerate() {
        if c.len() != j {
            return false;
        }
        for (i, k) in c.iter().enumerate() {
            if higher(&c[..i], &a[i]) {
                return false;
            }
            for (u, v) in c.iter().zip(a[i].iter()) {
                let mu = if u < k { u.clone() } else { k.clone() };
                let mv = if v < k { v.clone() } else { k.clone() };
                if mu != mv {
                    return false;
                }
            }
        }
    }
    true
}

pub fn ordered(g: &VTable) -> bool {
    let a = match rows(g) {
        Ok(a) => a,
        Err(_) => return false,
    };
    check(&a) && parents(&a) == *g
}

fn up(a: &Table, c: &Row) -> Result<Row, String> {
    for i in (0..c.len()).rev() {
        if c[..i] == a[i][..] {
            let h = succ(&c[i]);
            let mut out = clip(&a[i], &h);
            out.push(h);
            out.extend_from_slice(&c[i + 1..]);
            return Ok(out);
        }
    }
    Err("first column has no successor".to_string())
}

fn gate(a: &Table, m: usize) -> Result<(usize, usize, Strength), String> {
    for aa in (0..m).rev() {
        if a[m][..aa] == a[aa][..] {
            return Ok((aa, m - aa, succ(&a[m][aa])));
        }
    }
    Err("first column has no gate".to_string())
}

fn copy(a: &Table, aa: usize, v: usize, c: &Row) -> Row {
    let mut out = c[..aa].to_vec();
    out.extend(clip(&a[v][aa..], &c[aa]));
    out.extend_from_slice(&c[aa..]);
    out
}

fn scan(a: &Table) -> Option<(usize, usize, Strength, usize, usize, usize)> {
    if a.len() < 3 {
        return None;
    }
    let (mut aa, mut w, mut h) = gate(a, 1).ok()?;
    for j in 2..a.len() {
        let v = aa + (j - aa - 1) / w * w;
        let f = j - v + aa;
        let c = copy(a, aa, v, &a[f]);
        if higher(&c, &a[j]) {
            if let Ok(g) = gate(a, j) {
                aa = g.0;
                w = g.1;
                h = g.2;
            }
        } else if c != a[j] {
            return Some((aa, w, h, j, v, f));
        }
    }
    None
}

fn shortest(a: &Table) -> Option<(usize, usize, Strength, usize, usize, usize)> {
    let g = scan(a)?;
    let (mut aa, mut w, mut h, x, mut v, mut f) = g;
    for m in 1..x {
        let (p, u, k) = match gate(a, m) {
            Ok(z) => z,
            Err(_) => continue,
        };
        if u >= w {
            continue;
        }
        for j in m + 1..=x {
            let b = p + (j - p - 1) / u * u;
            let z = j - b + p;
            let c = copy(a, p, b, &a[z]);
            if j < x && c != a[j] {
                break;
            }
            if j == x && higher(&a[j], &c) {
                aa = p;
                w = u;
                h = k.clone();
                v = b;
                f = z;
            }
        }
    }
    Some((aa, w, h, x, v, f))
}

fn from_raised_prefix(a: &Table, f: usize, m: usize) -> bool {
    if f == m {
        return true;
    }
    let (mut aa, mut w, mut h) = match gate(a, f) {
        Ok(g) => g,
        Err(_) => return false,
    };
    for j in f + 1..=m {
        let v = aa + (j - aa - 1) / w * w;
        let need = if j < m {
            a[j].clone()
        } else {
            match up(a, &a[m]) {
                Ok(z) => z,
                Err(_) => return false,
            }
        };
        let predicted = copy(a, aa, v, &a[j - v + aa]);
        if higher(&need, &predicted) {
            return false;
        }
        if j < m && need != predicted {
            if let Ok(g) = gate(a, j) {
                aa = g.0;
                w = g.1;
                h = g.2;
            }
        }
    }
    let _ = h;
    true
}

fn latest(a: &Table) -> Option<(usize, usize, Strength, usize, usize, usize)> {
    let first = scan(a)?;
    let stop = first.0 + first.1;
    if a.len() >= 2 {
        for m in ((stop + 1)..=(a.len() - 2)).rev() {
            let (aa, w, h) = match gate(a, m) {
                Ok(g) => g,
                Err(_) => continue,
            };
            for x in m + 1..a.len() {
                let v = aa + (x - aa - 1) / w * w;
                let f = x - v + aa;
                let expected = copy(a, aa, v, &a[f]);
                if higher(&expected, &a[x]) {
                    break;
                }
                if expected != a[x] {
                    if from_raised_prefix(a, f, m) {
                        return Some((aa, w, h, x, v, f));
                    }
                    break;
                }
            }
        }
    }
    Some(first)
}

pub fn standard(a: &Table) -> bool {
    check(a) && scan(a).is_none()
}

fn paste(a: &Table, t: usize, f: &Table) -> Table {
    let mut new = f.to_vec();
    let flen = f.len();
    for c in &a[t..] {
        if flen < t {
            assert!(c[flen..t].iter().all(|x| x.is_empty()));
        }
        let mut row = c[..t.min(flen)].to_vec();
        row.extend(std::iter::repeat(zero()).take(flen.saturating_sub(t)));
        row.extend_from_slice(&c[t..]);
        new.push(row);
    }
    new
}

fn child(a: &Table, j: usize, aa: usize) -> Result<usize, String> {
    if a[j][aa].is_empty() {
        return Err("not an ancestor".to_string());
    }
    for t in aa + 1..j {
        if !a[j][t].is_empty() {
            return Ok(t);
        }
    }
    Ok(j)
}

fn end(a: &Table, aa: usize, h: &Strength) -> i64 {
    for j in (aa + 1..a.len()).rev() {
        if a[j][aa] > *h {
            let b = match child(a, j, aa) {
                Ok(b) => b,
                Err(_) => return -1,
            };
            for l in (b + 1..a.len()).rev() {
                if !a[l][b].is_empty() {
                    return l as i64;
                }
            }
            return b as i64;
        }
    }
    -1
}

fn corrected(a: &Table, aa: usize, v: usize, c: &Row, h: &Strength) -> Row {
    let (r, k) = match winner(c) {
        Ok(z) => z,
        Err(_) => return copy(a, aa, v, c),
    };
    if r != aa || k > *h || !is_successor(&k) {
        return copy(a, aa, v, c);
    }
    let mut left = clip(&a[aa], &k);
    left.push(k.clone());
    left.extend(clip(&a[v][aa + 1..], &k[..k.len() - 1].to_vec()));
    left.push(k[..k.len() - 1].to_vec());
    left.extend_from_slice(&c[aa + 1..]);
    left
}

fn split(a: &Table, aa: usize, h: &Strength, l: usize) -> Table {
    let v = aa + 1;
    let mut t: Table = a[..v].to_vec();
    let mut row = a[aa].clone();
    row.push(h.clone());
    t.push(row);
    for c in &a[v..l] {
        let z = copy(&t, aa, v, c);
        t.push(z);
    }
    let corr = corrected(&t, aa, v, &a[l], h);
    t.push(corr);
    paste(a, l + 1, &t)
}

fn change(a: &Table, g: (usize, usize, Strength, usize, usize, usize)) -> Table {
    let (aa, _w, h, x, v, f) = g;
    let hh = h[..h.len() - 1].to_vec();
    if hh.is_empty() {
        return paste(a, v, &a[..aa].to_vec());
    }
    let c = &a[x];
    let u: Row;
    if top(&c[aa..v]) > c[v] {
        let k = succ(&c[v]);
        let mut row = clip(&a[aa], &k);
        row.push(k);
        row.extend_from_slice(&c[v + 1..]);
        u = row;
    } else {
        let mut row = c[..aa].to_vec();
        row.extend_from_slice(&c[v..]);
        u = row;
    }
    let mut fvec = a[..f].to_vec();
    fvec.push(u.clone());
    let j = corrected(a, aa, v, &u, &hh);
    let b = match child(a, x, aa) {
        Ok(b) => b,
        Err(_) => x,
    };
    let more = x + 1 < a.len() && !a[x + 1][b].is_empty();
    let keep = more || *c != j;
    let t = if keep { b } else { x + 1 };
    let l = end(a, aa, &h);
    if l >= 0 && l as usize >= t {
        let sp = split(a, aa, &h, l as usize);
        paste(&sp, aa + 1, &fvec)
    } else {
        paste(a, t, &fvec)
    }
}

pub fn normalize_table(a: &Table) -> Table {
    let fast_rounds = 2048 + 64 * a.len();
    let mut cur = a.clone();
    let mut turns = 0usize;
    loop {
        let g = if turns < fast_rounds {
            latest(&cur)
        } else {
            shortest(&cur)
        };
        let g = match g {
            Some(g) => g,
            None => return cur,
        };
        cur = change(&cur, g);
        turns += 1;
    }
}

pub fn normalize_v(g: &VTable) -> Result<VTable, String> {
    let a = rows(g)?;
    if parents(&a) != *g || !check(&a) {
        return Err("input is not an ordered static table".to_string());
    }
    Ok(parents(&normalize_table(&a)))
}

pub fn bt_to_val(f: &BtForest) -> Val {
    let cols: Vec<Val> = f
        .iter()
        .map(|col| {
            Val::Tup(
                col.iter()
                    .map(|(p, h)| Val::Tup(vec![Val::Int(*p), bt_to_val(h)]))
                    .collect(),
            )
        })
        .collect();
    Val::Tup(cols)
}

pub fn bt_to_vt(f: &BtForest) -> VTable {
    f.iter()
        .map(|col| col.iter().map(|(p, h)| (*p, bt_to_val(h))).collect())
        .collect()
}

pub fn val_to_bt(v: &Val) -> BtForest {
    v.as_tup()
        .iter()
        .map(|c| {
            c.as_tup()
                .iter()
                .map(|e| {
                    let pair = e.as_tup();
                    (pair[0].as_int(), val_to_bt(&pair[1]))
                })
                .collect()
        })
        .collect()
}

pub fn vt_to_bt(t: &VTable) -> BtForest {
    t.iter()
        .map(|col| col.iter().map(|(p, h)| (*p, val_to_bt(h))).collect())
        .collect()
}

pub fn normalize_bt(g: &BtForest) -> Result<BtForest, String> {
    let v = normalize_v(&bt_to_vt(g))?;
    Ok(vt_to_bt(&v))
}
