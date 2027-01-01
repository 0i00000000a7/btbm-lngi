//! First four-row interval of self-returning real heads; see self_front.md.

use super::bt::{copy_forest, BtCol, BtForest};
use super::double_code as dc;
use super::graft_y as gy;
use super::template_graft as tg;
use super::template_pair_rows as rows;
use super::template_promote_y as py;
use super::strong as st;
use super::template_self as s;
use super::template_support as ts;
use super::val::BV;
use crate::Big;
use std::collections::HashMap;

pub fn bare(p: &[i64]) -> BtCol {
    p.iter().map(|i| (*i, BtForest::new())).collect()
}

pub fn b0() -> BtForest {
    rows::b_three()
}

pub fn y0() -> Vec<Big> {
    rows::y_three()
}

pub fn b1() -> BtForest {
    let mut f = b0();
    f.push(bare(&[1, 1, 1]));
    f.push(bare(&[3, 3]));
    f
}

pub fn y1() -> Vec<Big> {
    let mut y = y0();
    y.push(Big::from_u64(8));
    y.push(Big::from_u64(13));
    y
}

pub fn start(bt: bool) -> BV {
    if bt {
        BV::Bt(b0())
    } else {
        BV::Y(y0())
    }
}

pub fn border(bt: bool) -> BV {
    if bt {
        BV::Bt(b1())
    } else {
        BV::Y(y1())
    }
}

#[derive(Clone, Debug)]
pub struct Group {
    pub kin: Vec<Group>,
    pub children: Vec<BV>,
    pub v: BV,
}

fn take_y(part: &[Big]) -> Result<Group, String> {
    let (body, v) = gy::unweak(part)?;
    let mut j = 1usize;
    let mut kin = Vec::new();
    while j < body.len() && body[j] == Big::from_u64(12) {
        let i = j;
        j = py::stop(&body, j + 1, &Big::from_u64(12));
        let sub: Vec<Big> = body[i..j].iter().map(|x| x.sub_u64(4)).collect();
        kin.push(take_y(&sub)?);
    }
    let mut children = Vec::new();
    while j < body.len() {
        if body[j] != Big::from_u64(11) {
            return Err("below 8 only 12, 11 and final weak region allowed".to_string());
        }
        let i = j;
        j = py::stop(&body, j + 1, &Big::from_u64(11));
        let sub: Vec<Big> = body[i..j].iter().map(|x| x.sub_u64(4)).collect();
        children.push(BV::Y(py::lower(&sub)?));
    }
    Ok(Group {
        kin,
        children,
        v: BV::Y(v),
    })
}

fn take_bt(part: &BtForest) -> Result<Group, String> {
    let root3 = bare(&[0, 0, 0]);
    if part.is_empty() || part[0] != root3 {
        return Err("need three-bare sub-block".to_string());
    }
    let mut part = part.clone();
    let mut v = BtForest::new();
    if part.contains(&tg::low_col()) {
        let (_, pf, vv) = tg::peel(&part)?;
        part = pf;
        v = vv;
    }
    let mut children = Vec::new();
    let mut kin = Vec::new();
    while part.len() > 1 {
        let e = tg::previous(&part).ok_or_else(|| "need multi-bare subtree".to_string())?;
        let elen = e.len();
        if e[0].len() == 3 {
            kin.push(take_bt(&e)?);
        } else if e[0].len() == 2 && kin.is_empty() {
            children.push(BV::Bt(e));
        } else {
            return Err("three-bare/double-bare order or width out of range".to_string());
        }
        let newlen = part.len() - elen;
        part = BtForest(part[..newlen].to_vec());
    }
    kin.reverse();
    children.reverse();
    Ok(Group {
        kin,
        children,
        v: BV::Bt(v),
    })
}

pub fn unpack(bt: bool, h: &BV) -> Result<Vec<Group>, String> {
    let st = start(bt);
    if bt {
        let hb = h.bt();
        let sb = st.bt();
        if hb.len() < sb.len() || hb[..sb.len()] != sb[..] {
            return Err("not in specified initial segment".to_string());
        }
        let shifted = copy_forest(
            &BtForest(hb[1..].to_vec()),
            1,
            -1,
            -1,
            &BtForest::new(),
        );
        let mut t = BtForest(vec![Vec::new()]);
        t.extend(shifted);
        let bl = ts::blocks(&t)?;
        let mut out = Vec::new();
        for q in &bl[1..] {
            out.push(take_bt(q)?);
        }
        Ok(out)
    } else {
        let hw = h.y();
        let sw = st.y();
        if hw.len() < sw.len() || hw[..sw.len()] != sw[..] {
            return Err("not in specified initial segment".to_string());
        }
        let mut out = Vec::new();
        let mut j = sw.len();
        while j < hw.len() {
            if hw[j] != Big::from_u64(8) {
                return Err("must start with 8".to_string());
            }
            let i = j;
            j = py::stop(hw, j + 1, &Big::from_u64(8));
            out.push(take_y(&hw[i..j])?);
        }
        Ok(out)
    }
}

