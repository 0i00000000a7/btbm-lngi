//! All row counts without markers; ordinary weak regions as independent names.

use super::bt::BtForest;
use super::double_code as dc;
use super::graft_y as gy;
use super::plain_y;
use super::static_norm;
use super::strong as st;
use super::template_graft as tg;
use super::template_pair_rows as rows;
use super::template_self as s;
use super::template_weak as tw;
use super::template_y_weak as yy;
use super::template_y_weak_epsilon as ep;
use super::val::BV;
use crate::Big;
use std::collections::{BTreeSet, HashMap};

pub fn b1() -> BtForest {
    BtForest(vec![
        tg::head_col(),
        vec![(
            1,
            BtForest(vec![vec![(2, BtForest::new())]]),
        )],
    ])
}

pub fn y1() -> Vec<Big> {
    vec![Big::from_u64(4), Big::from_u64(9)]
}

pub fn border(bt: bool) -> BV {
    if bt {
        BV::Bt(b1())
    } else {
        BV::Y(y1())
    }
}

pub fn star_border(bt: bool) -> Result<BV, String> {
    if bt {
        Ok(BV::Bt(tg::star(&rows::b_theta(), &b1())?))
    } else {
        Ok(BV::Y(gy::star(&rows::y_theta(), &y1())?))
    }
}

pub fn unit(bt: bool, k: usize) -> BV {
    if bt {
        BV::Bt(BtForest(vec![Vec::new(); k]))
    } else {
        BV::Y(vec![Big::one(); k])
    }
}

pub enum WCode {
    Bt(tw::Code<BtForest>),
    Y(yy::YCode<Vec<Big>>),
}

pub fn read_code(bt: bool, d: &BV) -> Result<WCode, String> {
    if bt {
        let mut f = BtForest(vec![Vec::new()]);
        f.extend(d.bt().iter().cloned());
        Ok(WCode::Bt(tw::code0(&f)))
    } else {
        let mut w = st::base_word();
        w.extend_from_slice(d.y());
        Ok(WCode::Y(yy::code(&w, false)?))
    }
}

fn code_names(bt: bool, g: &WCode) -> Vec<BV> {
    match g {
        WCode::Bt(c) if bt => tw::names(c).into_iter().map(BV::Bt).collect(),
        WCode::Y(c) if !bt => yy::names(c).into_iter().map(BV::Y).collect(),
        _ => Vec::new(),
    }
}

fn write_code(bt: bool, g: &WCode, values: &HashMap<BV, BV>) -> Result<BV, String> {
    if bt {
        let WCode::Bt(c) = g else {
            return Err("side mismatch".to_string());
        };
        let mut m: HashMap<BtForest, BtForest> = HashMap::new();
        for (k, v) in values {
            m.insert(k.bt().clone(), v.bt().clone());
        }
        let r = tw::build(c, Some(&m), &[], 0)?;
        Ok(BV::Bt(BtForest(r[1..].to_vec())))
    } else {
        let WCode::Y(c) = g else {
            return Err("side mismatch".to_string());
        };
        let mut m: HashMap<Vec<Big>, Vec<Big>> = HashMap::new();
        for (k, v) in values {
            m.insert(k.y().clone(), v.y().clone());
        }
        let r = yy::build(c, Some(&m))?;
        Ok(BV::Y(r[2..].to_vec()))
    }
}

pub fn read(bt: bool, d: &BV) -> Result<WCode, String> {
    read_code(bt, d)
}

pub fn write(bt: bool, g: &WCode, values: &HashMap<BV, BV>) -> Result<BV, String> {
    write_code(bt, g, values)
}

pub fn bare_table(y: &[Big]) -> Result<BtForest, String> {
    let g = plain_y::encode(y)?;
    if g.len() < 3
        || g[0] != (Vec::new(), false)
        || g[1] != (vec![0], false)
        || g[2] != (vec![1, 1], false)
        || g.iter().any(|(_, t)| *t)
    {
        return Err("must lie in the initial segment of unmarked strong words".to_string());
    }
    let mut out: BtForest = BtForest(vec![Vec::new()]);
    for (p, _) in &g[2..] {
        out.push(
            p.iter()
                .map(|v| (v - 1, BtForest::new()))
                .collect(),
        );
    }
    Ok(out)
}

pub fn small(bt: bool, d: &BV) -> Result<BV, String> {
    if bt {
        if *d >= border(true) {
            return Err("exceeds the pure-row letter segment".to_string());
        }
        let mut y: Vec<Big> = vec![Big::from_u64(4)];
        loop {
            let sy = small(false, &BV::Y(y.clone()))?;
            if !(sy < *d) {
                break;
            }
            let last = y[y.len() - 1].clone();
            let mut base: Vec<Big> = vec![Big::one(), Big::from_u64(2)];
            base.extend_from_slice(&y[..y.len() - 1]);
            let parent = base
                .iter()
                .rev()
                .find(|x| **x < last)
                .cloned()
                .unwrap();
            let mut lo = 4i64;
            let hi_start = if last == parent.add_u64(1) {
                last.to_i64().unwrap_or(0)
            } else {
                last.to_i64().unwrap_or(0) * 2
            };
            let mut hi = 1 + hi_start;
            while lo + 1 < hi {
                let q = (lo + hi) / 2;
                let mut z = y.clone();
                z.push(Big::from_u64(q as u64));
                let mut word = st::base_word();
                word.extend_from_slice(&z);
                let ok = st::standard(&word)
                    && small(false, &BV::Y(z))? <= *d;
                if ok {
                    lo = q;
                } else {
                    hi = q;
                }
            }
            if lo == 4 {
                return Err("given BT letter is not in the finite ordinary weak-name domain".to_string());
            }
            y.push(Big::from_u64(lo as u64));
        }
        let sy = small(false, &BV::Y(y.clone()))?;
        if sy != *d {
            return Err("cannot decode the double-bare letter".to_string());
        }
        Ok(BV::Y(y))
    } else {
        if *d >= border(false) {
            return Err("exceeds the pure-row letter segment".to_string());
        }
        let mut y = st::base_word();
        y.extend_from_slice(d.y());
        let b = static_norm::normalize_bt(&bare_table(&y)?)?;
        let w = dc::encode(true, &BV::Bt(b), false)?;
        if w.len() != 1 {
            return Err("must contain exactly one double-bare letter".to_string());
        }
        Ok(w[0].clone())
    }
}

