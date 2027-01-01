//! Recursive tuple value used by the static-table and bridge machinery.

use std::cmp::Ordering;

#[derive(Clone, PartialEq, Eq, Hash, Debug, Default)]
pub enum Val {
    #[default]
    Empty,
    Int(i64),
    Tup(Vec<Val>),
}

impl Val {
    pub fn tup(v: Vec<Val>) -> Val {
        Val::Tup(v)
    }
    pub fn int(v: i64) -> Val {
        Val::Int(v)
    }
    pub fn empty_tup() -> Val {
        Val::Tup(Vec::new())
    }
    pub fn is_empty(&self) -> bool {
        matches!(self, Val::Tup(v) if v.is_empty()) || matches!(self, Val::Empty)
    }
    pub fn as_tup(&self) -> &[Val] {
        match self {
            Val::Tup(v) => v,
            _ => &[],
        }
    }
    pub fn as_int(&self) -> i64 {
        match self {
            Val::Int(v) => *v,
            _ => 0,
        }
    }
    pub fn get(&self, i: usize) -> &Val {
        &self.as_tup()[i]
    }
    pub fn len(&self) -> usize {
        self.as_tup().len()
    }
}

impl PartialOrd for Val {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Val {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Val::Int(a), Val::Int(b)) => a.cmp(b),
            (Val::Tup(a), Val::Tup(b)) => a.cmp(b),
            (Val::Empty, Val::Empty) => Ordering::Equal,
            (Val::Int(_), Val::Tup(_)) => Ordering::Less,
            (Val::Tup(_), Val::Int(_)) => Ordering::Greater,
            (Val::Empty, Val::Tup(b)) => 0usize.cmp(&b.len()).then(Ordering::Less),
            (Val::Tup(a), Val::Empty) => a.len().cmp(&0).then(Ordering::Greater),
            (Val::Empty, Val::Int(b)) => 0i64.cmp(b),
            (Val::Int(a), Val::Empty) => a.cmp(&0),
        }
    }
}

use super::bt::BtForest;
use super::wy::Word;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum BV {
    Bt(BtForest),
    Y(Word),
}

impl BV {
    pub fn bt(&self) -> &BtForest {
        match self {
            BV::Bt(b) => b,
            _ => panic!("expected BT value"),
        }
    }
    pub fn y(&self) -> &Word {
        match self {
            BV::Y(y) => y,
            _ => panic!("expected Y value"),
        }
    }
    pub fn into_bt(self) -> BtForest {
        match self {
            BV::Bt(b) => b,
            _ => panic!("expected BT value"),
        }
    }
    pub fn into_y(self) -> Word {
        match self {
            BV::Y(y) => y,
            _ => panic!("expected Y value"),
        }
    }
    pub fn is_empty(&self) -> bool {
        match self {
            BV::Bt(b) => b.is_empty(),
            BV::Y(y) => y.is_empty(),
        }
    }
}
