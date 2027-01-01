//! 1-Y normalization, ported from the reference `OneYNormal` engine.
//!
//! A 1-Y expression is a sequence of positive integers. A column carries one
//! ancestor label per earlier column; a label packs the extraction layer and
//! the root column of its row. The rewrite system below turns an arbitrary
//! positive-integer sequence into the standard representative of its rank.

use std::cmp::Ordering;
use std::collections::BTreeSet;

const RADIX: i64 = 1 << 32;
const MASK: i64 = RADIX - 1;

// ---------------------------------------------------------------------------
// Unsigned big integers
// ---------------------------------------------------------------------------

#[derive(Clone, PartialEq, Eq, Debug, Default, Hash)]
pub(crate) struct Big {
    /// True for a negative value; zero always has `neg == false`.
    neg: bool,
    /// Little-endian 32-bit limbs of the magnitude, normalized.
    d: Vec<u32>,
}

impl Big {
    pub(crate) fn zero() -> Self {
        Self {
            neg: false,
            d: Vec::new(),
        }
    }

    pub(crate) fn one() -> Self {
        Self {
            neg: false,
            d: vec![1],
        }
    }

    pub(crate) fn from_u64(n: u64) -> Self {
        if n == 0 {
            return Self::zero();
        }
        let mut d = vec![n as u32];
        let hi = (n >> 32) as u32;
        if hi != 0 {
            d.push(hi);
        }
        Self { neg: false, d }
    }

    pub(crate) fn is_zero(&self) -> bool {
        self.d.is_empty()
    }

    fn normalize(&mut self) {
        while self.d.last() == Some(&0) {
            self.d.pop();
        }
        if self.d.is_empty() {
            self.neg = false;
        }
    }

    pub(crate) fn negated(&self) -> Self {
        if self.is_zero() {
            self.clone()
        } else {
            Self {
                neg: !self.neg,
                d: self.d.clone(),
            }
        }
    }

    fn cmp_mag(a: &[u32], b: &[u32]) -> Ordering {
        if a.len() != b.len() {
            return a.len().cmp(&b.len());
        }
        for i in (0..a.len()).rev() {
            if a[i] != b[i] {
                return a[i].cmp(&b[i]);
            }
        }
        Ordering::Equal
    }

    pub(crate) fn cmp(&self, other: &Self) -> Ordering {
        if self.neg != other.neg {
            return if self.neg {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        let c = Self::cmp_mag(&self.d, &other.d);
        if self.neg {
            c.reverse()
        } else {
            c
        }
    }

    fn add_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
        let len = a.len().max(b.len());
        let mut out = Vec::with_capacity(len + 1);
        let mut carry = 0u64;
        for i in 0..len {
            let x = *a.get(i).unwrap_or(&0) as u64;
            let y = *b.get(i).unwrap_or(&0) as u64;
            let s = x + y + carry;
            out.push(s as u32);
            carry = s >> 32;
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        out
    }

    /// `a - b` on magnitudes, assuming `a >= b`.
    fn sub_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
        let mut out = Vec::with_capacity(a.len());
        let mut borrow = 0i64;
        for i in 0..a.len() {
            let x = a[i] as i64;
            let y = *b.get(i).unwrap_or(&0) as i64;
            let mut v = x - y - borrow;
            if v < 0 {
                v += RADIX;
                borrow = 1;
            } else {
                borrow = 0;
            }
            out.push(v as u32);
        }
        debug_assert_eq!(borrow, 0);
        out
    }

    pub(crate) fn add(&self, other: &Self) -> Self {
        if self.neg == other.neg {
            let mut r = Self {
                neg: self.neg,
                d: Self::add_mag(&self.d, &other.d),
            };
            r.normalize();
            r
        } else {
            match Self::cmp_mag(&self.d, &other.d) {
                Ordering::Equal => Self::zero(),
                Ordering::Greater => {
                    let mut r = Self {
                        neg: self.neg,
                        d: Self::sub_mag(&self.d, &other.d),
                    };
                    r.normalize();
                    r
                }
                Ordering::Less => {
                    let mut r = Self {
                        neg: other.neg,
                        d: Self::sub_mag(&other.d, &self.d),
                    };
                    r.normalize();
                    r
                }
            }
        }
    }

    pub(crate) fn add_assign(&mut self, other: &Self) {
        *self = self.add(other);
    }

    pub(crate) fn sub(&self, other: &Self) -> Self {
        self.add(&other.negated())
    }

    pub(crate) fn sub_assign(&mut self, other: &Self) {
        *self = self.sub(other);
    }

    pub(crate) fn add_u64(&self, n: u64) -> Self {
        self.add(&Self::from_u64(n))
    }

    pub(crate) fn sub_u64(&self, n: u64) -> Self {
        self.sub(&Self::from_u64(n))
    }

    fn mul_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
        if a.is_empty() || b.is_empty() {
            return Vec::new();
        }
        let mut out = vec![0u64; a.len() + b.len()];
        for (i, &x) in a.iter().enumerate() {
            let mut carry = 0u64;
            for (j, &y) in b.iter().enumerate() {
                let cur = out[i + j] + x as u64 * y as u64 + carry;
                out[i + j] = cur & 0xffff_ffff;
                carry = cur >> 32;
            }
            let mut k = i + b.len();
            while carry != 0 {
                let cur = out[k] + carry;
                out[k] = cur & 0xffff_ffff;
                carry = cur >> 32;
                k += 1;
            }
        }
        out.into_iter().map(|v| v as u32).collect()
    }