fn put_bt(group: &Group) -> Result<BtForest, String> {
    let mut z = BtForest(vec![bare(&[0, 0, 0])]);
    for g in &group.kin {
        let e = put_bt(g)?;
        z = tg::wide_star(&z, &e)?;
    }
    for e in &group.children {
        z = tg::wide_star(&z, e.bt())?;
    }
    if !group.v.is_empty() {
        z = tg::wide_weak(&z, group.v.bt())?;
    }
    Ok(z)
}

fn put_y(group: &Group) -> Result<Vec<Big>, String> {
    let mut z: Vec<Big> = vec![Big::from_u64(8)];
    for g in &group.kin {
        for t in put_y(g)? {
            z.push(t.add_u64(4));
        }
    }
    for e in &group.children {
        for t in py::rise(e.y())? {
            z.push(t.add_u64(4));
        }
    }
    if !group.v.is_empty() {
        z = gy::weak(&z, group.v.y())?;
    }
    Ok(z)
}

pub fn build(bt: bool, groups: &[Group]) -> Result<BV, String> {
    if bt {
        let mut r = BtForest(vec![Vec::new(), bare(&[0, 0, 0, 0])]);
        for g in groups {
            let d = put_bt(g)?;
            r = ts::place(&r, &d);
        }
        let moved = copy_forest(
            &BtForest(r[1..].to_vec()),
            0,
            1,
            -1,
            &BtForest::new(),
        );
        let mut out = BtForest(vec![tg::head_col()]);
        out.extend(moved);
        Ok(BV::Bt(out))
    } else {
        let mut out = y0();
        for g in groups {
            out.extend(put_y(g)?);
        }
        Ok(BV::Y(out))
    }
}

