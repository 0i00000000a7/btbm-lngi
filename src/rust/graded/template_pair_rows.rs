//! Direct two/three-row parent-number transfer for double-bare letters.

use super::bt::{BtCol, BtForest};
use super::double_code as dc;
use super::graft_y as gy;
use super::plain_y;
use super::template_graft as tg;
use super::template_support as ts;
use super::template_weak as tw;
use super::template_y_weak as yy;
use super::template_y_weak_epsilon as ep;
use super::val::BV;
use crate::Big;
use std::collections::HashMap;

fn head() -> BtCol {
    tg::head_col()
}

pub fn y_limit() -> Vec<Big> {
    vec![Big::from_u64(4), Big::from_u64(8)]
}

pub fn y_three() -> Vec<Big> {
    vec![Big::from_u64(4), Big::from_u64(8), Big::from_u64(16)]
}

pub fn y_theta() -> Vec<Big> {
    vec![
        Big::from_u64(4),
        Big::from_u64(9),
        Big::from_u64(14),
        Big::from_u64(16),
    ]
}

pub fn b_three() -> BtForest {
    let mut f = BtForest(vec![head()]);
    for _ in 0..4 {
        f.push(vec![(1, BtForest::new())]);
    }
    f
}

pub fn b_limit() -> BtForest {
    let mut f = BtForest(vec![head()]);
    for _ in 0..3 {
        f.push(vec![(1, BtForest::new())]);
    }
    f
}

pub fn b_theta() -> BtForest {
    let hcol = BtForest(vec![vec![
        (2, BtForest::new()),
        (0, BtForest::new()),
    ]]);
    BtForest(vec![head(), vec![(1, hcol)]])
}

pub fn two_rows(t: &BV, source_bt: bool) -> Result<BV, String> {
    if !source_bt {
        let rows = super::wy::rows(t.y(), false).map_err(|e| e.to_string())?;
        let mut out = ts::root();
        for c in &rows[2..] {
            let mut col: BtCol = Vec::new();
            for (_, p) in c {
                col.push((p - 1, BtForest::new()));
            }
            out.push(col);
        }
        Ok(BV::Bt(out))
    } else {
        let mut table: plain_y::PTable =
            vec![(Vec::new(), false), (vec![0], false)];
        for c in &t.bt()[1..] {
            let ps: Vec<i64> = c.iter().map(|(p, _)| p + 1).collect();
            table.push((ps, false));
        }
        Ok(BV::Y(plain_y::decode(&table)))
    }
}

