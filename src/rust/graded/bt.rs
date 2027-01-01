//! BTBMS parent-column syntax, native steps and standardness stream, plus
//! the plain ω-Y number syntax.

use crate::Big;
use std::cmp::Ordering;

pub type BtCol = Vec<(i64, BtForest)>;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct BtForest(pub Vec<BtCol>);

impl BtForest {
    pub fn new() -> Self { Self(Vec::new()) }
    pub fn empty() -> Self { Self(Vec::new()) }
    pub fn into_vec(self) -> Vec<BtCol> { self.0 }
}

impl std::ops::Deref for BtForest {
    type Target = Vec<BtCol>;
    fn deref(&self) -> &Vec<BtCol> { &self.0 }
}
impl std::ops::DerefMut for BtForest {
    fn deref_mut(&mut self) -> &mut Vec<BtCol> { &mut self.0 }
}
impl From<Vec<BtCol>> for BtForest {
    fn from(v: Vec<BtCol>) -> Self { Self(v) }
}
impl From<BtForest> for Vec<BtCol> {
    fn from(v: BtForest) -> Self { v.0 }
}
impl IntoIterator for BtForest {
    type Item = BtCol;
    type IntoIter = std::vec::IntoIter<BtCol>;
    fn into_iter(self) -> Self::IntoIter { self.0.into_iter() }
}
impl<'a> IntoIterator for &'a BtForest {
    type Item = &'a BtCol;
    type IntoIter = std::slice::Iter<'a, BtCol>;
    fn into_iter(self) -> Self::IntoIter { self.0.iter() }
}
impl FromIterator<BtCol> for BtForest {
    fn from_iter<T: IntoIterator<Item = BtCol>>(iter: T) -> Self { Self(iter.into_iter().collect()) }
}
pub type Tok = (i64, i64, i64);

/// Index part of a key tag: either a plain integer or a (level, offset) pair.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Idx {
    Int(i64),
    Pair(i64, i64),
}

/// Key tag `(kind, index)`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Tag(pub i64, pub Idx);

/// `_key(h, a)`: threshold-shifted parent keys used to compare heights.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Key(pub Vec<Vec<(Tag, Key)>>);

/// Convert a parsed BTBMS display expression into the parent-column forest.
pub fn from_expr(expr: &[crate::types::Column]) -> BtForest {
    BtForest(
        expr.iter()
            .map(|col| {
                col.iter()
                    .map(|entry| (entry.value, from_expr(&entry.height)))
                    .collect()
            })
            .collect(),
    )
}

pub fn parse_bt(text: &str) -> Result<BtForest, String> {
    let cleaned: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '，' => ',',
            '（' => '(',
            '）' => ')',
            _ => c,
        })
        .collect();
    if cleaned.is_empty() || cleaned == "∅" || cleaned == "[]" {
        return Ok(BtForest::new());
    }
    let bytes: Vec<char> = cleaned.chars().collect();
    let n = bytes.len();
    let mut pos = 0usize;

    fn forest(
        text: &[char],
        pos: &mut usize,
        parse_forest: &dyn Fn(&[char], &mut usize) -> Result<BtForest, String>,
    ) -> Result<BtForest, String> {
        let n = text.len();
        let mut result: Vec<BtCol> = Vec::new();
        while *pos < n && text[*pos] == '(' {
            *pos += 1;
            if *pos + 1 < n && text[*pos] == '0' && text[*pos + 1] == ')' {
                result.push(Vec::new());
                *pos += 2;
                continue;
            }
            let mut column: BtCol = Vec::new();
            loop {
                let start = *pos;
                if *pos >= n || !('1'..='9').contains(&text[*pos]) {
                    return Err(format!("expected positive parent at {}", *pos + 1));
                }
                while *pos < n && text[*pos].is_ascii_digit() {
                    *pos += 1;
                }
                let num: String = text[start..*pos].iter().collect();
                let parent: i64 = num
                    .parse()
                    .map_err(|_| "bad parent number".to_string())?;
                let parent = parent - 1;
                let mut height: BtForest = BtForest::new();
                if *pos < n && text[*pos] == '^' {
                    *pos += 1;
                    height = parse_forest(text, pos)?;
                    if height.is_empty() {
                        return Err("missing height after ^".to_string());
                    }
                }
                column.push((parent, height));
                if *pos >= n || text[*pos] != ',' {
                    break;
                }
                *pos += 1;
            }
            if *pos >= n || text[*pos] != ')' {
                return Err(format!("expected ) at {}", *pos + 1));
            }
            *pos += 1;
            result.push(column);
        }
        Ok(BtForest(result))
    }

    fn parse_forest(text: &[char], pos: &mut usize) -> Result<BtForest, String> {
        forest(text, pos, &parse_forest)
    }

    let result = parse_forest(&bytes, &mut pos)?;
    if pos != n {
        return Err(format!("trailing input at {}", pos + 1));
    }
    Ok(result)
}