    pub(crate) fn mul_u64(&self, n: u64) -> Self {
        if n == 0 || self.is_zero() {
            return Self::zero();
        }
        let mut out = Vec::with_capacity(self.d.len() + 2);
        if n <= u32::MAX as u64 {
            // `limb * n + carry` stays below `2^64`: carry is always < n.
            let mut carry = 0u64;
            for &limb in &self.d {
                let cur = limb as u64 * n + carry;
                out.push(cur as u32);
                carry = cur >> 32;
            }
            while carry != 0 {
                out.push(carry as u32);
                carry >>= 32;
            }
        } else {
            let mut carry = 0u128;
            for &limb in &self.d {
                let cur = limb as u128 * n as u128 + carry;
                out.push(cur as u32);
                carry = cur >> 32;
            }
            while carry != 0 {
                out.push(carry as u32);
                carry >>= 32;
            }
        }
        let mut r = Self {
            neg: self.neg,
            d: out,
        };
        r.normalize();
        r
    }

    pub(crate) fn mul(&self, other: &Self) -> Self {
        if self.is_zero() || other.is_zero() {
            return Self::zero();
        }
        let mut r = Self {
            neg: self.neg ^ other.neg,
            d: Self::mul_mag(&self.d, &other.d),
        };
        r.normalize();
        r
    }

    pub(crate) fn div_rem_u64(&self, n: u64) -> (Self, u64) {
        debug_assert!(n != 0);
        let mut q = vec![0u32; self.d.len()];
        let mut rem = 0u64;
        if n <= u32::MAX as u64 {
            // `rem < n <= 2^32 - 1`, so `(rem << 32) | limb` fits in `u64`.
            for i in (0..self.d.len()).rev() {
                let cur = (rem << 32) | self.d[i] as u64;
                q[i] = (cur / n) as u32;
                rem = cur % n;
            }
        } else {
            let mut r128 = 0u128;
            for i in (0..self.d.len()).rev() {
                let cur = (r128 << 32) | self.d[i] as u128;
                q[i] = (cur / n as u128) as u32;
                r128 = cur % n as u128;
            }
            rem = r128 as u64;
        }
        let mut r = Self {
            neg: self.neg,
            d: q,
        };
        r.normalize();
        (r, rem)
    }

    pub(crate) fn to_u64(&self) -> Option<u64> {
        if self.neg {
            return None;
        }
        match self.d.len() {
            0 => Some(0),
            1 => Some(self.d[0] as u64),
            2 => Some(self.d[0] as u64 | ((self.d[1] as u64) << 32)),
            _ => None,
        }
    }

    pub(crate) fn to_dec(&self) -> String {
        if self.is_zero() {
            return "0".to_string();
        }
        let mut chunks: Vec<u32> = Vec::new();
        let mut cur = Self {
            neg: false,
            d: self.d.clone(),
        };
        while !cur.is_zero() {
            let (q, r) = cur.div_rem_u64(1_000_000_000);
            chunks.push(r as u32);
            cur = q;
        }
        let mut out = String::new();
        if self.neg {
            out.push('-');
        }
        for (i, c) in chunks.iter().enumerate().rev() {
            if i == chunks.len() - 1 {
                out.push_str(&c.to_string());
            } else {
                out.push_str(&format!("{c:09}"));
            }
        }
        out
    }

    pub(crate) fn from_dec(text: &str) -> Result<Self, String> {
        let mut v = Self::zero();
        for ch in text.chars() {
            let d = ch.to_digit(10).ok_or_else(|| "expected digits".to_string())?;
            v = v.mul_u64(10).add_u64(d as u64);
        }
        Ok(v)
    }

    pub(crate) fn to_i64(&self) -> Option<i64> {
        let n = self.to_u64()?;
        i64::try_from(n).ok()
    }

    pub(crate) fn div_u64(&self, n: u64) -> Self {
        self.div_rem_u64(n).0
    }
}

