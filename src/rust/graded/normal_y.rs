//! Native rank normalization of weak-magma ω-Y words.

use super::bt::cmp_rev;
use super::wy::{self, Addr, Column, Profile, Table, Word, WyErr};
use crate::Big;

fn root_of(A: &Table, m: usize) -> usize {
    for a in (0..m).rev() {
        if A[m][..a] == A[a][..] {
            return a;
        }
    }
    panic!("root not found");
}

fn latest(A: &Table, P: &[Profile], initial: (usize, usize, usize)) -> (usize, usize, usize) {
    fn upstream(A: &Table, P: &[Profile], f: usize, m: usize) -> bool {
        if f == m {
            return true;
        }
        let mut probe = f;
        for j in (f + 1)..=m {
            let a = root_of(A, probe);
            let forecast =
                wy::copy_col(P, A, &A[j - probe + a], a, probe - a).unwrap();
            if A[j] == forecast {
                if j == m {
                    return false;
                }
            } else {
                let mut ar = A[j].clone();
                ar.reverse();
                let mut fr = forecast.clone();
                fr.reverse();
                if ar < fr {
                    probe = j;
                } else {
                    return false;
                }
            }
        }
        true
    }

    let len = A.len();
    for m in (initial.1 + 1..len - 1).rev() {
        let a = root_of(A, m);
        let w = m - a;
        for j in (m + 1)..len {
            let predicted = wy::copy_col(P, A, &A[j - w], a, w).unwrap();
            if predicted != A[j] {
                let mut ar = A[j].clone();
                ar.reverse();
                let mut pr = predicted.clone();
                pr.reverse();
                if ar > pr {
                    let f = a + 1 + (j - a - 1) % w;
                    if upstream(A, P, f, m) {
                        return (a, m, j);
                    }
                }
                break;
            }
        }
    }
    initial
}

fn virtual_col(
    nums: &[Big],
    A: &Table,
    P: &[Profile],
) -> Option<(usize, usize, usize)> {
    let x = A.len() - 1;
    let m = wy::bad_root(&A[A.len() - 1]);
    if m < 1 || x as i64 - m > m {
        return None;
    }
    let m = m as usize;
    let w = x - m;
    let a = m as i64 - w as i64;
    if a < 0 || root_of(A, m) as i64 != a {
        return None;
    }
    let a = a as usize;
    let g = wy::read(&P[..m], nums[m].add_u64(1)).ok()?;
    if wy::copy_col(P, A, &g, a, w).ok()? != A[x] {
        return None;
    }
    for j in (m + 1)..x {
        if wy::copy_col(P, A, &A[j - w], a, w).ok()? != A[j] {
            return None;
        }
    }
    Some((a, m, x))
}

fn failure(A: &Table, P: &[Profile]) -> Option<(usize, usize, usize)> {
    if A.len() < 3 {
        return None;
    }
    let bad_at = |m: usize| -> usize {
        for a in (0..m).rev() {
            if A[m][..a] == A[a][..] {
                return a;
            }
        }
        panic!("bad root not found");
    };
    let expected = |i: usize, a: usize, m: usize| -> Column {
        wy::copy_col(P, A, &A[i - m + a], a, m - a).unwrap()
    };
    let mut a = 0usize;
    let mut m = 1usize;
    for x in 2..A.len() {
        let bound = expected(x, a, m);
        if bound == A[x] {
            continue;
        }
        let mut xr = A[x].clone();
        xr.reverse();
        let mut br = bound.clone();
        br.reverse();
        if xr < br {
            a = bad_at(x);
            m = x;
            continue;
        }
        let mut best = (m - a, m, a);
        for t in 1..x {
            let r = bad_at(t);
            if (t - r, usize::MAX - t) >= (best.0, usize::MAX - best.1) {
                continue;
            }
            let e = expected(x, r, t);
            let mut er = e.clone();
            er.reverse();
            if xr > er
                && (t + 1..x).all(|i| expected(i, r, t) == A[i])
            {
                best = (t - r, t, r);
            }
        }
        return Some((best.2, best.1, x));
    }
    None
}

fn bottom_index(c: &Column) -> i64 {
    for i in (0..c.len()).rev() {
        if !c[i].is_empty() {
            return i as i64;
        }
    }
    -1
}

fn through(A: &Table, p: usize, threshold: Option<&Addr>) -> i64 {
    let threshold = match threshold {
        Some(t) => t,
        None => return -1,
    };
    let mut k = -1i64;
    for i in ((p + 1)..A.len()).rev() {
        if p < A[i].len() && A[i][p] > *threshold && bottom_index(&A[i]) == p as i64 {
            k = i as i64;
            break;
        }
    }
    if k < 0 {
        return -1;
    }
    let root = k as usize;
    while (k as usize) + 1 < A.len()
        && root < A[k as usize + 1].len()
        && !A[k as usize + 1][root].is_empty()
    {
        k += 1;
    }
    k
}

