//! Tiered scheduling (port placeholder; filled in below).

use super::bt::BtForest;
use super::graded_letters_caps as g;
use super::pulse_caps as pc;

pub fn keys(_t: &BtForest) -> Vec<pc::Grade> {
    Vec::new()
}

pub fn once(t: &BtForest, _h: &pc::Grade, _back: bool, _read: &g::ReadFn) -> BtForest {
    t.clone()
}
