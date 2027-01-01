//! Extraction-free weak omega-Y parent table.

use crate::Big;

pub type PCol = (Vec<i64>, bool);
pub type PTable = Vec<PCol>;

pub fn row_roots(g: &[PCol]) -> Vec<Vec<i64>> {
    let mut roots: Vec<Vec<i64>> = Vec::new();
    for (p, _) in g {
        let mut r = Vec::new();
        for (row, a) in p.iter().enumerate() {
            let v = if roots[*a as usize].len() == row {
                *a
            } else {
                roots[*a as usize][row]
            };
            r.push(v);
        }
        roots.push(r);
    }
    roots
}

fn values(parents: &[i64], tag: bool, old: &[Vec<Big>]) -> Vec<Big> {
    let mut a = vec![Big::from_u64(1 + tag as u64); parents.len() + 1];
    for r in (0..parents.len()).rev() {
        a[r] = a[r + 1].add(&old[parents[r] as usize][r]);
    }
    a
}

pub fn decode(g: &[PCol]) -> Vec<Big> {
    let mut vals: Vec<Vec<Big>> = Vec::new();
    for (p, m) in g {
        vals.push(values(p, *m, &vals));
    }
    vals.iter().map(|v| v[0].clone()).collect()
}

fn bisect_left(v: &[Big], x: &Big) -> usize {
    let mut lo = 0usize;
    let mut hi = v.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        if v[mid] < *x {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

pub fn encode(y: &[Big]) -> Result<PTable, String> {
    let mut g: PTable = Vec::new();
    let mut masses: Vec<Vec<Big>> = Vec::new();
    let mut old: Vec<Vec<Big>> = Vec::new();
    for (j, value) in y.iter().enumerate() {
        let mut residue = value.clone();
        let mut p: Vec<i64> = Vec::new();
        let mut tag = false;
        for a in (0..j).rev() {
            if residue <= y[a] {
                continue;
            }
            let target = residue.sub(&y[a]);
            let mut r = bisect_left(&masses[a], &target);
            if r == masses[a].len() {
                return Err("column value exceeds row support".to_string());
            }
            residue = residue.sub(&masses[a][r]);
            if !g[a].1 && r == g[a].0.len() + 1 {
                if tag {
                    return Err("multiple top marks in segment".to_string());
                }
                tag = true;
                r -= 1;
            }
            if r >= p.len() {
                p.extend(std::iter::repeat(a as i64).take(r + 1 - p.len()));
            }
        }
        if residue != Big::one() {
            return Err("column value cannot be decomposed".to_string());
        }
        let w = values(&p, tag, &old);
        if w[0] != *value {
            return Err("column value readback mismatch".to_string());
        }
        g.push((p.clone(), tag));
        old.push(w.clone());
        if tag {
            if p.is_empty() || p[1..] != vec![*p.last().unwrap(); p.len() - 1] {
                return Err("cannot identify subsidiary column".to_string());
            }
            masses.push(vec![w[1].clone()]);
        } else {
            let mut acc = Vec::new();
            let mut sum = Big::zero();
            for x in w[1..].iter().chain([Big::one(), Big::one()].iter()) {
                sum = sum.add(x);
                acc.push(sum.clone());
            }
            masses.push(acc);
        }
    }
    Ok(g)
}

pub fn step_profile(g: &[PCol], n: i64) -> PTable {
    if g.is_empty() || n == 0 || g[g.len() - 1].0.is_empty() {
        return g[..g.len() - 1].to_vec();
    }
    let mut out: PTable = g[..g.len() - 1].to_vec();
    let (p, tagged) = g[g.len() - 1].clone();
    let a = *p.last().unwrap();
    let d = p.len() - 1;
    let x = g.len() - 1;
    let w = x as i64 - a;
    let shift = |s: &[i64], i: i64| -> Vec<i64> {
        s.iter()
            .map(|q| if *q >= a { *q + i * w } else { *q })
            .collect()
    };
    if !tagged {
        for i in 1..=n {
            let mut np = shift(&p[..d], i - 1);
            np.extend_from_slice(&g[a as usize].0[d..]);
            out.push((np, g[a as usize].1));
            for j in a as usize + 1..x {
                out.push((shift(&g[j].0, i), g[j].1));
            }
        }
    } else {
        let names = row_roots(g);
        let duplicate = |j: usize, i: i64| -> Vec<i64> {
            let mut s = g[j].0.clone();
            if let Some(k) = names[j].iter().position(|v| *v == a) {
                let val = s[k];
                let mut ns = s[..k].to_vec();
                for _ in 0..i {
                    ns.push(val);
                }
                ns.extend_from_slice(&s[k..]);
                s = ns;
            }
            shift(&s, i)
        };
        for i in 1..=n {
            out.push((duplicate(x, i - 1), false));
            for j in a as usize + 1..x {
                out.push((duplicate(j, i), g[j].1));
            }
        }
    }
    out
}

pub fn y_step(y: &[Big], n: i64) -> Result<Vec<Big>, String> {
    let g = encode(y)?;
    Ok(decode(&step_profile(&g, n)))
}

pub fn reachable(top: &[Big], y: &[Big]) -> bool {
    if !y.is_empty()
        && (y[0] != Big::one() || y.iter().any(|n| *n < Big::one()))
    {
        return false;
    }
    let mut top = top.to_vec();
    let yv = y.to_vec();
    while top > yv {
        let mut i = 0usize;
        while i < yv.len() && top[i] == yv[i] {
            i += 1;
        }
        if i == yv.len() {
            return true;
        }
        let mut z = yv[..i].to_vec();
        z.push(yv[i].add_u64(1));
        let g = match encode(&z) {
            Ok(g) => g,
            Err(_) => return false,
        };
        let width = i as i64 - *g[g.len() - 1].0.last().unwrap();
        let copies = ((yv.len() - i) as i64 + width - 1) / width;
        let sp = step_profile(&g, copies);
        top = decode(&sp[..yv.len()]);
    }
    top == yv
}