pub fn show_bt(forest: &BtForest) -> String {
    fn entry(p: i64, h: &BtForest) -> String {
        let mut s = (p + 1).to_string();
        if !h.is_empty() {
            s.push('^');
            s.push_str(&show_bt(h));
        }
        s
    }
    fn column(c: &BtCol) -> String {
        if c.is_empty() {
            return "(0)".to_string();
        }
        let parts: Vec<String> = c.iter().map(|(p, h)| entry(*p, h)).collect();
        format!("({})", parts.join(","))
    }
    let s: String = forest.iter().map(column).collect();
    if s.is_empty() {
        "∅".to_string()
    } else {
        s
    }
}

pub fn key(h: &BtForest, a: i64) -> Key {
    Key(
        h.iter()
            .map(|c| {
                c.iter()
                    .map(|(p, k)| {
                        let (kind, idx) = if *p < a {
                            (0, *p)
                        } else {
                            (1, *p - a)
                        };
                        (Tag(kind, Idx::Int(idx)), key(k, a))
                    })
                    .collect()
            })
            .collect(),
    )
}

pub fn copy_forest(
    f: &BtForest,
    root: i64,
    delta: i64,
    hole: i64,
    splice: &BtForest,
) -> BtForest {
    if hole < 0 && delta == 0 {
        return f.clone();
    }
    let mut moved = BtForest::new();
    let len = f.len();
    for (i, c) in f.iter().enumerate() {
        let tail = i + 1 == len && hole >= 0;
        if tail && hole == 0 {
            moved.extend(splice.iter().cloned());
        } else {
            let clen = c.len();
            let mut out_col = Vec::with_capacity(clen);
            for (j, (p, h)) in c.iter().enumerate() {
                let np = p + if *p >= root { delta } else { 0 };
                let nh = copy_forest(
                    h,
                    root,
                    delta,
                    if tail && j + 1 == clen { hole - 1 } else { -1 },
                    splice,
                );
                out_col.push((np, nh));
            }
            moved.push(out_col);
        }
    }
    moved
}