impl PartialOrd for Big {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Big {
    fn cmp(&self, other: &Self) -> Ordering {
        Big::cmp(self, other)
    }
}

// ---------------------------------------------------------------------------
// Labels and tables
// ---------------------------------------------------------------------------

fn key(k: i64, q: i64) -> i64 {
    k * RADIX + q + 1
}

fn tier(h: i64) -> i64 {
    h >> 32
}

fn root_of_row(h: i64) -> i64 {
    (h & MASK) - 1
}

fn moved(h: i64, d: i64) -> i64 {
    h + d
}

fn shift(h: i64, a: usize, d: i64) -> i64 {
    if root_of_row(h) < a as i64 {
        h
    } else {
        moved(h, d)
    }
}

fn top(c: &[i64]) -> i64 {
    c.iter().copied().max().unwrap_or(0)
}

fn cmp_col(c: &[i64], d: &[i64]) -> i32 {
    for j in (0..c.len()).rev() {
        if c[j] != d[j] {
            return if c[j] < d[j] { -1 } else { 1 };
        }
    }
    0
}

fn same(c: &[i64], d: &[i64]) -> bool {
    c == d
}

fn floor(A: &[Vec<i64>], j: usize, h: i64) -> i64 {
    if h == 0 {
        return 0;
    }
    let k = tier(h);
    let start = j.min(root_of_row(h) as usize);
    if root_of_row(h) >= 0 {
        for q in (0..=start).rev() {
            if q == j || A[j][q] >= key(k, q as i64) {
                return key(k, q as i64);
            }
        }
    }
    if k != 0 {
        key(k - 1, j as i64)
    } else {
        0
    }
}

fn prev(A: &[Vec<i64>], j: usize, h: i64) -> i64 {
    floor(A, j, h - 1)
}

fn next(A: &[Vec<i64>], j: usize, h: i64) -> i64 {
    let mut k = tier(h);
    let start = root_of_row(h) + 1;
    if start >= 0 {
        for q in (start as usize)..=j {
            if q == j || A[j][q] >= key(k, q as i64) {
                return key(k, q as i64);
            }
        }
    }
    k += 1;
    for q in 0..=j {
        if q == j || A[j][q] >= key(k, q as i64) {
            return key(k, q as i64);
        }
    }
    unreachable!()
}

// ---------------------------------------------------------------------------
// Mass profiles
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct Part {
    start: u64,
    end: u64,
    order: Vec<usize>,
    rows: Vec<Vec<Big>>,
    base: Big,
    total: Big,
}

#[derive(Clone)]
struct Profile {
    i: usize,
    parts: Vec<Part>,
    value: Big,
    total: Big,
    tail: u64,
}

fn binomial_sum(coeffs: &[Big], n: u64, integral: bool) -> Big {
    let mut b = Big::one();
    let mut sum = Big::zero();
    let mut r = 0u64;
    for i in 0..coeffs.len() {
        if integral || i > 0 {
            if n == r {
                break;
            }
            b = b.mul_u64(n - r);
            r += 1;
            b = b.div_rem_u64(r).0;
        }
        sum.add_assign(&b.mul(&coeffs[i]));
    }
    sum
}

fn differences(samples: &[Big]) -> Vec<Big> {
    let mut out = Vec::new();
    let mut cur = samples.to_vec();
    while !cur.is_empty() {
        out.push(cur[0].clone());
        if cur.len() == 1 {
            break;
        }
        let next: Vec<Big> = (1..cur.len()).map(|i| cur[i].sub(&cur[i - 1])).collect();
        cur = next;
    }
    while out.len() > 1 && out.last().unwrap().is_zero() {
        out.pop();
    }
    out
}

fn first_index<T, F: Fn(&T) -> bool>(arr: &[T], pred: F) -> usize {
    let mut l = 0usize;
    let mut r = arr.len();
    while l < r {
        let m = (l + r) >> 1;
        if pred(&arr[m]) {
            r = m;
        } else {
            l = m + 1;
        }
    }
    l
}

fn sum_before_layer(s: &Part, n: u64) -> Big {
    if n == 0 {
        s.base.clone()
    } else {
        s.base.add(&binomial_sum(s.rows.last().unwrap(), n, true))
    }
}

fn mass_at(profile: &Profile, h: i64) -> Big {
    if h == 0 {
        return Big::zero();
    }
    let k = tier(h) as u64;
    let q = root_of_row(h);
    if k >= profile.tail {
        let mut v = profile.total.add_u64(k - profile.tail);
        if q >= profile.i as i64 {
            v = v.add_u64(1);
        }
        return v;
    }
    let idx = first_index(&profile.parts, |p| k < p.end);
    let s = &profile.parts[idx];
    let t = k - s.start;
    let pos = first_index(&s.order, |p| *p as i64 > q);
    if pos == 0 {
        return sum_before_layer(s, t);
    }
    let j = pos - 1;
    sum_before_layer(s, t).add(&binomial_sum(&s.rows[j], t, false))
}

fn take_mass(p: &Profile, amount: &Big) -> Result<(i64, Big), String> {
    if amount.cmp(&p.total) == Ordering::Greater {
        let diff = amount.sub(&p.total).sub_u64(1);
        let k_big = diff.add_u64(p.tail);
        let k = k_big
            .to_u64()
            .ok_or_else(|| "label layer out of range".to_string())?;
        return Ok((key(k as i64, p.i as i64), amount.clone()));
    }
    let idx = first_index(&p.parts, |b| b.total.cmp(amount) != Ordering::Less);
    let s = &p.parts[idx];
    let mut l = 0u64;
    let mut r = s.end - s.start;
    while r - l > 1 {
        let m = (l + r) >> 1;
        if sum_before_layer(s, m).cmp(amount) == Ordering::Less {
            l = m;
        } else {
            r = m;
        }
    }
    let b = sum_before_layer(s, l);
    let rem = amount.sub(&b);
    let j = first_index(&s.rows, |c| {
        binomial_sum(c, l, false).cmp(&rem) != Ordering::Less
    });
    let val = binomial_sum(&s.rows[j], l, false);
    Ok((key((s.start + l) as i64, s.order[j] as i64), b.add(&val)))
}

fn add_profile(
    p: &mut Vec<Profile>,
    c: &[i64],
    breaks: &mut BTreeSet<u64>,
) -> Result<Big, String> {
    let i = c.len();
    let mut terms: Vec<(usize, i64)> = Vec::new();
    let mut value = Big::one();
    let mut last: i64 = -1;
    for j in 0..i {
        if c[j] != 0 {
            let h = c[j];
            let k = tier(h);
            if k > last {
                last = k;
            }
            breaks.insert(k as u64);
            breaks.insert((k + 1) as u64);
            value.add_assign(&mass_at(&p[j], h));
            terms.push((j, h));
        }
    }
    let mut total = Big::zero();
    let mut parts = Vec::new();
    if !terms.is_empty() {
        let last_tier = last as u64;
        let cuts: Vec<u64> = breaks
            .iter()
            .copied()
            .filter(|k| *k <= last_tier + 1)
            .collect();
        for b in 1..cuts.len() {
            let start = cuts[b - 1];
            let end = cuts[b];
            let mut order: Vec<usize> = Vec::new();
            for q in 0..i {
                if c[q] >= key(start as i64, q as i64) {
                    order.push(q);
                }
            }
            order.push(i);
            let mut samples: Vec<Vec<Big>> = vec![Vec::new(); order.len()];
            let length = ((end - start) as usize).min(i + 1);
            for u in 0..length {
                let k = start + u as u64;
                let mut sum = Big::zero();
                for (jj, &q) in order.iter().enumerate() {
                    let h = key(k as i64, q as i64);
                    let mut delta = value.clone();
                    for &(a_idx, t) in &terms {
                        delta.sub_assign(&mass_at(&p[a_idx], t.min(h)));
                    }
                    sum.add_assign(&delta);
                    samples[jj].push(sum.clone());
                }
            }
            let rows: Vec<Vec<Big>> = samples.iter().map(|s| differences(s)).collect();
            let mut part = Part {
                start,
                end,
                order,
                rows,
                base: total,
                total: Big::zero(),
            };
            part.total = sum_before_layer(&part, end - start);
            total = part.total.clone();
            parts.push(part);
        }
    }
    let tail = (last + 1) as u64;
    p.push(Profile {
        i,
        parts,
        value: value.clone(),
        total,
        tail,
    });
    Ok(value)
}

fn read_column(p: &[Profile], v: &Big) -> Result<Vec<i64>, String> {
    let mut c = vec![0i64; p.len()];
    let mut v = v.clone();
    for j in (0..c.len()).rev() {
        if v.cmp(&p[j].value) == Ordering::Greater {
            let diff = v.sub(&p[j].value);
            let (h, b) = take_mass(&p[j], &diff)?;
            c[j] = h;
            v.sub_assign(&b);
        }
    }
    if v != Big::one() {
        return Err("column value could not be decomposed exactly".to_string());
    }
    Ok(c)
}

fn encode(word: &[Big]) -> Result<Vec<Vec<i64>>, String> {
    let mut p: Vec<Profile> = Vec::new();
    let mut cuts: BTreeSet<u64> = BTreeSet::new();
    cuts.insert(0);
    let mut out = Vec::with_capacity(word.len());
    for v in word {
        let c = read_column(&p, v)?;
        let built = add_profile(&mut p, &c, &mut cuts)?;
        if built != *v {
            return Err("column value reconstruction mismatch".to_string());
        }
        out.push(c);
    }
    Ok(out)
}

fn decode(A: &[Vec<i64>]) -> Result<Vec<Big>, String> {
    let mut p: Vec<Profile> = Vec::new();
    let mut cuts: BTreeSet<u64> = BTreeSet::new();
    cuts.insert(0);
    let mut out = Vec::with_capacity(A.len());
    for c in A {
        let d = p.len();
        let v = add_profile(&mut p, c, &mut cuts)?;
        let rec = p.pop().unwrap();
        let r = read_column(&p, &v)?;
        p.push(rec);
        if c.len() != d || !same(c, &r) {
            return Err(format!("column {} failed readback check", d + 1));
        }
        out.push(v);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Columns and rewrites
// ---------------------------------------------------------------------------

fn lower(A: &[Vec<i64>], c: &[i64]) -> Option<Vec<i64>> {
    let h = top(c);
    if h == 0 {
        return None;
    }
    let r = c.iter().rposition(|&z| z == h).unwrap();
    let mut out = A[r].clone();
    out.push(prev(A, r, h));
    out.extend_from_slice(&c[r + 1..]);
    Some(out)
}

fn up(A: &[Vec<i64>], c: &[i64]) -> Result<Vec<i64>, String> {
    let mut peak = 0i64;
    for j in (0..c.len()).rev() {
        let h = next(A, j, c[j]);
        if h > peak && A[j].iter().enumerate().all(|(i, v)| c[i] == *v) {
            let mut out: Vec<i64> = A[j]
                .iter()
                .enumerate()
                .map(|(i, z)| (*z).min(floor(A, i, h)))
                .collect();
            out.push(h);
            out.extend_from_slice(&c[j + 1..]);
            return Ok(out);
        }
        if c[j] > peak {
            peak = c[j];
        }
    }
    Err("no usable successor column".to_string())
}

#[derive(Clone)]
struct Gate {
    m: usize,
    c: Vec<i64>,
    h: i64,
    a: usize,
    w: usize,
}

fn gate(m: usize, c: Vec<i64>) -> Result<Gate, String> {
    let h = top(&c);
    let a = c.iter().rposition(|&z| z == h);
    match a {
        Some(a) if h != 0 && a < m => Ok(Gate {
            m,
            c,
            h,
            a,
            w: m - a,
        }),
        _ => Err("control column has no bad root".to_string()),
    }
}

fn copy_column(A: &[Vec<i64>], a: usize, d: usize, old: &[i64]) -> Vec<i64> {
    let z = a + d;
    let b = shift(old[a], a, d as i64);
    let mut out = old[..a].to_vec();
    for j in a..z {
        out.push(A[z][j].min(floor(A, j, b)));
    }
    for j in a..old.len() {
        out.push(shift(old[j], a, d as i64));
    }
    out
}

fn at(A: &[Vec<i64>], g: &Gate, i: usize, virtual_end: bool) -> Vec<i64> {
    if i == g.m {
        return if virtual_end {
            g.c.clone()
        } else {
            lower(A, &g.c).unwrap()
        };
    }
    let u = g.a + 1 + (i - g.a - 1) % g.w;
    let old: &[i64] = if u == g.m && virtual_end {
        &g.c
    } else {
        &A[u]
    };
    copy_column(A, g.a, i - u, old)
}

#[derive(Clone)]
struct Ctx {
    gate: Gate,
    x: usize,
    v: usize,
    f: usize,
    relative: bool,
}

fn locate(A: &[Vec<i64>], cache: &mut Vec<Option<Gate>>) -> Result<Option<Ctx>, String> {
    if A.len() < 3 {
        return Ok(None);
    }
    if cache.is_empty() {
        if cache.len() < 3 {
            cache.resize(3, None);
        }
        cache[2] = Some(gate(1, up(A, &A[1])?)?);
    }
    let mut i = cache.len() - 1;
    while i < A.len() {
        let mut g = cache[i]
            .clone()
            .ok_or_else(|| "missing cached gate".to_string())?;
        let d = cmp_col(&at(A, &g, i, false), &A[i]);
        if d < 0 {
            let a = g.a;
            let w = g.w;
            let v = a + ((i - a - 1) / w) * w;
            if !(a < v && v < i) {
                return Err("first mismatch disagrees with copy period".to_string());
            }
            let f = i - (v - a);
            return Ok(Some(Ctx {
                gate: g,
                x: i,
                v,
                f,
                relative: false,
            }));
        }
        if d > 0 {
            g = gate(i, up(A, &A[i])?)?;
        }
        if cache.len() <= i + 1 {
            cache.resize(i + 2, None);
        }
        cache[i + 1] = Some(g);
        i += 1;
    }
    Ok(None)
}

struct Project {
    f: Vec<Vec<i64>>,
    r: usize,
    k: i64,
    seam: bool,
    d_lower: Vec<i64>,
}

fn project(A: &[Vec<i64>], g: &Ctx) -> Result<Project, String> {
    let a = g.gate.a;
    let x = g.x;
    let v = g.v;
    let f = g.f;
    let d = v - a;
    let c = &A[x];
    let mut u = vec![0i64; f];
    let mut stop: i64 = -1;
    for j in (a..f).rev() {
        let z = c[j + d];
        let q = root_of_row(z);
        let crossing = j == a
            && (0..(v - a)).any(|off| c[a + off] > floor(A, a + off, z));
        if crossing {
            stop = a as i64;
            if a as i64 <= q && q < v as i64 {
                u[j] = key(tier(z), a as i64);
            } else {
                let zz = if q == v as i64 { moved(z, -(d as i64)) } else { z };
                u[j] = next(A, a, zz);
            }
            break;
        }
        if q >= v as i64 {
            u[j] = moved(z, -(d as i64));
        } else if q >= a as i64 {
            stop = j as i64;
            u[j] = key(tier(z), a as i64);
            break;
        } else {
            u[j] = z;
        }
    }
    if stop >= 0 {
        let y = u[stop as usize];
        if !u[(stop as usize + 1)..].iter().all(|&e| e < y) {
            return Err("projection left a higher unprocessed parent".to_string());
        }
        for j in 0..(stop as usize) {
            u[j] = A[stop as usize][j].min(floor(A, j, y));
        }
    } else {
        for j in 0..a {
            u[j] = c[j];
        }
    }
    let k = top(&u);
    let r = u.iter().rposition(|&z| z == k).unwrap();
    let ff = A[..f].to_vec();
    let mut f_table = ff;
    f_table.push(u.clone());
    if k == 0 || cmp_col(&u, &A[f]) <= 0 {
        return Err("projection did not raise the first changed column".to_string());
    }
    let low_u = lower(A, &u).ok_or_else(|| "projection has no lower".to_string())?;
    let left = copy_column(A, a, d, &low_u);
    let right = copy_column(A, a, d, &u);
    if cmp_col(&left, c) >= 0 || cmp_col(c, &right) > 0 {
        return Err("last column outside projected interval".to_string());
    }
    let d_lower = lower(A, c).ok_or_else(|| "last column has no lower".to_string())?;
    let seam = !same(&left, &d_lower);
    Ok(Project {
        f: f_table,
        r,
        k,
        seam,
        d_lower,
    })
}

fn paste(A: &[Vec<i64>], t: usize, f: Vec<Vec<i64>>) -> Result<Vec<Vec<i64>>, String> {
    let flen = f.len();
    let d = flen as i64 - t as i64;
    let mut out = f;
    for c in &A[t..] {
        let mut p = c[..t.min(flen)].to_vec();
        if d > 0 {
            p.extend(vec![0i64; d as usize]);
        } else if d < 0 {
            for i in flen..t {
                if c[i] != 0 {
                    return Err("deleted interval still has references".to_string());
                }
            }
        }
        p.extend(c[t..].iter().map(|&z| shift(z, t, d)));
        out.push(p);
    }
    Ok(out)
}

fn child(A: &[Vec<i64>], i: usize, a: usize) -> Result<usize, String> {
    for j in (a + 1)..i {
        if A[i][j] != 0 {
            return Ok(j);
        }
    }
    if i > a && A[i][a] != 0 {
        Ok(i)
    } else {
        Err("bottom ancestor chain does not reach root column".to_string())
    }
}

fn end_index(A: &[Vec<i64>], a: usize, h: i64) -> i64 {
    let mut found: i64 = -1;
    for j in (0..A.len()).rev() {
        if j > a && A[j][a] > h {
            found = j as i64;
            break;
        }
    }
    if found < 0 {
        return -1;
    }
    let i = found as usize;
    let b = match child(A, i, a) {
        Ok(b) => b,
        Err(_) => return -1,
    };
    for j in (0..A.len()).rev() {
        if j == b || (j > b && A[j][b] != 0) {
            return j as i64;
        }
    }
    -1
}

fn split(A: &[Vec<i64>], a: usize, h: i64, l: usize) -> Result<Vec<Vec<i64>>, String> {
    let c = &A[l];
    let m = top(c);
    let y = c.iter().rposition(|&z| z == m).unwrap();
    let r = root_of_row(m);
    let mut t: Vec<Vec<i64>> = A[..=a].to_vec();
    let mut first = A[a].clone();
    first.push(h);
    t.push(first);
    for i in (a + 1)..l {
        let col = copy_column(&t, a, 1, &A[i]);
        t.push(col);
    }
    let raw = copy_column(&t, a, 1, c);
    let label = if r == a as i64 && m <= h {
        m
    } else {
        shift(m, a, 1)
    };
    let z: i64 = if y == a && m <= h && end_index(A, r as usize, m) <= l as i64 {
        a as i64
    } else if y < a {
        y as i64
    } else {
        (y + 1) as i64
    };
    let mut last_col = Vec::with_capacity(raw.len());
    for (i, b) in raw.iter().enumerate() {
        let bound = if i as i64 <= z {
            floor(&t, i, label)
        } else {
            prev(&t, i, label)
        };
        last_col.push((*b).min(bound));
    }
    t.push(last_col);
    paste(A, l + 1, t)
}

fn change(A: &[Vec<i64>], g: &Ctx, protect: bool) -> Result<Vec<Vec<i64>>, String> {
    let a = g.gate.a;
    let x = g.x;
    let v = g.v;
    let f = g.f;
    let h = g.gate.h;
    if h == next(A, a, 0) {
        return paste(A, v, A[..a].to_vec());
    }
    let mut proj = project(A, g)?;
    let b = child(A, x, a)?;
    let more = x + 1 < A.len() && A[x + 1][b] != 0;
    let q = root_of_row(proj.k);
    let u = root_of_row(h);
    let r = proj.r;
    let low = r == a && proj.k < h;
    let cut = low && A[x][v] < proj.k;
    let cap = low && proj.seam && !cut && proj.d_lower[v] < proj.k;
    let e0 = if low { end_index(A, q as usize, proj.k) } else { -1 };
    let e2 = end_index(A, a, h);
    let e1 = if u < a as i64 {
        end_index(A, u as usize, h)
    } else {
        e2
    };
    let active = more || (proj.seam && !(cap && e0 > x as i64));
    let t = if active { b } else { x + 1 };
    let mut root = a;
    let mut mask = h;
    let mut l = e2;
    if u < a as i64 && e1 >= t as i64 && A[t..].iter().any(|c| c[a] >= h) {
        root = u as usize;
        l = e1;
    }
    if (cut || (cap && active && !more && e2 <= x as i64)) && e0 >= t as i64 {
        root = q as usize;
        mask = proj.k;
        l = e0;
    }
    let guard = l >= t as i64;
    let spacer = protect
        && guard
        && (root as i64) < q
        && q <= a as i64
        && end_index(A, q as usize, proj.k) >= x as i64;
    if spacer {
        let big_h = prev(A, a, h);
        let mut col: Vec<i64> = A[a]
            .iter()
            .enumerate()
            .map(|(i, y)| (*y).min(floor(A, i, big_h)))
            .collect();
        col.push(big_h);
        col.extend(vec![0i64; f - a]);
        proj.f.push(col);
    }
    if guard {
        let s = split(A, root, mask, l as usize)?;
        paste(&s, root + 1, proj.f)
    } else {
        paste(A, t, proj.f)
    }
}

fn from_raised_prefix(A: &[Vec<i64>], f: usize, g: &Gate) -> Result<bool, String> {
    if f == g.m {
        return Ok(true);
    }
    let mut t = gate(f, up(A, &A[f])?)?;
    for i in (f + 1)..=g.m {
        let rhs = if i == g.m { &g.c } else { &A[i] };
        let d = cmp_col(&at(A, &t, i, false), rhs);
        if d < 0 {
            return Ok(false);
        }
        if d > 0 && i < g.m {
            t = gate(i, up(A, &A[i])?)?;
        }
    }
    Ok(true)
}

fn later_gate(A: &[Vec<i64>], first: &Ctx) -> Result<Ctx, String> {
    if A.len() >= 2 {
        for m in ((first.gate.m + 1)..=(A.len() - 2)).rev() {
            let g = gate(m, up(A, &A[m])?)?;
            for x in (m + 1)..A.len() {
                let d = cmp_col(&at(A, &g, x, false), &A[x]);
                if d == 0 {
                    continue;
                }
                if d < 0 {
                    let a = g.a;
                    let w = g.w;
                    let v = a + ((x - a - 1) / w) * w;
                    let f = x - v + a;
                    if from_raised_prefix(A, f, &g)? {
                        return Ok(Ctx {
                            gate: g,
                            x,
                            v,
                            f,
                            relative: true,
                        });
                    }
                }
                break;
            }
        }
    }
    Ok(first.clone())
}

fn shortest_gate(A: &[Vec<i64>], first: &Ctx) -> Result<Ctx, String> {
    let x = first.x;
    let mut best = first.clone();
    let mut m = x as i64 - 1;
    while m >= 1 && best.gate.w > 1 {
        let mu = m as usize;
        let g = gate(mu, up(A, &A[mu])?)?;
        if g.w < best.gate.w {
            let mut ok = true;
            for j in (mu + 1)..x {
                if cmp_col(&at(A, &g, j, false), &A[j]) != 0 {
                    ok = false;
                    break;
                }
            }
            if ok && cmp_col(&at(A, &g, x, false), &A[x]) < 0 {
                let a = g.a;
                let w = g.w;
                let v = a + ((x - a - 1) / w) * w;
                let f = x - v + a;
                best = Ctx {
                    gate: g,
                    x,
                    v,
                    f,
                    relative: false,
                };
            }
        }
        m -= 1;
    }
    if !from_raised_prefix(A, best.f, &best.gate)? {
        return Err("shortest period unreachable from raised prefix".to_string());
    }
    Ok(best)
}

fn contract(A: &[Vec<i64>]) -> Option<(Ctx, Vec<Vec<i64>>)> {
    let x = A.len().checked_sub(1)?;
    let h = top(&A[x]);
    if h == 0 {
        return None;
    }
    let m = A[x].iter().rposition(|&z| z == h)?;
    let w = x - m;
    if m < w {
        return None;
    }
    let a = m - w;
    let c = up(A, &A[m]).ok()?;
    let g = gate(m, c.clone()).ok()?;
    if g.a != a || shift(g.h, a, w as i64) != h {
        return None;
    }
    for i in (m..=x).rev() {
        if !same(&A[i], &at(A, &g, i, i == x)) {
            return None;
        }
    }
    let mut q = A[..m].to_vec();
    q.push(c);
    Some((
        Ctx {
            gate: g,
            x: m,
            v: m,
            f: m,
            relative: false,
        },
        q,
    ))
}

// ---------------------------------------------------------------------------
// Public entry points
// ---------------------------------------------------------------------------

fn parse_sequence(src: &str) -> Result<Vec<Big>, String> {
    let mut s = src.trim();
    if s.is_empty() || s == "∅" {
        return Ok(Vec::new());
    }
    if (s.starts_with('[') && s.ends_with(']')) || (s.starts_with('(') && s.ends_with(')')) {
        s = s[1..s.len() - 1].trim();
    }
    if s.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for token in s.split(|c: char| c == ',' || c == '，' || c.is_whitespace()) {
        if token.is_empty() {
            continue;
        }
        if !token.chars().all(|c| c.is_ascii_digit()) {
            return Err("expected positive integers separated by commas or spaces".to_string());
        }
        out.push(Big::from_dec(token)?);
    }
    Ok(out)
}

fn read_sequence(src: &str) -> Result<Vec<Big>, String> {
    let s = parse_sequence(src)?;
    if let Some(first) = s.first() {
        if first != &Big::one() {
            return Err("non-empty 1-Y expression must start with 1".to_string());
        }
    }
    if s.iter().any(|x| x.is_zero()) {
        return Err("every entry must be a positive integer".to_string());
    }
    Ok(s)
}

fn show_sequence(seq: &[Big]) -> String {
    if seq.is_empty() {
        return "∅".to_string();
    }
    seq.iter()
        .map(|v| v.to_dec())
        .collect::<Vec<_>>()
        .join(",")
}

/// Normalize a 1-Y sequence, returning its standard representative.
///
/// `max_columns` and `max_steps` bound the rewrite; the defaults match the
/// reference converter (2000 columns, 20000 rewrites).
fn normalize_sequence(seq: &[Big], max_columns: usize, max_steps: usize) -> Result<Vec<Big>, String> {
    let mut steps = 0usize;
    if seq.len() > max_columns {
        return Err("input exceeds column budget".to_string());
    }
    let fast_limit = 2048 + 64 * seq.len();
    let mut cache: Vec<Option<Gate>> = Vec::new();
    let mut a = encode(seq)?;
    loop {
        let found = locate(&a, &mut cache)?;
        let Some(mut g) = found else { break };
        if steps >= max_steps {
            return Err("rewrite budget exceeded before reaching the standard form".to_string());
        }
        let protect = steps >= fast_limit;
        let short = if protect { None } else { contract(&a) };
        if protect {
            g = shortest_gate(&a, &g)?;
        } else if short.is_none() {
            g = later_gate(&a, &g)?;
        }
        let (q, final_g) = if let Some((sctx, q)) = short {
            (q, sctx)
        } else {
            let q = change(&a, &g, protect)?;
            (q, g)
        };
        if q.len() > max_columns {
            return Err("intermediate expression exceeds column budget".to_string());
        }
        if !(final_g.f < q.len() && cmp_col(&q[final_g.f], &a[final_g.f]) > 0) {
            return Err("rewrite did not raise the first changed column".to_string());
        }
        steps += 1;
        a = q;
        if final_g.f < 2 {
            cache.clear();
        } else if cache.len() > final_g.f + 1 {
            cache.truncate(final_g.f + 1);
        }
    }
    let result = decode(&a)?;
    if locate(&a, &mut Vec::new())?.is_some() {
        return Err("result failed independent standardness check".to_string());
    }
    Ok(result)
}

/// Parse a 1-Y expression and return its standard representative as text.
pub fn normalize_text(src: &str) -> Result<String, String> {
    let seq = read_sequence(src)?;
    let out = normalize_sequence(&seq, 2000, 20000)?;
    Ok(show_sequence(&out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_normalizations() {
        let cases = [
            ("1,3,10", "1,4"),
            ("1,4", "1,4"),
            ("1,3,9", "1,3,9"),
            ("1,5", "1,5"),
            ("1,4,5,6", "1,4,5,6"),
        ];
        for (src, want) in cases {
            assert_eq!(normalize_text(src).unwrap(), want, "{src}");
        }
    }
}