pub fn side(bt: bool) -> bool {
    s::side(bt)
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Term {
    Empty,
    M,
    V(BV),
}

pub fn terminal(bt: bool, d: &BV) -> Result<Term, String> {
    match s::raw(bt, d)? {
        s::RawCode::Bt(g) => {
            if g.is_empty() {
                return Ok(Term::Empty);
            }
            let mut z = &g[g.len() - 1];
            loop {
                match z {
                    super::template_weak::Item::Weak(w) => {
                        return Ok(Term::V(BV::Bt(w.name.clone())));
                    }
                    super::template_weak::Item::Col(c) => {
                        if let Some((_, child)) = c.last() {
                            if !child.is_empty() {
                                z = &child[child.len() - 1];
                                continue;
                            }
                        }
                        if c.len() == 2
                            && c[0].1.is_empty()
                            && c[1].0 == 0
                            && c[1].1.is_empty()
                        {
                            return Ok(Term::M);
                        }
                        return Ok(Term::Empty);
                    }
                }
            }
        }
        s::RawCode::Y(g) => {
            if let Some(super::template_y_weak::YItem::Weak(w)) = g.last() {
                return Ok(Term::V(BV::Y(w.name.clone())));
            }
            let dw = d.y();
            if dw.len() == 1 && dw[0] == Big::from_u64(4) {
                return Ok(Term::M);
            }
            let mut w = st::base_word();
            w.extend_from_slice(dw);
            let ev = py::events(&w, 3);
            if ev.last().map(|x| x.2 == 2).unwrap_or(false) {
                return Ok(Term::M);
            }
            Ok(Term::Empty)
        }
    }
}

pub struct Front {
    pub tr: s::Translator,
    pub bt: bool,
    pub check: bool,
}

impl Front {
    pub fn new(bt: bool, check: bool) -> Self {
        Front {
            tr: s::Translator::new(bt, check),
            bt,
            check,
        }
    }

    pub fn move_small(&self, v: &BV) -> Result<BV, String> {
        self.tr.move_small(v)
    }

    fn change_group(&self, g: &Group, bt: bool, h: &BV) -> Result<Group, String> {
        if self.check && g.children.iter().any(|e| *e >= *h) {
            return Err("material does not strictly descend".to_string());
        }
        let mut kin = Vec::new();
        for k in &g.kin {
            kin.push(self.change_group(k, bt, h)?);
        }
        let hd = |x: &BV| self.head(x);
        let ms = |e: &BV| self.tr.move_small(e);
        let children = s::map_word(&g.children, bt, &hd, &ms)?;
        let v = s::map_cnf(&g.v, bt, &ms)?;
        Ok(Group { kin, children, v })
    }

    pub fn resolve(&self, bt: bool, h: &BV) -> Result<BV, String> {
        if *h < start(bt) {
            let ms = |x: &BV| self.tr.move_small(x);
            return rows::translate_letter(h, bt, &ms, true);
        }
        if *h == border(bt) {
            return Ok(border(!bt));
        }
        if *h > border(bt) {
            return Err("missing pair".to_string());
        }
        let groups = unpack(bt, h)?;
        let mut mapped = Vec::new();
        for g in &groups {
            mapped.push(self.change_group(g, bt, h)?);
        }
        let out = build(!bt, &mapped)?;
        if self.check && !(out >= start(!bt) && out < border(!bt)) {
            return Err("out of self-return interval after side switch".to_string());
        }
        Ok(out)
    }

    pub fn head(&self, h: &BV) -> Result<BV, String> {
        if *h > border(self.bt) {
            return Err("missing pair".to_string());
        }
        let y = self.tr.head(h, &|b, x| self.resolve(b, x))?;
        if self.check {
            let mut u = terminal(self.bt, h)?;
            if let Term::V(v) = u {
                let ms = |e: &BV| self.tr.move_small(e);
                u = Term::V(s::map_cnf(&v, self.bt, &ms)?);
            }
            if terminal(!self.bt, &y)? != u {
                return Err("terminal type not preserved".to_string());
            }
        }
        Ok(y)
    }

    pub fn alphabet(
        &self,
        h: &BV,
        change: &dyn Fn(&BV) -> Result<BV, String>,
    ) -> Result<BV, String> {
        let bt = self.bt;
        let a = s::leaves(bt, h)?;
        let mut table1: HashMap<BV, BV> = HashMap::new();
        for (i, e) in a.iter().enumerate() {
            table1.insert(e.clone(), s::epsilon(bt, i as i64)?);
        }
        let z = s::rename(bt, h, &table1)?;
        let hz = self.head(&z)?;
        let mut table2: HashMap<BV, BV> = HashMap::new();
        for (i, e) in a.iter().enumerate() {
            table2.insert(s::epsilon(!bt, i as i64)?, change(e)?);
        }
        s::rename(!bt, &hz, &table2)
    }

    pub fn letter(
        &self,
        d: &BV,
        change: Option<&dyn Fn(&BV) -> Result<BV, String>>,
    ) -> Result<BV, String> {
        let default_change;
        let change_fn: &dyn Fn(&BV) -> Result<BV, String> = match change {
            Some(f) => f,
            None => {
                default_change = |e: &BV| self.tr.move_small(e);
                &default_change
            }
        };
        if *d > border(self.bt) {
            return Err("missing pair".to_string());
        }
        let w = [d.clone()];
        let transform = |h: &BV| self.alphabet(h, change_fn);
        let r = s::map_word(&w, self.bt, &transform, change_fn)?;
        Ok(r[0].clone())
    }
}

pub fn translate(
    d: &BV,
    bt: bool,
    change: Option<&dyn Fn(&BV) -> Result<BV, String>>,
    check: bool,
) -> Result<BV, String> {
    let f = Front::new(bt, check);
    f.letter(d, change)
}

pub fn star_border(bt: bool) -> Result<BV, String> {
    if bt {
        Ok(BV::Bt(tg::star(&rows::b_theta(), &b1())?))
    } else {
        Ok(BV::Y(gy::star(&rows::y_theta(), &y1())?))
    }
}

/// D star e_1 ... star e_k[v], each e_j below the open upper end.
pub fn right(
    d: &BV,
    bt: bool,
    change: Option<&dyn Fn(&BV) -> Result<BV, String>>,
    check: bool,
) -> Result<BV, String> {
    let f = Front::new(bt, check);
    let default_change;
    let change_fn: &dyn Fn(&BV) -> Result<BV, String> = match change {
        Some(x) => x,
        None => {
            default_change = |e: &BV| f.tr.move_small(e);
            &default_change
        }
    };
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
    let sb = star_border(bt)?;
    if !(*d >= p && *d <= sb) {
        return Err("out of specified letter interval after D".to_string());
    }
    let transform = |h: &BV| -> Result<BV, String> {
        if *h == p {
            Ok(q.clone())
        } else {
            f.alphabet(h, change_fn)
        }
    };
    let w = [d.clone()];
    let r = s::map_word(&w, bt, &transform, change_fn)?;
    Ok(r[0].clone())
}

pub fn _unused(_: &dc::Node) {}
