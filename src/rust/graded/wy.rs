//! Weak-magma ω-Y: multiscale ancestor tables, encode/decode/standard/step.

use crate::Big;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;

pub const END: [i64; 3] = [1, 0, 0];
pub type Addr = Vec<[i64; 3]>;
pub type Column = Vec<Addr>;
pub type Table = Vec<Column>;
pub type Word = Vec<Big>;

#[derive(Clone, Debug)]
pub enum WyErr {
    Msg(String),
    Compress,
}

impl fmt::Display for WyErr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WyErr::Msg(s) => f.write_str(s),
            WyErr::Compress => f.write_str("compressed table required"),
        }
    }
}

pub type Res<T> = Result<T, WyErr>;

pub fn msg<T>(s: &str) -> Res<T> {
    Err(WyErr::Msg(s.to_string()))
}

pub fn bottom() -> Addr {
    Vec::new()
}

pub fn extend(h: &Addr, p: i64, d: i64) -> Res<Addr> {
    if d < 0
        || p < 0
        || (!h.is_empty() && (h[h.len() - 2][1] >= p || h[h.len() - 2][2] <= d))
    {
        return msg("invalid address extension");
    }
    let mut out = if h.is_empty() {
        Vec::new()
    } else {
        h[..h.len() - 1].to_vec()
    };
    out.push([0, p, d]);
    out.push(END);
    Ok(out)
}

pub fn root(h: &Addr) -> i64 {
    if h.is_empty() {
        -1
    } else {
        h[h.len() - 2][1]
    }
}

pub fn degree(h: &Addr) -> i64 {
    if h.is_empty() {
        -1
    } else {
        h[h.len() - 2][2]
    }
}

pub fn pairs(h: &Addr) -> Vec<(i64, i64)> {
    if h.is_empty() {
        return Vec::new();
    }
    h[..h.len() - 1].iter().map(|t| (t[1], t[2])).collect()
}

pub fn moved(h: &Addr, a: i64, delta: i64) -> Addr {
    if delta == 0 || root(h) < a {
        return h.clone();
    }
    let mut out: Addr = h[..h.len() - 1]
        .iter()
        .map(|t| [0, if t[1] >= a { t[1] + delta } else { t[1] }, t[2]])
        .collect();
    out.push(END);
    out
}

pub fn peak(c: &[Addr]) -> Addr {
    c.iter().max().cloned().unwrap_or_default()
}

pub fn bad_root(c: &[Addr]) -> i64 {
    let h = peak(c);
    if h.is_empty() {
        return -1;
    }
    let idx = c.iter().rposition(|x| *x == h).unwrap();
    idx as i64
}

