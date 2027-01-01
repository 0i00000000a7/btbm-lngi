//! Embedding limit and native BT standardness.

use super::bt::{parse_bt, reachable_stream, BtCol, BtForest};
use super::wy::{self, Addr, Column};
use crate::Big;
use std::sync::OnceLock;

fn limit() -> &'static BtForest {
    static LIMIT: OnceLock<BtForest> = OnceLock::new();
    LIMIT.get_or_init(|| parse_bt("(0)(1^(2,2)(3))").unwrap())
}

pub fn limit_ref() -> &'static BtForest {
    limit()
}

pub fn bt_standard(b: &BtForest) -> bool {
    b < limit() && reachable_stream(limit(), b)
}

fn vector(h: &Addr, x: i64, dim: i64) -> Vec<i64> {
    let mut j = 0usize;
    let mut result = Vec::new();
    let mut d = dim;
    loop {
        while j + 1 < h.len() && h[j][2] > d {
            j += 1;
        }
        result.push(if j + 1 < h.len() { h[j][1] } else { x });
        if d == 0 {
            break;
        }
        d -= 1;
    }
    result
}

fn letter(x: i64, d: i64, q: i64) -> BtForest {
    let mut cols: Vec<BtCol> = Vec::new();
    for _ in 0..d {
        cols.push(vec![(x, BtForest::new()), (x, BtForest::new())]);
    }
    cols.push(vec![(x, BtForest::new()), (q, BtForest::new())]);
    BtForest(cols)
}

fn column(c: &Column, dim: i64) -> BtCol {
    let x = c.len() as i64;
    let mut h: Addr = wy::bottom();
    let mut v: Vec<i64> = Vec::new();
    let mut slots: BtCol = Vec::new();
    for a in (0..c.len()).rev() {
        if c[a] > h {
            h = c[a].clone();
            let new = vector(&h, x, dim);
            let mut j = 0usize;
            while j < v.len() && v[j] == new[j] {
                j += 1;
            }
            for k in j..=(dim as usize) {
                slots.push((a as i64, letter(x, dim - k as i64, new[k])));
            }
            v = new;
        }
    }
    slots
}

pub fn dimension(y: &[Big]) -> i64 {
    if y.len() > 1 {
        let v = y[1].to_i64().unwrap_or(2) - 2;
        v.max(0)
    } else {
        0
    }
}

pub fn fixed(y: &[Big], dim: i64, check: bool) -> Result<BtForest, String> {
    if dim < 0 || dimension(y) > dim {
        return Err("dimension too low or not a non-negative integer".to_string());
    }
    let table = wy::encode(y, check).map_err(|e| e.to_string())?;
    let mut out: Vec<BtCol> = Vec::new();
    for c in &table {
        out.push(column(c, dim));
    }
    Ok(BtForest(out))
}

pub fn embed(y: &[Big], check: bool) -> Result<BtForest, String> {
    fixed(y, dimension(y), check)
}
