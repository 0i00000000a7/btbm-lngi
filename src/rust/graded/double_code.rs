//! Double-bare block encoding of ε-numbers on both sides.

use super::bt::{copy_forest, BtForest};
use super::direct_support;
use super::embedding::bt_standard;
use super::fan_epsilon as fe;
use super::graft_y as gy;
use super::normal_y;
use super::strong as st;
use super::template_graft as tg;
use super::template_support as ts;
use super::val::BV;
use super::wy;
use crate::Big;
pub fn head_col() -> super::bt::BtCol {
    tg::head_col()
}

pub fn base_block(bt: bool) -> BV {
    if bt {
        BV::Bt(ts::root())
    } else {
        BV::Y(st::base_word())
    }
}

pub fn high(bt: bool, t: &BV) -> bool {
    if bt {
        let f = t.bt();
        f.len() > 1 && !f.contains(&tg::head_col())
    } else {
        let w = t.y();
        w.len() > 2 && !w.iter().any(|x| *x == Big::from_u64(4))
    }
}

fn move_bt(b: &BtForest, terminal: bool) -> BtForest {
    let mut out = BtForest::new();
    for (i, c) in b.iter().enumerate() {
        let mut u = Vec::new();
        for (j, (p, k)) in c.iter().enumerate() {
            let last = terminal && i + 1 == b.len() && j + 1 == c.len();
            let keep = last
                && *p == 0
                && k.is_empty()
                && j == 1
                && c[0].1.is_empty();
            u.push((if keep { *p } else { *p + 1 }, move_bt(k, last)));
        }
        out.push(u);
    }
    out
}

pub fn lift(bt: bool, a: &BV) -> Result<BV, String> {
    if !high(bt, a) {
        return Err("need non-empty high prefix".to_string());
    }
    if bt {
        let f = a.bt();
        let mut out = BtForest(vec![tg::head_col()]);
        out.extend(move_bt(&BtForest(f[1..].to_vec()), true));
        Ok(BV::Bt(out))
    } else {
        let w = a.y();
        let (table, p) = wy::packed(w, false).map_err(|e| e.to_string())?;
        let lambda1 = wy::extend(&wy::bottom(), 1, 0).map_err(|e| e.to_string())?;
        let t = normal_y::split_block(&table, &p, 1, &lambda1, table.len() - 1)
            .map_err(|e| e.to_string())?;
        let d = wy::decode(&t, false).map_err(|e| e.to_string())?;
        Ok(BV::Y(d[2..].to_vec()))
    }
}

pub fn first(bt: bool) -> BV {
    base_block(bt)
}

pub fn split(bt: bool, t: &BV) -> Result<(BV, Vec<BV>), String> {
    if bt {
        let f = t.bt();
        let p = f
            .iter()
            .position(|c| *c == tg::head_col())
            .unwrap_or(f.len());
        let prefix = BV::Bt(BtForest(f[..p].to_vec()));
        let blocks = ts::blocks(f)?
            .into_iter()
            .filter(|d| d[0] == tg::head_col())
            .map(BV::Bt)
            .collect();
        Ok((prefix, blocks))
    } else {
        let w = t.y();
        let p = w
            .iter()
            .position(|x| *x == Big::from_u64(4))
            .unwrap_or(w.len());
        let prefix = BV::Y(w[..p].to_vec());
        let blocks = st::pieces_y(w)
            .into_iter()
            .filter(|d| d[0] == Big::from_u64(4))
            .map(BV::Y)
            .collect();
        Ok((prefix, blocks))
    }
}

fn check_side(bt: bool, t: &BV) -> Result<(), String> {
    if bt {
        if !bt_standard(t.bt())
            || (*t.bt() != ts::root() && !fe::is_epsilon(t.bt()))
        {
            return Err("need standard BT epsilon number or base".to_string());
        }
    } else if !st::standard(t.y()) {
        return Err("need relative standard strong word".to_string());
    }
    Ok(())
}

pub fn encode(bt: bool, t: &BV, check: bool) -> Result<Vec<BV>, String> {
    if check {
        check_side(bt, t)?;
    }
    let (a, r) = split(bt, t)?;
    if a == first(bt) {
        return Ok(r);
    }
    let h = lift(bt, &a)?;
    if !r.is_empty() && h < r[0] {
        return Ok(r);
    }
    let mut out = vec![h];
    out.extend(r);
    Ok(out)
}

pub fn least(bt: bool, d: &BV) -> Result<BV, String> {
    if bt {
        let f = d.bt();
        if f.is_empty() || f[0] != tg::head_col() {
            return Err("block head should be double bare".to_string());
        }
        Ok(BV::Bt(direct_support::support(f)?))
    } else {
        let w = d.y();
        if w.is_empty() || w[0] != Big::from_u64(4) {
            return Err("block head should be double bare".to_string());
        }
        match st::least(w)? {
            None => Err("root block cannot occur at any start".to_string()),
            Some(a) => Ok(BV::Y(a)),
        }
    }
}