fn lower_bound<T: Ord>(seq: &[T], x: &T) -> usize {
    let mut lo = 0usize;
    let mut hi = seq.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        if seq[mid] < *x {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

fn upper_bound<T: Ord>(seq: &[T], x: &T) -> usize {
    let mut lo = 0usize;
    let mut hi = seq.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        if seq[mid] <= *x {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

#[derive(Clone, Debug)]
pub struct Profile {
    pub index: usize,
    pub value: Big,
    pub available: Column,
    pub sums: Vec<Big>,
}

impl Profile {
    pub fn through(&self, h: &Addr) -> Vec<(Addr, Big)> {
        let mut out = Vec::new();
        let k = upper_bound(&self.available, h);
        for j in 0..k {
            let prev = if j > 0 {
                self.sums[j - 1].clone()
            } else {
                Big::zero()
            };
            out.push((
                self.available[j].clone(),
                self.sums[j].sub(&prev),
            ));
        }
        if !h.is_empty() && h[0][1] == self.index as i64 {
            for d in 0..=degree(h) {
                out.push((extend(&bottom(), self.index as i64, d).unwrap(), Big::one()));
            }
        }
        out
    }

    pub fn mass(&self, h: &Addr) -> Res<Big> {
        if h.is_empty() {
            return Ok(Big::zero());
        }
        if h[0][1] == self.index as i64 {
            if h.len() != 2 {
                return msg("top free address has extra suffix");
            }
            let base = self.sums.last().cloned().unwrap_or_else(Big::zero);
            return Ok(base.add_u64((degree(h) + 1) as u64));
        }
        let k = lower_bound(&self.available, h);
        if k >= self.available.len() || self.available[k] != *h {
            return msg("address not available in this column");
        }
        Ok(self.sums[k].clone())
    }

    pub fn take(&self, amount: &Big) -> Res<(Addr, Big)> {
        let k = lower_bound(&self.sums, amount);
        if k < self.sums.len() {
            return Ok((self.available[k].clone(), self.sums[k].clone()));
        }
        let base = self.sums.last().cloned().unwrap_or_else(Big::zero);
        let d = amount.sub(&base).sub_u64(1);
        let di = d
            .to_i64()
            .ok_or_else(|| WyErr::Msg("degree out of range".to_string()))?;
        Ok((extend(&bottom(), self.index as i64, di)?, amount.clone()))
    }

    pub fn floor(&self, h: &Addr, strict: bool) -> Addr {
        if h.is_empty() || h[0][1] > self.index as i64 {
            return h.clone();
        }
        if h[0][1] == self.index as i64 {
            let d = h[0][2] - if strict || h.len() > 2 { 1 } else { 0 };
            if d >= 0 {
                return extend(&bottom(), self.index as i64, d).unwrap();
            }
        }
        let k = if strict {
            lower_bound(&self.available, h)
        } else {
            upper_bound(&self.available, h)
        };
        if k > 0 {
            self.available[k - 1].clone()
        } else {
            bottom()
        }
    }
}

pub(crate) fn profile(
    profiles: &[Profile],
    c: &Column,
    value: &Big,
    adaptive: bool,
) -> Res<Profile> {
    let i = c.len();
    let mut losses: BTreeMap<Addr, Big> = BTreeMap::new();
    for (j, h) in c.iter().enumerate() {
        if !h.is_empty() {
            if adaptive && h[0][1] == j as i64 && degree(h) > 48 {
                return Err(WyErr::Compress);
            }
            for (b, mass) in profiles[j].through(h) {
                let e = losses.entry(b).or_insert_with(Big::zero);
                *e = e.add(&mass);
            }
        }
    }
    if adaptive {
        let total: i64 = losses.keys().map(|k| 1 + degree(k)).sum();
        if total > 4096 + 24 * i as i64 {
            return Err(WyErr::Compress);
        }
    }
    let mut pre = value.clone();
    let mut keys: Column = Vec::new();
    let mut weights: Vec<Big> = Vec::new();
    for (h, loss) in losses.iter() {
        let deg = degree(h);
        for d in 0..deg {
            keys.push(extend(h, i as i64, d)?);
            weights.push(pre.clone());
        }
        pre = pre.sub(loss);
        keys.push(h.clone());
        weights.push(pre.clone());
    }
    if pre != Big::one() {
        return msg("column top difference is not 1");
    }
    let mut sums = Vec::with_capacity(weights.len());
    let mut acc = Big::zero();
    for w in weights {
        acc = acc.add(&w);
        sums.push(acc.clone());
    }
    Ok(Profile {
        index: i,
        value: value.clone(),
        available: keys,
        sums,
    })
}

pub(crate) fn read(profiles: &[Profile], mut value: Big) -> Res<Column> {
    let mut c = vec![bottom(); profiles.len()];
    for j in (0..c.len()).rev() {
        let p = &profiles[j];
        if value > p.value {
            let diff = value.sub(&p.value);
            let (col, used) = p.take(&diff)?;
            c[j] = col;
            value = value.sub(&used);
        }
    }
    if value != Big::one() {
        return msg("omega-Y column cannot be restored");
    }
    Ok(c)
}

pub(crate) fn save(profiles: &[Profile], c: &Column, check: bool) -> Res<Big> {
    if profiles.len() != c.len() {
        return msg("ancestor table columns are not contiguous");
    }
    let mut v = Big::one();
    for (i, h) in c.iter().enumerate() {
        if !h.is_empty() {
            v = v.add(&profiles[i].mass(h)?);
        }
    }
    if check && *c != read(profiles, v.clone())? {
        return msg("non-ordered table");
    }
    Ok(v)
}

pub fn copy_col(
    profiles: &[Profile],
    table: &[Column],
    old: &Column,
    a: usize,
    delta: usize,
) -> Res<Column> {
    let z = a + delta;
    let b = moved(&old[a], a as i64, delta as i64);
    let mut out: Column = old[..a].to_vec();
    for j in a..z {
        let f = profiles[j].floor(&b, false);
        out.push(std::cmp::min(table[z][j].clone(), f));
    }
    for h in &old[a..] {
        out.push(moved(h, a as i64, delta as i64));
    }
    Ok(out)
}

fn unpack(
    y: &[Big],
    check: bool,
    adaptive: bool,
) -> Res<(Table, Vec<Profile>)> {
    for v in y {
        if *v <= Big::zero() {
            return msg("all entries must be positive integers");
        }
    }
    if !y.is_empty() && y[0] != Big::one() {
        return msg("non-empty omega-Y must start with 1");
    }
    let mut profiles: Vec<Profile> = Vec::new();
    let mut table: Table = Vec::new();
    let mut gate: Option<(usize, usize)> = None;
    for (i, v) in y.iter().enumerate() {
        if super::budget::expired() {
            return msg("conversion budget exceeded");
        }
        let c = read(&profiles, v.clone())?;
        if check && i >= 1 {
            let mut renew = i == 1;
            if !renew {
                let (a, w) = gate.unwrap();
                let f = a + 1 + (i - a - 1) % w;
                let bound = copy_col(&profiles, &table, &table[f], a, i - f)?;
                let mut cr = c.clone();
                cr.reverse();
                let mut br = bound.clone();
                br.reverse();
                if cr > br {
                    return msg("entry exceeds standard return bound");
                }
                renew = c != bound;
            }
            if renew && i + 1 < y.len() {
                let next = v.add_u64(1);
                let bound = read(&profiles, next)?;
                let a = bad_root(&bound);
                gate = Some((a as usize, i - a as usize));
            }
        }
        table.push(c.clone());
        if i + 1 < y.len() {
            profiles.push(profile(&profiles, &c, v, adaptive)?);
        }
    }
    Ok((table, profiles))
}

pub fn packed(y: &[Big], check: bool) -> Res<(Table, Vec<Profile>)> {
    unpack(y, check, true)
}

pub fn encode(y: &[Big], check: bool) -> Res<Table> {
    Ok(packed(y, check)?.0)
}

fn plain_decode(table: &Table, check: bool) -> Res<Word> {
    let mut profiles: Vec<Profile> = Vec::new();
    let mut result: Word = Vec::new();
    for (j, c) in table.iter().enumerate() {
        if super::budget::expired() {
            return msg("conversion budget exceeded");
        }
        let v = save(&profiles, c, check)?;
        result.push(v.clone());
        if j + 1 < table.len() {
            profiles.push(profile(&profiles, c, &v, true)?);
        }
    }
    Ok(result)
}

pub fn decode(table: &Table, check: bool) -> Res<Word> {
    plain_decode(table, check)
}

pub fn standard(y: &[Big]) -> bool {
    encode(y, true).is_ok()
}

fn seam(table: &Table, profiles: &[Profile]) -> Res<(Column, i64)> {
    if table.is_empty() || peak(&table[table.len() - 1]).is_empty() {
        return Ok((Vec::new(), -1));
    }
    let c = &table[table.len() - 1];
    let a = bad_root(c);
    let pred = profiles[a as usize].floor(&c[a as usize], true);
    let mut out = table[a as usize].clone();
    out.push(pred);
    out.extend_from_slice(&c[a as usize + 1..]);
    Ok((out, a))
}

pub fn cut(y: &[Big], check: bool) -> Res<(Table, Column, i64)> {
    let (table, profiles) = packed(y, check)?;
    let (s, a) = seam(&table, &profiles)?;
    Ok((table, s, a))
}

fn explicit_step(y: &[Big], n: usize, check: bool) -> Res<Word> {
    let (table, mut profiles) = unpack(y, check, true)?;
    let (seam, a) = seam(&table, &profiles)?;
    if n == 0 || a < 0 {
        return Ok(y[..y.len() - 1].to_vec());
    }
    let x = y.len() - 1;
    let width = x - a as usize;
    let mut out: Table = table[..table.len() - 1].to_vec();
    let mut vals: Word = y[..y.len() - 1].to_vec();
    for i in x..(x + n * width) {
        if super::budget::expired() {
            return msg("conversion budget exceeded");
        }
        let c = if i == x {
            seam.clone()
        } else {
            let f = a as usize + 1 + (i - a as usize - 1) % width;
            copy_col(&profiles, &out, &out[f], a as usize, i - f)?
        };
        let v = save(&profiles, &c, false)?;
        out.push(c.clone());
        vals.push(v.clone());
        if i + 1 < x + n * width {
            profiles.push(profile(&profiles, &c, &v, true)?);
        }
    }
    Ok(vals)
}

pub fn step(y: &[Big], n: usize, check: bool) -> Res<Word> {
    explicit_step(y, n, check)
}

pub fn rows(y: &[Big], check: bool) -> Res<Vec<Vec<(Addr, i64)>>> {
    let (table, mut profiles) = unpack(y, check, false)?;
    if !table.is_empty() {
        profiles.push(profile(
            &profiles,
            &table[table.len() - 1],
            &y[y.len() - 1],
            false,
        )?);
    }
    let mut result = Vec::new();
    for (i, p) in profiles.iter().enumerate() {
        let mut col = Vec::new();
        for h in &p.available {
            if root(h) < i as i64 {
                let mut found = None;
                for j in (0..i).rev() {
                    if table[i][j] >= *h && profiles[j].floor(h, false) == *h {
                        found = Some(j as i64);
                        break;
                    }
                }
                if let Some(j) = found {
                    col.push((h.clone(), j));
                }
            }
        }
        result.push(col);
    }
    Ok(result)
}

pub fn cmp_addr(a: &Addr, b: &Addr) -> Ordering {
    a.cmp(b)
}