pub fn translate_letter(
    d: &BV,
    source_bt: bool,
    translate_leaf: &dyn Fn(&BV) -> Result<BV, String>,
    three: bool,
) -> Result<BV, String> {
    if !source_bt {
        let y = d.y();
        let lim = if three { y_three() } else { y_limit() };
        if y.is_empty() || y[0] != Big::from_u64(4) || y.as_slice() >= lim.as_slice() {
            return Err("exceeds the specified letter segment".to_string());
        }
        let mut w = super::strong::base_word();
        w.extend_from_slice(y);
        let start = yy::code(&w, false)?;
        let vals = yy::finite_labels(&[&start]);
        let prompt = yy::build(&start, Some(&vals))?;
        let small = two_rows(&BV::Y(prompt), false)?;
        let g = tw::code0(small.bt());
        let mut mapping: HashMap<BtForest, BtForest> = HashMap::new();
        for (v, tag) in &vals {
            let a = ep::cnf(&BV::Y(v.clone()), false)?;
            let mut leaf_map: HashMap<ep::NameVal, BV> = HashMap::new();
            for x in ep::leaves(&a) {
                if let ep::NameVal::Bv(b) = x {
                    leaf_map.insert(ep::NameVal::Bv(b.clone()), translate_leaf(&b)?);
                }
            }
            let t = ep::restore_cnf(&a, true, Some(&leaf_map))?;
            let mut key: BtForest = BtForest::new();
            for _ in 0..tag.len() {
                key.push(Vec::new());
            }
            mapping.insert(key, t.into_bt());
        }
        let out = tw::build(&g, Some(&mapping), &[], 0)?;
        Ok(BV::Bt(BtForest(out[1..].to_vec())))
    } else {
        let b = d.bt();
        let lim = if three { b_three() } else { b_limit() };
        if b.is_empty() || b[0] != head() || *b >= lim {
            return Err("exceeds the specified letter segment".to_string());
        }
        let mut rooted = BtForest(vec![Vec::new()]);
        rooted.extend(b.iter().cloned());
        let start = tw::code0(&rooted);
        let vals = tw::finite_labels(&[&start]);
        let prompt = tw::build(&start, Some(&vals), &[], 0)?;
        let small = two_rows(&BV::Bt(prompt), true)?;
        let g = yy::code(small.y(), true)?;
        let mut mapping: HashMap<Vec<Big>, Vec<Big>> = HashMap::new();
        for (v, tag) in &vals {
            let a = ep::cnf(&BV::Bt(v.clone()), true)?;
            let mut leaf_map: HashMap<ep::NameVal, BV> = HashMap::new();
            for x in ep::leaves(&a) {
                if let ep::NameVal::Bv(b) = x {
                    leaf_map.insert(ep::NameVal::Bv(b.clone()), translate_leaf(&b)?);
                }
            }
            let t = ep::restore_cnf(&a, false, Some(&leaf_map))?;
            let key = vec![Big::one(); tag.len()];
            mapping.insert(key, t.into_y());
        }
        let out = yy::build(&g, Some(&mapping))?;
        Ok(BV::Y(out[2..].to_vec()))
    }
}

pub fn bound(source_bt: bool, theta: bool, three: bool) -> Result<BV, String> {
    if !source_bt {
        let u = if three { y_three() } else { y_limit() };
        if theta {
            Ok(BV::Y(gy::star(&y_theta(), &u)?))
        } else {
            Ok(BV::Y(u))
        }
    } else {
        let u = if three { b_three() } else { b_limit() };
        if theta {
            Ok(BV::Bt(tg::star(&b_theta(), &u)?))
        } else {
            Ok(BV::Bt(u))
        }
    }
}

pub fn transfer(
    d: &BV,
    source_bt: bool,
    translate_leaf: &dyn Fn(&BV) -> Result<BV, String>,
    theta: bool,
    three: bool,
) -> Result<BV, String> {
    if !theta {
        return translate_letter(d, source_bt, translate_leaf, three);
    }
    let (p, q) = if !source_bt {
        (BV::Y(y_theta()), BV::Bt(b_theta()))
    } else {
        (BV::Bt(b_theta()), BV::Y(y_theta()))
    };
    let hi = bound(source_bt, true, three)?;
    let ok = if !source_bt {
        d.y() >= p.y() && d.y() < hi.y()
    } else {
        d.bt() >= p.bt() && d.bt() < hi.bt()
    };
    if !ok {
        return Err("not in the specified Theta letter segment".to_string());
    }
    let t = dc::tree(source_bt, d)?;
    let a = ep::cnf(&t.exponent, source_bt)?;
    let mut leaf_map: HashMap<ep::NameVal, BV> = HashMap::new();
    for x in ep::leaves(&a) {
        if let ep::NameVal::Bv(b) = x {
            leaf_map.insert(ep::NameVal::Bv(b.clone()), translate_leaf(&b)?);
        }
    }
    let v = ep::restore_cnf(&a, !source_bt, Some(&leaf_map))?;
    let mut w = q;
    for child in &t.children {
        let packed = dc::pack(source_bt, child)?;
        let wc = translate_letter(&packed, source_bt, translate_leaf, three)?;
        w = if source_bt {
            BV::Y(gy::star(w.y(), wc.y())?)
        } else {
            BV::Bt(tg::star(w.bt(), wc.bt())?)
        };
    }
    if !v.is_empty() {
        w = if source_bt {
            BV::Y(gy::weak(w.y(), v.y())?)
        } else {
            BV::Bt(tg::weak(w.bt(), v.bt())?)
        };
    }
    Ok(w)
}
