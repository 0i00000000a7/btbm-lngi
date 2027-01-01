//! Components of both standard domains: ordinal sums and packing.
use crate::Big;

use super::bt::{copy_forest, BtForest};
use super::wy::{self, Word};
use super::embedding;

fn descending_y(chunks: Vec<Word>) -> Result<Vec<Word>, String> {
    for w in chunks.windows(2) {
        if w[0] < w[1] {
            return Err("root components must be non-increasing".to_string());
        }
    }
    Ok(chunks)
}

fn descending_bt(chunks: Vec<BtForest>) -> Result<Vec<BtForest>, String> {
    for w in chunks.windows(2) {
        if w[0] < w[1] {
            return Err("root components must be non-increasing".to_string());
        }
    }
    Ok(chunks)
}

pub fn split_y(y: &[Big], check: bool) -> Result<Vec<Word>, String> {
    if (!y.is_empty() && y[0] != Big::one()) || (check && !wy::standard(y)) {
        return Err("need standard weak omega-Y word".to_string());
    }
    let mut cuts: Vec<usize> = y
        .iter()
        .enumerate()
        .filter(|(_, t)| **t == Big::one())
        .map(|(i, _)| i)
        .collect();
    cuts.push(y.len());
    let mut chunks = Vec::new();
    for w in cuts.windows(2) {
        chunks.push(y[w[0]..w[1]].to_vec());
    }
    descending_y(chunks)
}

pub fn split_bt(b: &BtForest, check: bool) -> Result<Vec<BtForest>, String> {
    if (!b.is_empty() && !b[0].is_empty()) || (check && !embedding::bt_standard(b)) {
        return Err("need standard BT term below limit".to_string());
    }
    let mut cuts: Vec<usize> = b
        .iter()
        .enumerate()
        .filter(|(_, c)| c.is_empty())
        .map(|(i, _)| i)
        .collect();
    cuts.push(b.len());
    let mut chunks = Vec::new();
    for w in cuts.windows(2) {
        let a = w[0];
        let z = w[1];
        chunks.push(copy_forest(&BtForest(b[a..z].to_vec()), 0, -(a as i64), -1, &BtForest::new()));
    }
    descending_bt(chunks)
}

pub fn pack_y(chunks: &[Word]) -> Word {
    let mut out = Vec::new();
    for c in chunks {
        out.extend(c.iter().cloned());
    }
    out
}

pub fn pack_bt(chunks: &[BtForest]) -> BtForest {
    let mut result = BtForest::new();
    for c in chunks {
        let moved = copy_forest(c, 0, result.len() as i64, -1, &BtForest::new());
        result.extend(moved);
    }
    result
}

pub fn add_y(values: &[Word], check: bool) -> Result<Word, String> {
    let mut stack: Vec<Word> = Vec::new();
    for t in values {
        for c in split_y(t, check)? {
            while !stack.is_empty() && stack[stack.len() - 1] < c {
                stack.pop();
            }
            stack.push(c);
        }
    }
    Ok(pack_y(&stack))
}

pub fn add_bt(values: &[BtForest], check: bool) -> Result<BtForest, String> {
    let mut stack: Vec<BtForest> = Vec::new();
    for t in values {
        for c in split_bt(t, check)? {
            while !stack.is_empty() && stack[stack.len() - 1] < c {
                stack.pop();
            }
            stack.push(c);
        }
    }
    Ok(pack_bt(&stack))
}