pub fn bt_step(forest: &BtForest, n: i64) -> Result<BtForest, String> {
    if n < 0 {
        return Err("negative step".to_string());
    }
    if forest.is_empty() || forest[forest.len() - 1].is_empty() {
        let mut r = forest.clone();
        r.pop();
        return Ok(r);
    }
    let mut path: Vec<(i64, BtForest)> = vec![(0, forest.clone())];
    loop {
        let last_forest = &path[path.len() - 1].1;
        let last_col = &last_forest[last_forest.len() - 1];
        let h = &last_col[last_col.len() - 1].1;
        if h.is_empty() {
            break;
        }
        let start = path[path.len() - 1].0 + last_forest.len() as i64;
        path.push((start, h.clone()));
    }
    let (start, f) = path[path.len() - 1].clone();
    let depth = (path.len() - 1) as i64;
    let last_col = &f[f.len() - 1];
    let query: BtCol = last_col[..last_col.len() - 1].to_vec();
    let root = last_col[last_col.len() - 1].0;

    if depth > 0 && query.is_empty() && root == start - 1 {
        let owner = &path[path.len() - 2].1[path[path.len() - 2].1.len() - 1];
        let mut f_minus = f.clone();
        f_minus.pop();
        let slot = (owner[owner.len() - 1].0, f_minus);
        let mut column: BtCol = owner[..owner.len() - 1].to_vec();
        let count = (n + if owner.len() == 1 { 1 } else { 0 }) as usize;
        for _ in 0..count {
            column.push(slot.clone());
        }
        return Ok(copy_forest(
            forest,
            0,
            0,
            depth - 1,
            &BtForest(vec![column]),
        ));
    }

    if n == 0 {
        return Ok(copy_forest(forest, 0, 0, depth, &BtForest::new()));
    }

    let stop = start + f.len() as i64 - 1;
    if !(0 <= root && root < stop) {
        return Err("last parent does not point to an earlier column".to_string());
    }
    let level = path
        .iter()
        .enumerate()
        .filter(|(_, (s, _))| *s <= root)
        .map(|(i, _)| i)
        .max()
        .unwrap();
    let (origin, body) = path[level].clone();
    let pos = (root - origin) as usize;
    let column = &body[pos];
    let source: Vec<Key> = column.iter().map(|(_, h)| key(h, root)).collect();
    let target: Vec<Key> = query.iter().map(|(_, h)| key(h, stop)).collect();
    let mut i = 0usize;
    let mut j = 0usize;
    while i < source.len() && j < target.len() {
        let a = &source[i];
        let b = &target[j];
        if a <= b {
            i += 1;
        }
        if a >= b {
            j += 1;
        }
    }
    let restore: BtCol = column[i..].to_vec();
    let suffix: BtForest = BtForest(body[pos + 1..].to_vec());
    let width = stop - root;
    let mut z: BtForest = BtForest::new();
    for k in (1..=n).rev() {
        let head_forest = copy_forest(&BtForest(vec![query.clone()]), root, (k - 1) * width, -1, &BtForest::new());
        let head = head_forest[0].clone();
        let d = k * width;
        if !suffix.is_empty() {
            let mut extra: BtCol = restore
                .iter()
                .map(|(p, h)| (*p, copy_forest(h, root, d, -1, &BtForest::new())))
                .collect();
            let mut first = head;
            first.append(&mut extra);
            let rest = copy_forest(&suffix, root, d, depth - level as i64, &z);
            let mut nz = vec![first];
            nz.extend(rest);
            z = BtForest(nz);
        } else {
            if restore.is_empty() {
                return Err("ordinary step cannot restore active slot".to_string());
            }
            let extra: BtCol = restore[..restore.len() - 1]
                .iter()
                .map(|(p, h)| (*p, copy_forest(h, root, d, -1, &BtForest::new())))
                .collect();
            let (p, h) = restore[restore.len() - 1].clone();
            let mut col = head;
            col.extend(extra);
            col.push((p, copy_forest(&h, root, d, depth - level as i64 - 1, &z)));
            z = BtForest(vec![col]);
        }
    }
    Ok(copy_forest(forest, 0, 0, depth, &z))
}

pub fn word(f: &BtForest, depth: i64) -> Vec<Tok> {
    let mut out = Vec::new();
    for c in f {
        if c.is_empty() {
            out.push((2 * depth, 0, 0));
        }
        for (j, (p, h)) in c.iter().enumerate() {
            out.push((
                2 * depth + if j > 0 { 1 } else { 0 },
                if j == 0 { 1 } else { 0 },
                *p,
            ));
            out.extend(word(h, depth + 1));
        }
    }
    out
}

pub fn word0(f: &BtForest) -> Vec<Tok> {
    word(f, 0)
}

pub fn prefix(f: &BtForest, count: i64) -> BtForest {
    let mut count = count;
    fn take(section: &BtForest, count: &mut i64) -> BtForest {
        let mut result = BtForest::new();
        for c in section {
            if *count == 0 {
                break;
            }
            let mut entries: BtCol = Vec::new();
            if c.is_empty() {
                *count -= 1;
            }
            for (p, h) in c {
                if *count == 0 {
                    break;
                }
                *count -= 1;
                entries.push((*p, take(h, count)));
            }
            result.push(entries);
        }
        result
    }
    take(f, &mut count)
}

