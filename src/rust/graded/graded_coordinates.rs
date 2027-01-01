//! Global comparison coordinates for protection rounds.

use super::bt::{Idx, Key, Tag};
use super::pulse_caps as pc;
use std::collections::HashSet;

pub fn remap<F: FnMut(&Idx) -> Idx>(h: &Key, transform: &mut F) -> Key {
    if h.0.is_empty() {
        return h.clone();
    }
    let mut cols: Vec<Vec<(Tag, Key)>> = Vec::new();
    for c in &h.0 {
        let mut col = Vec::new();
        for (tag, t) in c {
            let idx = if tag.0 != 0 {
                tag.1.clone()
            } else {
                transform(&tag.1)
            };
            col.push((Tag(tag.0, idx), remap(t, transform)));
        }
        cols.push(col);
    }
    Key(cols)
}

fn bisect_right(bases: &[i64], index: i64) -> usize {
    let mut lo = 0usize;
    let mut hi = bases.len();
    while lo < hi {
        let mid = (lo + hi) / 2;
        if index < bases[mid] {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    lo
}

pub fn encode(h: &Key, bases: &[i64]) -> Key {
    let mut locate = |idx: &Idx| -> Idx {
        let index = match idx {
            Idx::Int(v) => *v,
            Idx::Pair(a, _) => *a,
        };
        let level = bisect_right(bases, index) as i64 - 1;
        let off = index - bases[level as usize];
        Idx::Pair(level, off)
    };
    remap(h, &mut locate)
}

pub fn decode(h: &Key, bases: &[i64]) -> Option<Key> {
    let mut bad = false;
    let mut locate = |idx: &Idx| -> Idx {
        let (level, index) = match idx {
            Idx::Pair(l, i) => (*l, *i),
            Idx::Int(v) => (*v, 0),
        };
        if level < 0 || level as usize >= bases.len() {
            bad = true;
            return Idx::Int(0);
        }
        let n = bases[level as usize] + index;
        if (level as usize) + 1 < bases.len() && n >= bases[(level as usize) + 1] {
            bad = true;
            return Idx::Int(0);
        }
        Idx::Int(n)
    };
    let out = remap(h, &mut locate);
    if bad {
        None
    } else {
        Some(out)
    }
}

pub fn local(key: &[Key], bases: &[i64]) -> Option<Vec<Key>> {
    let mut out = Vec::new();
    for h in key {
        let x = decode(h, bases)?;
        out.push(x);
    }
    Some(out)
}

pub fn available(t: &super::bt::BtForest, base: i64, bases: &[i64]) -> Vec<pc::Grade> {
    let mut res = Vec::new();
    for (qi, c) in t.iter().enumerate() {
        let q = base + qi as i64;
        for a in pc::weights(c, q) {
            let v: Vec<Key> = a.iter().map(|h| encode(h, bases)).collect();
            for i in 1..=v.len() {
                res.push(v[..i].to_vec());
            }
        }
        for (_, h) in c.iter() {
            if !h.is_empty() {
                let mut nb = bases.to_vec();
                nb.push(q + 1);
                res.extend(available(h, q + 1, &nb));
            }
        }
    }
    res
}

pub fn _unused(_h: &HashSet<u8>) {}