fn append(A: &Table, begin: usize, prefix: &Table) -> Table {
    let d = prefix.len() as i64 - begin as i64;
    let mut result = prefix.clone();
    for c in &A[begin..] {
        let min_len = std::cmp::min(begin, prefix.len());
        let mut older = c[..min_len].to_vec();
        if d > 0 {
            older.extend(vec![Vec::new(); d as usize]);
        }
        let private: Column = c[begin..]
            .iter()
            .map(|h| wy::moved(h, begin as i64, d))
            .collect();
        older.extend(private);
        result.push(older);
    }
    result
}

fn restrict(A: &Table, P: &[Profile], i: usize, h: &Addr) -> Column {
    A[i].iter()
        .enumerate()
        .map(|(j, a)| std::cmp::min(a.clone(), P[j].floor(h, false)))
        .collect()
}

fn raise_last(A: &Table) -> Result<Column, WyErr> {
    let nums = wy::decode(A, false)?;
    let mut n2 = nums[..nums.len() - 1].to_vec();
    n2.push(nums[nums.len() - 1].add_u64(1));
    let t = wy::encode(&n2, false)?;
    Ok(t[t.len() - 1].clone())
}

pub fn split_block(
    A: &Table,
    P: &[Profile],
    p: usize,
    s: &Addr,
    l: usize,
) -> Result<Table, WyErr> {
    let mut B: Table = A[..p + 1].to_vec();
    let mut col = A[p].clone();
    col.push(s.clone());
    B.push(col);
    for i in (p + 1)..l {
        let c = wy::copy_col(P, &B, &A[i], p, 1)?;
        B.push(c);
    }
    let k = wy::peak(&A[l]);
    let q = wy::root(&k);
    let end: Column;
    if wy::bad_root(&A[l]) == p as i64
        && k <= *s
        && wy::degree(&k) == 0
        && through(A, q as usize, Some(&k)) > l as i64
    {
        let rest: Column = A[l][p + 1..]
            .iter()
            .map(|h| wy::moved(h, p as i64, 1))
            .collect();
        let mut e = restrict(A, P, p, &k);
        e.push(k.clone());
        e.push(k.clone());
        e.extend(rest);
        end = e;
    } else {
        let sub = A[..l + 1].to_vec();
        let (prev, _) = seam_table(&sub, P)?;
        let mut bb = B.clone();
        let c = wy::copy_col(P, &B, &prev, p, 1)?;
        bb.push(c);
        end = raise_last(&bb)?;
    }
    B.push(end);
    Ok(append(A, l + 1, &B))
}

fn seam_table(table: &Table, profiles: &[Profile]) -> Result<(Column, i64), WyErr> {
    if table.is_empty() || wy::peak(&table[table.len() - 1]).is_empty() {
        return Ok((Vec::new(), -1));
    }
    let c = &table[table.len() - 1];
    let a = wy::bad_root(c);
    let pred = profiles[a as usize].floor(&c[a as usize], true);
    let mut out = table[a as usize].clone();
    out.push(pred);
    out.extend_from_slice(&c[a as usize + 1..]);
    Ok((out, a))
}

fn project(
    nums: &[Big],
    A: &Table,
    P: &[Profile],
    a: usize,
    v: usize,
    x: usize,
) -> Result<(Column, Column), WyErr> {
    let delta = v - a;
    let f = x - delta;
    let old = &P[..f];
    let grow = |i: Big| -> Result<Column, WyErr> {
        let col = wy::read(old, i)?;
        wy::copy_col(P, A, &col, a, delta)
    };
    let covers = |i: Big| -> bool {
        let g = grow(i).unwrap();
        cmp_rev(&g, &A[x]) != std::cmp::Ordering::Less
    };
    let mut low = nums[f].clone();
    let mut high = low.add_u64(1);
    while !covers(high.clone()) {
        if super::budget::expired() {
            return Err(WyErr::Msg("conversion budget exceeded".to_string()));
        }
        low = high.clone();
        high = high.mul_u64(2);
    }
    while high > low.add_u64(1) {
        if super::budget::expired() {
            return Err(WyErr::Msg("conversion budget exceeded".to_string()));
        }
        let mid = high.add(&low).div_u64(2);
        if covers(mid.clone()) {
            high = mid;
        } else {
            low = mid;
        }
    }
    let U = wy::read(old, high.clone())?;
    let grown = grow(high.sub_u64(1))?;
    Ok((U, grown))
}

