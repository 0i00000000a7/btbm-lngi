//! Common-fixed-point helpers (only the epsilon floor used here).

use super::blocks;
use super::ordinal_y as oy;
use super::wy::Word;
use crate::Big;

pub fn floor_epsilon_y(y: &[Big]) -> Result<Word, String> {
    let mut y = y.to_vec();
    while !y.is_empty() {
        let p = blocks::split_y(&y, false)?[0].clone();
        let v = oy::log_omega(&oy::thin(&p)?)?;
        if p == v {
            return Ok(v);
        }
        if v > p {
            return Err("ordinary logarithm out of range".to_string());
        }
        y = v;
    }
    Ok(Vec::new())
}
