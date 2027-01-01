//! First self-returning head after closed height, and all letters before it.

use super::bt::{BtForest, BtCol};
use super::closed_front as closed;
use super::double_code as dc;
use super::strong as st;
use super::template_pair_rows as rows;
use super::template_self as s;
use super::val::BV;
use crate::Big;
use std::collections::HashMap;

pub fn dz() -> Vec<Big> {
    rows::y_theta()
}

pub fn db() -> BtForest {
    rows::b_theta()
}

pub fn ey() -> Vec<Big> {
    let mut y = dz();
    y.pop();
    y.push(Big::from_u64(17));
    y
}

pub fn eb() -> BtForest {
    let hcol = BtForest(vec![vec![
        (2, BtForest::new()),
        (1, BtForest::new()),
    ]]);
    BtForest(vec![super::template_graft::head_col(), vec![(1, hcol)]])
}

pub fn fy() -> Vec<Big> {
    let mut y = ey();
    y.push(Big::from_u64(8));
    y
}

pub fn fb() -> BtForest {
    let mut f = eb();
    f.push(vec![(1, BtForest::new()); 3]);
    f
}

pub fn d(bt: bool) -> BV {
    if bt {
        BV::Bt(db())
    } else {
        BV::Y(dz())
    }
}

pub fn e(bt: bool) -> BV {
    if bt {
        BV::Bt(eb())
    } else {
        BV::Y(ey())
    }
}

pub fn border(bt: bool) -> BV {
    if bt {
        BV::Bt(fb())
    } else {
        BV::Y(fy())
    }
}

pub fn resolve(bt: bool, h: &BV) -> Result<BV, String> {
    if *h < d(bt) {
        return closed::translate(h, bt, None, true);
    }
    if *h == border(bt) {
        return Ok(border(!bt));
    }
    Err("missing pair".to_string())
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

    pub fn head(&self, h: &BV) -> Result<BV, String> {
        if *h < d(self.bt) {
            return closed::translate(h, self.bt, None, self.check);
        }
        if *h > border(self.bt) {
            return Err("missing pair".to_string());
        }
        self.tr.head(h, &resolve)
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
}

pub fn translate(
    z: &BV,
    bt: bool,
    change: Option<&dyn Fn(&BV) -> Result<BV, String>>,
    check: bool,
) -> Result<BV, String> {
    if *z > border(bt) {
        return Err("only before or at first self-returning head".to_string());
    }
    if check {
        dc::least(bt, z)?;
    }
    if *z < d(bt) {
        return closed::translate(z, bt, change, check);
    }
    let f = Front::new(bt, check);
    let default_change;
    let change_fn: &dyn Fn(&BV) -> Result<BV, String> = match change {
        Some(x) => x,
        None => {
            default_change = |e: &BV| f.tr.move_small(e);
            &default_change
        }
    };
    let w = [z.clone()];
    let transform = |h: &BV| f.alphabet(h, change_fn);
    let out = s::map_word(&w, bt, &transform, change_fn)?[0].clone();
    if check {
        dc::least(!bt, &out)?;
    }
    Ok(out)
}

pub fn _unused(_: &BtCol) { let _ = st::base_word; }