fn rewrite(
    nums: &[Big],
    A: &Table,
    P: &[Profile],
    a: usize,
    m: usize,
    x: usize,
    protect: bool,
) -> Result<(Table, usize, usize, Option<(i64, i64)>, bool), WyErr> {
    let width = m - a;
    let v = a + ((x - a - 1) / width) * width;
    let f = x - v + a;
    let H = A[m][a].clone();
    if H.is_empty() {
        let after = append(A, v, &A[..a].to_vec());
        return Ok((after, f, v, None, false));
    }
    let mut b = x;
    while bottom_index(&A[b]) > a as i64 {
        if super::budget::expired() {
            return Err(WyErr::Msg("conversion budget exceeded".to_string()));
        }
        b = bottom_index(&A[b]) as usize;
    }
    let follows = x + 1 < A.len() && !A[x + 1][b].is_empty();
    let (U, grown_previous) = project(nums, A, P, a, v, x)?;
    let mut F: Table = A[..f].to_vec();
    F.push(U.clone());
    let smaller = wy::read(&P[..x], nums[x].sub_u64(1))?;
    let inside = smaller != grown_previous;
    let k = wy::peak(&U);
    let q = wy::root(&k);
    let h = wy::peak(&wy::read(&P[..m], nums[m].add_u64(1))?);
    let g = wy::root(&h);
    let line = wy::bad_root(&U) == a as i64 && k < h;
    let before = line && A[x][v] < k;
    let edge = line && inside && smaller[v] < k && k <= A[x][v];
    let mask: Option<Addr> = if a as i64 == g && wy::degree(&h) > 0 {
        if h.len() > 2 {
            let mut z = h[..h.len() - 2].to_vec();
            z.push(wy::END);
            Some(z)
        } else {
            None
        }
    } else {
        Some(h.clone())
    };
    let e1 = through(A, a, mask.as_ref());
    let e2 = if g < a as i64 && wy::degree(&h) == 0 {
        if g >= 0 {
            through(A, g as usize, Some(&h))
        } else {
            -1
        }
    } else {
        -1
    };
    let eq = if line && wy::degree(&k) == 0 && q >= 0 {
        through(A, q as usize, Some(&k))
    } else {
        -1
    };
    let keep = follows || (inside && !(edge && eq > x as i64));
    let t = if keep { b } else { x + 1 };
    let (p, s, l): (i64, Addr, i64) =
        if eq >= t as i64 && (before || (edge && keep && !follows && e1 <= x as i64)) {
            (q, k.clone(), eq)
        } else if e2 >= t as i64 && A[t..].iter().any(|c| a < c.len() && c[a] >= h) {
            (g, h.clone(), e2)
        } else {
            (a as i64, mask.unwrap_or_default(), e1)
        };
    if l < t as i64 {
        let after = append(A, t, &F);
        return Ok((after, f, t, None, false));
    }
    let p = p as usize;
    let l = l as usize;
    let spacer = protect && (p as i64) < q && q <= a as i64 && q >= 0
        && through(A, q as usize, Some(&k)) >= x as i64;
    if spacer {
        let flen = F.len();
        let mut col = restrict(A, P, a, &H);
        col.push(H.clone());
        if flen > a + 1 {
            col.extend(vec![Vec::new(); flen - a - 1]);
        }
        F.push(col);
    }
    let split = split_block(A, P, p, &s, l)?;
    let after = append(&split, p + 1, &F);
    Ok((after, f, t, Some((p as i64, l as i64)), spacer))
}

pub fn normalize(word: &[Big]) -> Result<Word, WyErr> {
    let mut nums: Word = word.to_vec();
    let mut budget = 2048i64 + 64 * nums.len() as i64;
    loop {
        if super::budget::expired() {
            return Err(WyErr::Msg("conversion budget exceeded".to_string()));
        }
        let (A, P) = wy::packed(&nums, false)?;
        let site = failure(&A, &P);
        let mut site = match site {
            None => return Ok(nums),
            Some(s) => s,
        };
        let speed = budget > 0;
        if speed {
            budget -= 1;
            if let Some((_a, m, _x)) = virtual_col(&nums, &A, &P) {
                let mut n2 = nums[..m].to_vec();
                n2.push(nums[m].add_u64(1));
                nums = n2;
                continue;
            }
            site = latest(&A, &P, site);
        }
        let (after, f, _t, _split, _spacer) =
            rewrite(&nums, &A, &P, site.0, site.1, site.2, !speed)?;
        let updated = wy::decode(&after, false)?;
        if updated[..f] != nums[..f] || updated[f] <= nums[f] {
            return Err(WyErr::Msg("projection point did not strictly rise".to_string()));
        }
        nums = updated;
    }
}

pub fn through_pub(A: &Table, p: usize, threshold: Option<&Addr>) -> i64 {
    through(A, p, threshold)
}