pub fn reachable(top: &BtForest, target: &BtForest) -> bool {
    let w = word0(target);
    let bound = (w.len() + 1) as i64;
    let mut top = top.clone();
    while top > *target {
        let mut common = 0i64;
        for (a, b) in word0(&top).iter().zip(w.iter()) {
            if a != b {
                break;
            }
            common += 1;
        }
        if common == w.len() as i64 {
            return true;
        }
        let cap = prefix(&top, common + 1);
        let mut hi = 0i64;
        while bt_step(&cap, hi).unwrap() < *target {
            if hi == bound {
                return false;
            }
            hi = bound.min(1.max(hi * 2));
        }
        let mut lo = -1i64;
        while hi - lo > 1 {
            let mid = (hi + lo) / 2;
            if bt_step(&cap, mid).unwrap() < *target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        top = bt_step(&cap, hi).unwrap();
    }
    top == *target
}

// ---------------------------------------------------------------------------
// Stream standardness
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Column {
    pub depth: i64,
    pub start: usize,
    pub slots: Vec<usize>,
}

pub struct Prefix {
    pub word: Vec<Tok>,
    pub stack: Vec<Column>,
    pub last: Vec<usize>,
}

impl Prefix {
    pub fn new() -> Self {
        Self {
            word: Vec::new(),
            stack: Vec::new(),
            last: Vec::new(),
        }
    }

    pub fn take(&mut self, tok: Tok) {
        let (m, first, _) = tok;
        let depth = (m / 2) as usize;
        if self.last.len() > depth + 1 {
            self.last.truncate(depth + 1);
            let keep = self.last[depth] + 1;
            self.stack.truncate(keep);
        }
        let j = self.word.len();
        if m % 2 != 0 {
            self.stack.last_mut().unwrap().slots.push(j);
        } else {
            if self.last.len() == depth {
                self.last.push(self.stack.len());
            } else {
                *self.last.last_mut().unwrap() = self.stack.len();
            }
            self.stack.push(Column {
                depth: depth as i64,
                start: j,
                slots: if first != 0 { vec![j] } else { Vec::new() },
            });
        }
        self.word.push(tok);
    }

    pub fn cmp_tok(&self, ix: usize, end_x: usize, x: i64, iz: usize, end_z: usize, z: i64) -> i64 {
        let w = &self.word;
        let dx = w[ix].0 / 2 * 2;
        let dz = w[iz].0 / 2 * 2;
        let mut i = ix + 1;
        let mut j = iz + 1;
        while i < end_x && j < end_z {
            let (m, f, p) = w[i];
            let (n, g, q) = w[j];
            if m - dx != n - dz {
                return m - dx - (n - dz);
            }
            if f != g {
                return f - g;
            }
            if f != 0 || m % 2 != 0 {
                if (p < x) != (q < z) {
                    return if p >= x { 1 } else { -1 };
                }
                let d = if p < x { p - q } else { (p - x) - (q - z) };
                if d != 0 {
                    return d;
                }
            }
            i += 1;
            j += 1;
        }
        (end_x - i) as i64 - (end_z - j) as i64
    }

    pub fn lower(&self, tok: Tok) -> LowerIter {
        let (m, first, x) = tok;
        if first == 0 && m % 2 == 0 {
            return LowerIter::empty();
        }
        let d = m / 2;
        let w = self.word.clone();
        let stop = w.len();
        let col = if (d as usize) < self.last.len() {
            self.last[d as usize]
        } else {
            self.stack.len() - 1
        };
        let z = col as i64 + first;
        let left = self.stack[x as usize].clone();
        if d != 0 && first != 0 {
            let owner = self.last[(d - 1) as usize];
            if owner as i64 == x {
                let j = *left.slots.last().unwrap();
                let mut pattern = vec![(2 * d - 1, 0, w[j].2)];
                pattern.extend_from_slice(&w[j + 1..stop]);
                return LowerIter::owner(pattern);
            }
        }
        let r = left.slots.clone();
        let q: Vec<usize> = if first != 0 {
            Vec::new()
        } else {
            self.stack[z as usize].slots.clone()
        };
        let mut end = stop;
        if x + 1 <= col as i64
            && (x as usize + 1) < self.stack.len()
            && self.stack[x as usize + 1].depth == left.depth
        {
            end = self.stack[x as usize + 1].start;
        }
        let mut i = 0usize;
        let mut j = 0usize;
        while i < r.len() && j < q.len() {
            let ex = if i + 1 < r.len() { r[i + 1] } else { end };
            let ez = if j + 1 < q.len() { q[j + 1] } else { stop };
            let diff = self.cmp_tok(r[i], ex, x, q[j], ez, z);
            if diff <= 0 {
                i += 1;
            }
            if diff >= 0 {
                j += 1;
            }
        }
        let start = if i < r.len() {
            r[i]
        } else if q.is_empty() && r.is_empty() {
            left.start
        } else {
            end
        };
        if start >= stop {
            return LowerIter::error();
        }
        let shift = 2 * (d - left.depth);
        let width = z - x;
        LowerIter::main(MainState {
            w,
            stop,
            start,
            x,
            q_nonempty: !q.is_empty(),
            i_lt_r: i < r.len(),
            shift,
            width,
            block: 1,
            left_depth: left.depth,
            idx: 0,
        })
    }
}

pub enum LowerIter {
    Empty,
    Owner {
        pattern: Vec<Tok>,
        idx: usize,
    },
    Main(MainState),
    Error,
}

pub struct MainState {
    w: Vec<Tok>,
    stop: usize,
    start: usize,
    x: i64,
    q_nonempty: bool,
    i_lt_r: bool,
    shift: i64,
    width: i64,
    block: i64,
    left_depth: i64,
    idx: usize,
}

impl LowerIter {
    fn empty() -> Self {
        LowerIter::Empty
    }
    fn owner(pattern: Vec<Tok>) -> Self {
        LowerIter::Owner { pattern, idx: 0 }
    }
    fn main(s: MainState) -> Self {
        LowerIter::Main(s)
    }
    fn error() -> Self {
        LowerIter::Error
    }
    pub fn next_tok(&mut self) -> Option<Tok> {
        match self {
            LowerIter::Empty => None,
            LowerIter::Error => None,
            LowerIter::Owner { pattern, idx } => {
                if pattern.is_empty() {
                    return None;
                }
                let t = pattern[*idx % pattern.len()];
                *idx += 1;
                Some(t)
            }
            LowerIter::Main(s) => {
                loop {
                    let k = s.start + s.idx;
                    if k >= s.stop {
                        s.idx = 0;
                        s.block += 1;
                        continue;
                    }
                    s.idx += 1;
                    let (mut a, mut b, mut p) = s.w[k];
                    let dz = s.shift * s.block;
                    let dp = s.width * s.block;
                    if p >= s.x && (a % 2 != 0 || b != 0) {
                        p += dp;
                    }
                    if k == s.start && s.q_nonempty && s.i_lt_r {
                        a = 2 * s.left_depth + 1;
                        b = 0;
                    }
                    return Some((a + dz, b, p));
                }
            }
        }
    }
}

pub enum Stream {
    Plain(std::vec::IntoIter<Tok>),
    Lower(LowerIter),
}

impl Stream {
    fn next(&mut self) -> Option<Tok> {
        match self {
            Stream::Plain(it) => it.next(),
            Stream::Lower(it) => it.next_tok(),
        }
    }
}

pub fn match_stream(top: &BtForest, target: &BtForest) -> Option<(Prefix, Stream)> {
    let mut t = Prefix::new();
    let mut bound = Stream::Plain(word0(top).into_iter());
    for tok in word0(target) {
        let mut a = bound.next();
        while let Some(aa) = a {
            if tok < aa {
                bound = Stream::Lower(t.lower(aa));
                a = bound.next();
            } else {
                break;
            }
        }
        if a != Some(tok) {
            return None;
        }
        t.take(tok);
    }
    Some((t, bound))
}

pub fn reachable_stream(top: &BtForest, target: &BtForest) -> bool {
    match_stream(top, target).is_some()
}

// ---------------------------------------------------------------------------
// Plain Y numbers
// ---------------------------------------------------------------------------

pub fn parse_y(text: &str) -> Result<Vec<Big>, String> {
    let s: String = text
        .trim()
        .replace('，', ",")
        .chars()
        .collect::<String>();
    if s.is_empty() || s == "∅" || s == "[]" || s == "()" {
        return Ok(Vec::new());
    }
    let mut inner = s.as_str();
    if (inner.starts_with('[') && inner.ends_with(']'))
        || (inner.starts_with('(') && inner.ends_with(')'))
    {
        inner = inner[1..inner.len() - 1].trim();
    }
    if inner.is_empty() {
        return Err("empty sequence".to_string());
    }
    let mut result = Vec::new();
    for part in inner.split(|c: char| c == ',' || c.is_whitespace()) {
        if part.is_empty() {
            continue;
        }
        if !part.chars().all(|c| c.is_ascii_digit()) {
            return Err("sequence allows only positive integers".to_string());
        }
        result.push(Big::from_dec(part)?);
    }
    if !result.is_empty() {
        if result[0] != Big::one() || result.iter().any(|v| *v <= Big::zero()) {
            return Err("non-empty sequence must start with 1".to_string());
        }
    }
    Ok(result)
}

pub fn show_y(y: &[Big]) -> String {
    if y.is_empty() {
        return "∅".to_string();
    }
    y.iter()
        .map(|v| v.to_dec())
        .collect::<Vec<_>>()
        .join(",")
}

pub fn cmp_rev<T: Ord>(a: &[T], b: &[T]) -> Ordering {
    a.iter().rev().cmp(b.iter().rev())
}
