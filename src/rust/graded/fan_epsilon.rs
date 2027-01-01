//! BT ω-log/ω-power and the ε-number special cases.

use super::blocks;
use super::bt::{copy_forest, BtCol, BtForest};
use super::cross;
use super::embedding::bt_standard;
use super::ordinal_y as oy;
use super::wy::{self, Word};
use crate::Big;

pub fn root_forest() -> BtForest {
    BtForest(vec![Vec::new()])
}

pub fn weak_col() -> BtCol {
    vec![(0, BtForest::new())]
}

pub fn strong_col() -> BtCol {
    vec![(0, BtForest::new()), (0, BtForest::new())]
}

pub fn strong_forest() -> BtForest {
    BtForest(vec![strong_col()])
}

pub fn eps0() -> BtForest {
    let mut r = root_forest();
    r.push(strong_col());
    r
}

pub fn core(b: &BtForest) -> (BtForest, BtForest) {
    let w = weak_col();
    let j = b.iter().position(|c| *c == w).unwrap_or(b.len());
    let transformed: BtForest = b[j..]
        .iter()
        .map(|c| if *c == w { Vec::new() } else { c.clone() })
        .collect();
    let v = copy_forest(&transformed, 0, -(j as i64), -1, &BtForest::new());
    (BtForest(b[..j].to_vec()), v)
}

pub fn is_epsilon(b: &BtForest) -> bool {
    !b.is_empty()
        && *b != root_forest()
        && b[1..].iter().all(|c| !c.is_empty())
        && b.iter().all(|c| *c != weak_col())
}

pub fn attach(a: &BtForest, v: &BtForest) -> BtForest {
    let moved = copy_forest(v, 0, a.len() as i64, -1, &BtForest::new());
    let mut out = a.clone();
    for c in moved {
        out.push(if c.is_empty() { weak_col() } else { c });
    }
    out
}

pub fn log_bt(b: &BtForest, check: bool) -> Result<BtForest, String> {
    if b.is_empty()
        || !b[0].is_empty()
        || b[1..].iter().any(|c| c.is_empty())
        || (check && !bt_standard(b))
    {
        return Err("need standard BT single-root term".to_string());
    }
    let (a, v) = core(b);
    if a == root_forest() {
        return Ok(v);
    }
    blocks::add_bt(&[a, v], false)
}

pub fn exp_bt(b: &BtForest, check: bool) -> Result<BtForest, String> {
    if check && !bt_standard(b) {
        return Err("need standard BT term".to_string());
    }
    if b.is_empty() {
        return Ok(root_forest());
    }
    let chunks = blocks::split_bt(b, false)?;
    let (a, _) = core(&chunks[0]);
    if a != root_forest() && chunks[0] == a {
        let packed = blocks::pack_bt(&chunks[1..]);
        return Ok(attach(&a, &packed));
    }
    Ok(attach(&a, b))
}

pub fn log_y(y: &[Big]) -> Result<Word, String> {
    let th = oy::thin(y)?;
    oy::log_omega(&th)
}

pub fn epsilon_index(y: &[Big]) -> Result<Word, String> {
    let mut t = y.to_vec();
    loop {
        let u = oy::epsilon(&t)?;
        if u == y {
            return Ok(t);
        }
        if u < y.to_vec() || t.is_empty() {
            return Err("need epsilon number".to_string());
        }
        if t[t.len() - 1] == Big::one() {
            t.pop();
        } else {
            let j = cross::first(|i| {
                wy::step(&t, i as usize, false)
                    .ok()
                    .map(|s| oy::epsilon(&s).map(|e| e >= y.to_vec()).unwrap_or(false))
                    .unwrap_or(false)
            })?;
            t = wy::step(&t, j as usize, false).map_err(|e| e.to_string())?;
        }
    }
}

pub fn preceding(bt: bool, t: &[Big]) -> Option<Word> {
    if bt {
        return None;
    }
    let z = epsilon_index(t).ok()?;
    if z.is_empty() {
        return Some(Vec::new());
    }
    if z[z.len() - 1] == Big::one() {
        return oy::epsilon(&z[..z.len() - 1]).ok();
    }
    None
}