pub fn cut(t: &[BV], d: &BV) -> Vec<BV> {
    let k = t
        .iter()
        .position(|w| w <= d)
        .unwrap_or(t.len());
    t[..k].to_vec()
}

pub fn support(bt: bool, d: &BV) -> Result<Vec<BV>, String> {
    let l = least(bt, d)?;
    let enc = encode(bt, &l, false)?;
    Ok(cut(&enc, d))
}

pub fn admissible(bt: bool, w: &[BV]) -> bool {
    for (i, d) in w.iter().enumerate() {
        if i > 0 && !(w[i - 1] >= *d) {
            return false;
        }
        match support(bt, d) {
            Ok(s) => {
                if !(s <= w[..i].to_vec()) {
                    return false;
                }
            }
            Err(_) => return false,
        }
    }
    true
}

pub fn decode(bt: bool, w: &[BV], check: bool) -> Result<BV, String> {
    if check && !admissible(bt, w) {
        return Err("double-bare block sequence invalid".to_string());
    }
    if w.is_empty() {
        return Ok(first(bt));
    }
    let mut a = least(bt, &w[0])?;
    let w1: &[BV] = if a != first(bt) && lift(bt, &a)? == w[0] {
        &w[1..]
    } else {
        &w[..]
    };
    if bt {
        for d in w1 {
            a = BV::Bt(ts::place(a.bt(), d.bt()));
        }
    } else {
        let mut v = a.y().to_vec();
        for d in w1 {
            v.extend_from_slice(d.y());
        }
        a = BV::Y(v);
    }
    if check {
        check_side(bt, &a)?;
        if encode(bt, &a, false)? != w.to_vec() {
            return Err("double-bare block inverse mismatch".to_string());
        }
    }
    Ok(a)
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Node {
    pub head: BV,
    pub children: Vec<Node>,
    pub exponent: BV,
}

pub fn tree(bt: bool, d: &BV) -> Result<Node, String> {
    if bt {
        let mut f = d.bt().clone();
        let mut v = BV::Bt(BtForest::new());
        if f.contains(&tg::low_col()) {
            let (_, pf, vv) = tg::peel(&f)?;
            f = pf;
            v = BV::Bt(vv);
        }
        let mut parts: Vec<BV> = Vec::new();
        while let Some(e) = tg::last_mixed(&f) {
            parts.push(BV::Bt(e.clone()));
            f = BtForest(f[..f.len() - e.len()].to_vec());
        }
        parts.reverse();
        if f.is_empty() || f[0] != tg::head_col() {
            return Err("need subtree starting with double bare".to_string());
        }
        let children = parts
            .iter()
            .map(|x| tree(bt, x))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Node {
            head: BV::Bt(f),
            children,
            exponent: v,
        })
    } else {
        let (f, v) = gy::unweak(d.y())?;
        let (f, parts) = gy::children(&f)?;
        if f.is_empty() || f[0] != Big::from_u64(4) {
            return Err("need subtree starting with double bare".to_string());
        }
        let children = parts
            .iter()
            .map(|x| tree(bt, &BV::Y(x.clone())))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Node {
            head: BV::Y(f),
            children,
            exponent: BV::Y(v),
        })
    }
}

pub fn pack(bt: bool, r: &Node) -> Result<BV, String> {
    let mut d = r.head.clone();
    for e in &r.children {
        let pe = pack(bt, e)?;
        d = if bt {
            BV::Bt(tg::star(d.bt(), pe.bt())?)
        } else {
            BV::Y(gy::star(d.y(), pe.y())?)
        };
    }
    if !r.exponent.is_empty() {
        d = if bt {
            BV::Bt(tg::weak(d.bt(), r.exponent.bt())?)
        } else {
            BV::Y(gy::weak(d.y(), r.exponent.y())?)
        };
    }
    Ok(d)
}

pub fn shape(bt: bool, t: &BV, check: bool) -> Result<Vec<Node>, String> {
    let enc = encode(bt, t, check)?;
    enc.iter().map(|d| tree(bt, d)).collect()
}

pub fn read(bt: bool, nodes: &[Node], check: bool) -> Result<BV, String> {
    let w: Vec<BV> = nodes
        .iter()
        .map(|r| pack(bt, r))
        .collect::<Result<Vec<_>, _>>()?;
    let t = decode(bt, &w, check)?;
    if check && shape(bt, &t, false)? != nodes.to_vec() {
        return Err("block head, children or weak region mismatch".to_string());
    }
    Ok(t)
}

pub fn inp(bt: bool, x: &BV) -> Result<BV, String> {
    if bt {
        check_side(true, x)?;
        Ok(x.clone())
    } else {
        Ok(BV::Y(st::form(x.y(), false)?))
    }
}

pub fn out(bt: bool, t: &BV) -> Result<BV, String> {
    if bt {
        Ok(t.clone())
    } else {
        Ok(BV::Y(
            normal_y::normalize(t.y()).map_err(|e| e.to_string())?,
        ))
    }
}

pub fn _unused(_b: &BtForest) {
    let _ = copy_forest;
}