fn len_side(bt: bool, v: &BV) -> usize {
    if bt {
        v.bt().len()
    } else {
        v.y().len()
    }
}

fn run(
    d: &BV,
    bt: bool,
    change: &dyn Fn(&BV) -> Result<BV, String>,
    theta: bool,
    check: bool,
) -> Result<BV, String> {
    if theta {
        let p = if bt {
            BV::Bt(rows::b_theta())
        } else {
            BV::Y(rows::y_theta())
        };
        let sb = star_border(bt)?;
        let ok = if bt {
            *d >= p && *d < sb
        } else {
            *d >= p && *d < sb
        };
        if !ok {
            return Err("exceeds the pure-row letter segment after D".to_string());
        }
    } else if d.is_empty() || *d >= border(bt) {
        return Err("exceeds the pure-row letter segment".to_string());
    }
    if check {
        dc::least(bt, d)?;
    }
    let g = read_code(bt, d)?;
    let names_bv = code_names(bt, &g);
    let mut names_set: BTreeSet<BV> = BTreeSet::new();
    for x in &names_bv {
        names_set.insert(x.clone());
    }
    let names: Vec<BV> = names_set.into_iter().collect();
    let mut init: HashMap<BV, BV> = HashMap::new();
    for (j, x) in names.iter().enumerate() {
        init.insert(x.clone(), unit(bt, j + 1));
    }
    let t = write_code(bt, &g, &init)?;
    let z = if theta {
        let p = if bt {
            BV::Bt(rows::b_theta())
        } else {
            BV::Y(rows::y_theta())
        };
        let q = if bt {
            BV::Y(rows::y_theta())
        } else {
            BV::Bt(rows::b_theta())
        };
        let shape = dc::tree(bt, &t)?;
        if shape.head != p {
            return Err("need a low-child letter starting at D".to_string());
        }
        let mut z = q;
        for e in &shape.children {
            let packed = dc::pack(bt, e)?;
            let f = small(bt, &packed)?;
            z = if bt {
                BV::Y(gy::star(z.y(), f.y())?)
            } else {
                BV::Bt(tg::star(z.bt(), f.bt())?)
            };
        }
        if !shape.exponent.is_empty() {
            let u = unit(!bt, len_side(bt, &shape.exponent));
            z = if bt {
                BV::Y(gy::weak(z.y(), u.y())?)
            } else {
                BV::Bt(tg::weak(z.bt(), u.bt())?)
            };
        }
        z
    } else {
        small(bt, &t)?
    };
    let t2 = read_code(!bt, &z)?;
    let mut new_map: HashMap<BV, BV> = HashMap::new();
    for (j, v) in names.iter().enumerate() {
        new_map.insert(unit(!bt, j + 1), change(v)?);
    }
    if check {
        let mut names2: BTreeSet<BV> = BTreeSet::new();
        for x in code_names(!bt, &t2) {
            names2.insert(x);
        }
        let keys: BTreeSet<BV> = new_map.keys().cloned().collect();
        if keys != names2 {
            return Err("the set of ordinary weak names changed".to_string());
        }
        let vals: Vec<BV> = new_map.values().cloned().collect();
        // Order check uses insertion order of the map; instead check by key order.
        let mut ordered: Vec<(BV, BV)> =
            new_map.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        ordered.sort_by(|a, b| a.0.cmp(&b.0));
        for w in ordered.windows(2) {
            if w[0].1 >= w[1].1 {
                return Err("given correspondence is not strictly order-preserving".to_string());
            }
        }
        let _ = vals;
    }
    let result = write_code(!bt, &t2, &new_map)?;
    if check {
        dc::least(!bt, &result)?;
    }
    Ok(result)
}

pub fn via_leaves(
    d: &BV,
    bt: bool,
    change: Option<&dyn Fn(&BV) -> Result<BV, String>>,
    theta: bool,
    check: bool,
) -> Result<BV, String> {
    let default_change;
    let user: &dyn Fn(&BV) -> Result<BV, String> = match change {
        Some(f) => f,
        None => {
            default_change = move |x: &BV| -> Result<BV, String> {
                let i = s::index(bt, x)?;
                s::epsilon(!bt, i)
            };
            &default_change
        }
    };
    let wrapped = |x: &BV| s::map_cnf(x, bt, user);
    run(d, bt, &wrapped, theta, check)
}

pub fn translate(
    d: &BV,
    bt: bool,
    change: Option<&dyn Fn(&BV) -> Result<BV, String>>,
    check: bool,
) -> Result<BV, String> {
    via_leaves(d, bt, change, false, check)
}

pub fn right(
    d: &BV,
    bt: bool,
    change: Option<&dyn Fn(&BV) -> Result<BV, String>>,
    check: bool,
) -> Result<BV, String> {
    via_leaves(d, bt, change, true, check)
}

pub fn _unused(_: &ep::Cnf) {}
