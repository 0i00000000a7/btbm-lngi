//! Graded letter capping moves used by the generic converter.

use super::bt::{copy_forest, BtCol, BtForest, Key};
use super::graded_coordinates as coords;
use super::move_caps::{end, first};
use super::pulse_caps as pc;
use super::wy::{self, Addr};
use std::collections::{HashMap, HashSet};

pub fn i_tree(z: i64) -> BtForest {
    BtForest(vec![vec![(z, BtForest::new())]])
}

pub fn k_tree(z: i64, x: i64) -> BtForest {
    BtForest(vec![vec![
        (z, BtForest::new()),
        (x, BtForest::new()),
    ]])
}

pub fn delta() -> Key {
    pc::price(&k_tree(0, 0), 0)
}

pub fn l_key(t: i64) -> Key {
    let d = delta();
    if t <= 0 {
        return Key(Vec::new());
    }
    let col = d.0[0].clone();
    Key((0..t).map(|_| col.clone()).collect())
}

pub fn ref_key(u: i64, d: i64) -> Key {
    let a = l_key(d);
    let b = pc::price(&k_tree(u + 1, u), u + 1);
    let mut cols = a.0;
    cols.extend(b.0);
    Key(cols)
}

pub fn split(h: &Key) -> (usize, Key) {
    let del = delta();
    let target = &del.0[0];
    let mut n = 0usize;
    while n < h.0.len() && h.0[n] == *target {
        n += 1;
    }
    (n, Key(h.0[n..].to_vec()))
}

pub fn earlier(f: &Key, u: i64) -> bool {
    let (_, h) = split(f);
    pc::earlier(&h, u)
}

pub fn low_event(h: &Addr, m: i64) -> Addr {
    if m > wy::root(h) {
        return wy::extend(h, m, 0).expect("extend");
    }
    let mut out = if h.len() >= 2 {
        h[..h.len() - 2].to_vec()
    } else {
        Vec::new()
    };
    out.push([0, m, 0]);
    out.push(wy::END);
    out
}

pub fn high_event(g: &Addr, d: i64) -> Addr {
    let mut out = if g.len() >= 2 {
        g[..g.len() - 2].to_vec()
    } else {
        Vec::new()
    };
    if g.len() > 2 && d == g[g.len() - 3][2] {
        out.push(wy::END);
        return out;
    }
    out.push([0, wy::root(g), d]);
    out.push(wy::END);
    out
}

pub fn add(a: &pc::Grade, b: &pc::Grade) -> pc::Grade {
    let mut out = a.clone();
    for v in b {
        out = pc::raise_grade(&out, v.clone());
    }
    out
}

pub fn minus(a: &pc::Grade, b: &pc::Grade) -> pc::Grade {
    let mut i = 0usize;
    while i < a.len() && i < b.len() && a[i] == b[i] {
        i += 1;
    }
    b[i..].to_vec()
}

#[derive(Clone, Debug)]
pub struct Atom {
    pub x: i64,
    pub p: pc::Grade,
    pub r: Vec<(i64, Key)>,
    pub gamma: Key,
    pub address: Addr,
}

#[derive(Clone, Debug)]
pub struct Reg {
    pub low: Addr,
    pub d: usize,
    pub e: usize,
    pub q: i64,
}

#[derive(Clone, Debug)]
pub struct Row {
    pub grade: pc::Grade,
    pub slots: Vec<(Addr, pc::Grade)>,
    pub marks: Vec<Atom>,
    pub open: bool,
    pub nominal: Option<Reg>,
    pub turn: Option<Reg>,
}

pub fn root_row() -> Row {
    Row {
        grade: pc::base(),
        slots: Vec::new(),
        marks: Vec::new(),
        open: true,
        nominal: None,
        turn: None,
    }
}

pub enum Spot {
    Lim(Option<i64>),
    Fee(pc::Grade),
}

pub fn spaces(r: &Row, q: i64) -> Vec<(bool, Addr, Spot)> {
    let mut out = Vec::new();
    for (h, f) in &r.slots {
        let d = wy::degree(h);
        if d != 0 {
            out.push((true, low_event(h, q), Spot::Lim(Some(d))));
        } else {
            out.push((false, h.clone(), Spot::Fee(f.clone())));
        }
    }
    out.push((
        true,
        wy::extend(&Vec::new(), q, 0).expect("extend"),
        Spot::Lim(None),
    ));
    out
}

pub fn data(c: &[(i64, BtForest)], z: i64) -> Vec<(i64, Key)> {
    c.iter().map(|(u, h)| (*u, pc::price(h, z))).collect()
}

fn record(
    bill0: &mut pc::Grade,
    calc: &mut pc::Grade,
    axes: &mut Vec<Addr>,
    fees: &mut Vec<pc::Grade>,
    lookup: &mut HashMap<Addr, pc::Grade>,
    h: Addr,
    mark: pc::Grade,
) {
    *bill0 = add(bill0, &mark);
    *calc = add(calc, &mark);
    axes.push(h.clone());
    fees.push(mark.clone());
    lookup.insert(h, mark);
}

pub fn read_row(c: &BtCol, z: i64, stack: &[Option<Row>]) -> Option<Row> {
    if !pc::active(c, stack) {
        return None;
    }
    let first = c
        .iter()
        .position(|(_, h)| !h.is_empty())
        .unwrap_or(c.len());
    let start = first.min(2);
    let r = data(&c[start..], z);
    let grade = pc::grade(c, z);
    if r.is_empty() {
        return None;
    }
    let mut marks: Vec<Atom> = Vec::new();
    let mut axes: Vec<Addr> = Vec::new();
    let mut fees: Vec<pc::Grade> = Vec::new();
    let mut lookup: HashMap<Addr, pc::Grade> = HashMap::new();
    let mut calc = pc::base();
    let mut bill0 = pc::base();
    let mut i = 0usize;
    let mut nominal: Option<Reg> = None;
    let mut turn: Option<Reg> = None;
    let mut opened = true;
    while i < r.len() {
        let start = i;
        let q = r[i].0;
        while i < r.len() && r[i].0 == q {
            i += 1;
        }
        let charge: pc::Grade = r[start..i].iter().map(|(_, h)| h.clone()).collect();
        let target = add(&bill0, &charge);
        let own = match &stack[q as usize] {
            Some(o) => o.clone(),
            None => return None,
        };
        for (fresh, lo, spot) in spaces(&own, q) {
            if bill0 == target {
                break;
            }
            if !fresh {
                let fee = match spot {
                    Spot::Fee(f) => f,
                    Spot::Lim(_) => return None,
                };
                if !axes.is_empty() && lo <= *axes.last().unwrap() {
                    continue;
                }
                let mark = if target < add(&bill0, &fee) {
                    minus(&bill0, &target)
                } else {
                    fee
                };
                record(
                    &mut bill0,
                    &mut calc,
                    &mut axes,
                    &mut fees,
                    &mut lookup,
                    lo,
                    mark,
                );
                continue;
            }
            let lim: Option<i64> = match spot {
                Spot::Lim(x) => x,
                Spot::Fee(_) => return None,
            };
            if lim.is_some()
                && !axes.is_empty()
                && high_event(&lo, lim.unwrap()) <= *axes.last().unwrap()
            {
                continue;
            }
            let mut d_cap: usize;
            if axes.is_empty() || lo > *axes.last().unwrap() {
                let rem = minus(&bill0, &target);
                let (d, v) = split(&rem[0]);
                d_cap = d + if !v.0.is_empty() { 1 } else { 0 };
                if let Some(l) = lim {
                    d_cap = d_cap.min(l as usize);
                }
                if d_cap == 0 {
                    record(
                        &mut bill0,
                        &mut calc,
                        &mut axes,
                        &mut fees,
                        &mut lookup,
                        lo,
                        rem,
                    );
                    continue;
                }
                let crossing = vec![ref_key(q, d_cap as i64 - 1)];
                let mark = if target < add(&bill0, &crossing) {
                    rem
                } else {
                    crossing
                };
                record(
                    &mut bill0,
                    &mut calc,
                    &mut axes,
                    &mut fees,
                    &mut lookup,
                    lo.clone(),
                    mark,
                );
            } else if lookup.contains_key(&lo) {
                let oldfee = lookup.get(&lo).unwrap().clone();
                let (d, _v) = split(&oldfee[0]);
                if oldfee != vec![ref_key(q, d as i64)] {
                    bill0 = target.clone();
                    break;
                }
                d_cap = d + 1;
                if let Some(l) = lim {
                    d_cap = d_cap.min(l as usize);
                }
            } else {
                continue;
            }
            if bill0 == target {
                break;
            }
            for t in 1..=d_cap {
                let h = high_event(&lo, t as i64);
                if !axes.is_empty() && h <= *axes.last().unwrap() {
                    continue;
                }
                if bill0 >= pc::raise_grade(&calc, l_key(t as i64)) {
                    bill0 = target.clone();
                    break;
                }
                let boundary = pc::raise_grade(&bill0, l_key(t as i64));
                let post = target > boundary || (target == boundary && i < r.len());
                let sr = minus(&bill0, &target);
                let mut tail: Vec<(i64, Key)> = sr.iter().map(|g| (q, g.clone())).collect();
                tail.extend(r[i..].iter().cloned());
                let fee: pc::Grade;
                if post {
                    fee = vec![l_key(t as i64)];
                    marks.push(Atom {
                        x: q,
                        p: bill0.clone(),
                        r: tail,
                        gamma: l_key(t as i64),
                        address: h.clone(),
                    });
                } else {
                    marks.push(Atom {
                        x: q,
                        p: bill0.clone(),
                        r: tail,
                        gamma: sr[0].clone(),
                        address: h.clone(),
                    });
                    fee = sr;
                    nominal = Some(Reg {
                        low: lo.clone(),
                        d: d_cap,
                        e: t,
                        q,
                    });
                    opened = fee[0] == l_key(t as i64);
                }
                record(
                    &mut bill0,
                    &mut calc,
                    &mut axes,
                    &mut fees,
                    &mut lookup,
                    h,
                    fee,
                );
                if post && bill0 == target && i < r.len() && q == c[0].0 && t < d_cap {
                    turn = Some(Reg {
                        low: lo.clone(),
                        d: d_cap,
                        e: t,
                        q,
                    });
                }
                if nominal.is_some() || bill0 == target {
                    break;
                }
            }
            if nominal.is_some() {
                break;
            }
            if bill0 != target && (lim.is_none() || d_cap < lim.unwrap() as usize) {
                bill0 = target.clone();
                break;
            }
        }
        if nominal.is_some() {
            break;
        }
        if bill0 != target {
            bill0 = target.clone();
        }
    }
    Some(Row {
        grade,
        slots: axes.into_iter().zip(fees).collect(),
        marks,
        open: opened,
        nominal,
        turn,
    })
}

pub fn receipt(row: Option<&Row>) -> Option<(i64, pc::Grade, Vec<(i64, Key)>)> {
    let row = row?;
    if row.open {
        return None;
    }
    let t = row.marks.last()?;
    Some((t.x, t.p.clone(), t.r.clone()))
}

pub fn pure_top(t: &BtForest, i: usize, q: i64, open: bool, grade: &pc::Grade) -> Option<pc::Grade> {
    if !open
        || i + 1 == t.len()
        || t[i + 1].is_empty()
        || t[i + 1][0].0 != q
    {
        return None;
    }
    let hh = pc::force(&t[i + 1], q, q + 1);
    if hh.as_slice() <= grade.as_slice() {
        return None;
    }
    let h = minus(grade, &hh)[0].clone();
    let (d, tail) = split(&h);
    if d > 0 && tail.0.is_empty() && hh[0] == h {
        return Some(pc::raise_grade(grade, h));
    }
    None
}

pub fn topmark(
    row: &Row,
    z: i64,
    t: &BtForest,
    i: usize,
) -> Option<(i64, pc::Grade, Vec<(i64, Key)>, bool)> {
    if let Some(pure) = pure_top(t, i, z, row.open, &row.grade) {
        return Some((z, pure, Vec::new(), false));
    }
    let (x, p, r) = receipt(Some(row))?;
    let h = pc::raise_grade(&p, r[0].1.clone());
    Some((x, h, r[1..].to_vec(), r.len() > 1))
}

pub fn target(
    s: &pc::Grade,
    x: i64,
    r: &[(i64, Key)],
    q: i64,
    y: i64,
    short: bool,
) -> BtCol {
    let mut lead = pc::term(q, y, s);
    let mut tail: BtCol = r.iter().map(|(u, h)| (*u, pc::mount(h, y))).collect();
    if short && !r.is_empty() && !r[r.len() - 1].1.0.is_empty() {
        let (d, v) = split(&r[r.len() - 1].1);
        if v.0.is_empty() {
            let last = tail.pop().unwrap();
            let _ = last;
            tail.push((
                r[r.len() - 1].0,
                pc::mount(&ref_key(q, d as i64 - 1), y),
            ));
        }
    }
    lead.extend(tail);
    lead
}

pub fn flags(t: &BtForest, base: i64, stack: &[Option<Row>]) -> Vec<Option<Row>> {
    let mut cur = stack.to_vec();
    debug_assert_eq!(cur.len() as i64, base);
    for c in t.iter() {
        let row = read_row(c, cur.len() as i64, &cur);
        cur.push(row);
    }
    cur
}

pub fn bare_end(t: &BtForest, base: i64, stack: &[Option<Row>]) -> BtForest {
    let slots = flags(t, base, stack);
    let mut t = t.clone();
    while t.len() >= 2 {
        let z = base + t.len() as i64 - 2;
        let m = match receipt(slots[z as usize].as_ref()) {
            Some(m) => m,
            None => break,
        };
        let (x, p, r) = m;
        if r.len() <= 1
            || t[t.len() - 1]
                != target(
                    &pc::raise_grade(&p, r[0].1.clone()),
                    x,
                    &r[1..],
                    z,
                    z + 1,
                    true,
                )
        {
            break;
        }
        t.pop();
    }
    if t.is_empty() || t[t.len() - 1].is_empty() || t[t.len() - 1][t[t.len() - 1].len() - 1].1.is_empty() {
        return t;
    }
    let z = base + t.len() as i64 - 1;
    let last_col = t[t.len() - 1].clone();
    let (x, h) = last_col[last_col.len() - 1].clone();
    if h[0] == vec![(z, BtForest::new())] {
        return t;
    }
    let newh = bare_end(&h, z + 1, &slots[..(z as usize + 1).min(slots.len())]);
    let mut new_col = last_col[..last_col.len() - 1].to_vec();
    new_col.push((x, newh));
    let mut out: Vec<BtCol> = t[..t.len() - 1].to_vec();
    out.push(new_col);
    BtForest(out)
}

pub fn locals_top(
    t: &BtForest,
    stack: &[Option<Row>],
    back: bool,
    freeze: Option<i64>,
) -> BtForest {
    fn shift_height(
        h: &BtForest,
        z: i64,
        sub: &[Option<Row>],
        back: bool,
        freeze: Option<i64>,
    ) -> BtForest {
        if h.is_empty()
            || (freeze.is_some() && earlier(&pc::price(h, z), freeze.unwrap()))
        {
            return h.clone();
        }
        locals_top(h, sub, back, freeze)
    }
    let k = stack.len();
    let mut stack = stack.to_vec();
    if back {
        let mut data: Vec<Option<(i64, pc::Grade, Vec<(i64, Key)>)>> = Vec::new();
        let mut rows: Vec<BtCol> = Vec::new();
        for c in t.iter() {
            let q = stack.len() as i64;
            let mut row = read_row(c, q, &stack);
            let mut c2 = c.clone();
            if c.iter().any(|(_, h)| !h.is_empty()) {
                let mut sub = stack.clone();
                sub.push(row.clone());
                let mut new_col = BtCol::new();
                for (u, h) in c.iter() {
                    new_col.push((*u, shift_height(h, q, &sub, back, freeze)));
                }
                if new_col != *c {
                    row = read_row(&new_col, q, &stack);
                }
                c2 = new_col;
            }
            stack.push(row.clone());
            data.push(receipt(row.as_ref()));
            rows.push(c2);
        }
        let mut z = BtForest(rows);
        for i in (0..z.len()).rev() {
            let op = match &data[i] {
                Some(o) => o.clone(),
                None => continue,
            };
            let (x, p, r) = op;
            let fee = pc::raise_grade(&p, r[0].1.clone());
            if pc::high(&z, i + 1, (k + i) as i64, &fee, k as i64) > i + 1 {
                continue;
            }
            if r.len() > 1 {
                let lowest = target(
                    &fee,
                    x,
                    &r[1..],
                    (k + i) as i64,
                    (k + i + 1) as i64,
                    true,
                );
                if i + 1 == z.len() || z[i + 1] < lowest {
                    continue;
                }
            }
            z = process(
                &z,
                i,
                (k + i) as i64,
                x,
                &fee,
                &r[1..],
                r.len() > 1,
                false,
                true,
                &[],
            );
        }
        return z;
    }
    let mut z = t.clone();
    let mut i = 0usize;
    while i < z.len() {
        let q = (k + i) as i64;
        let c = z[i].clone();
        let row = read_row(&c, q, &stack);
        stack.push(row.clone());
        if let Some((x, p, r)) = receipt(row.as_ref()) {
            let fee = pc::raise_grade(&p, r[0].1.clone());
            z = process(
                &z,
                i,
                q,
                x,
                &fee,
                &r[1..],
                r.len() > 1,
                false,
                false,
                &[],
            );
        }
        if c.iter().any(|(_, h)| !h.is_empty()) {
            let mut new_col = BtCol::new();
            for (u, h) in c.iter() {
                new_col.push((*u, shift_height(h, q, &stack, back, freeze)));
            }
            let mut newz: Vec<BtCol> = z[..i].to_vec();
            newz.push(new_col);
            newz.extend(z[i + 1..].iter().cloned());
            z = BtForest(newz);
        }
        i += 1;
    }
    z
}

pub fn bare_local(
    t: &BtForest,
    _base: i64,
    stack: &[Option<Row>],
    freeze: Option<i64>,
) -> BtForest {
    locals_top(t, stack, true, freeze)
}

pub fn close_local(
    t: &BtForest,
    _base: i64,
    stack: &[Option<Row>],
    freeze: Option<i64>,
) -> BtForest {
    locals_top(t, stack, false, freeze)
}

pub fn intro(
    a: &BtForest,
    q: i64,
    x: i64,
    s: &pc::Grade,
    r: &[(i64, Key)],
    w: i64,
    protected: bool,
    stack: &[Option<Row>],
) -> BtForest {
    let lead = target(s, x, r, q, w, a.is_empty());
    if a.is_empty() {
        return BtForest(vec![lead]);
    }
    let mut lower = true;
    let mut a = a.clone();
    if protected {
        let be = bare_end(&a, q + 1, stack);
        let measured = copy_forest(&be, q, 1, -1, &BtForest::new());
        lower = pc::last(&measured, q, s, q + 2) != measured;
        a = bare_local(&a, q + 1, stack, Some(q));
    }
    let mut l = copy_forest(&a, q, 1, -1, &BtForest::new());
    if lower {
        l = pc::last(&l, q, s, q + 2);
    }
    if protected {
        let lead0 = target(s, x, r, q, q + 1, false);
        let mut ns = stack.to_vec();
        ns.push(read_row(&lead0, q + 1, stack));
        l = close_local(&l, q + 2, &ns, Some(q));
    }
    let mut out = BtForest(vec![lead]);
    let moved = copy_forest(&l, q + 1, w - q - 1, -1, &BtForest::new());
    out.extend(moved);
    out
}

pub fn close_end(t: &BtForest, base: i64, stack: &[Option<Row>]) -> BtForest {
    let mut slots = flags(t, base, stack);
    if t.is_empty() {
        return BtForest::new();
    }
    let mut t = t.clone();
    let mut c = t[t.len() - 1].clone();
    let mut q = base + t.len() as i64 - 1;
    if !c.is_empty()
        && !c[c.len() - 1].1.is_empty()
        && c[c.len() - 1].1[0] != vec![(q, BtForest::new())]
    {
        let (x, h) = c[c.len() - 1].clone();
        let newh = close_end(&h, q + 1, &slots);
        let mut newc = c[..c.len() - 1].to_vec();
        newc.push((x, newh));
        c = newc;
        let mut newt: Vec<BtCol> = t[..t.len() - 1].to_vec();
        newt.push(c.clone());
        t = BtForest(newt);
    }
    let prefix: Vec<Option<Row>> = slots[..q as usize].to_vec();
    let rrow = read_row(&c, q, &prefix);
    let mut new_slots: Vec<Option<Row>> = slots[..q as usize].to_vec();
    new_slots.push(rrow);
    slots = new_slots;
    let mut m = receipt(slots[q as usize].as_ref());
    if let Some((mut x, mut p, mut r)) = m {
        while r.len() > 1 {
            let fee = pc::raise_grade(&p, r[0].1.clone());
            let c2 = target(&fee, x, &r[1..], q, q + 1, true);
            t.push(c2.clone());
            q += 1;
            let rr = read_row(&c2, q, &slots);
            slots.push(rr);
            let mm = receipt(slots[q as usize].as_ref());
            match mm {
                Some((nx, np, nr)) => {
                    x = nx;
                    p = np;
                    r = nr;
                }
                None => break,
            }
        }
    }
    t
}

pub fn cutthrough(t: &BtForest, x: i64, s: &pc::Grade) -> BtForest {
    let (d, v) = split(&s[s.len() - 1]);
    if d == 0 || !v.0.is_empty() {
        return pc::through(t, x, s);
    }
    let low = ref_key(x, d as i64 - 1);
    let extra = pc::raise_grade(&s[..s.len() - 1], low.clone());

    fn clip(
        f: &BtForest,
        base: i64,
        x: i64,
        s: &pc::Grade,
        extra: &pc::Grade,
        low: &Key,
        types: &mut Vec<bool>,
    ) -> (BtForest, bool) {
        let mut out: Vec<BtCol> = Vec::new();
        for (i, c) in f.iter().enumerate() {
            let k = base + i as i64;
            if base == x + 1 && c[0].0 == x {
                if pc::weights(c, k).iter().any(|w| w == s) {
                    return (BtForest(out), true);
                }
            }
            let mut n: pc::Grade = Vec::new();
            let mut full = false;
            let mut a: BtCol = Vec::new();
            for (p, w) in c.iter() {
                let relevant = *p >= x && types[(*p - x) as usize];
                n = pc::raise_grade(&n, pc::price(w, k));
                if relevant
                    && extra.as_slice() <= n.as_slice()
                    && n.as_slice() <= s.as_slice()
                {
                    a.push((*p, pc::mount(low, k)));
                    out.push(a);
                    return (BtForest(out), true);
                }
                if !w.is_empty() && w[0] != vec![(k, BtForest::new())] {
                    let mut child_types = types.clone();
                    child_types.push(false);
                    let (v, stop) = clip(w, k + 1, x, s, extra, low, &mut child_types);
                    a.push((*p, v));
                    if stop {
                        out.push(a);
                        return (BtForest(out), true);
                    }
                } else {
                    a.push((*p, w.clone()));
                }
                if relevant && n.as_slice() > s.as_slice() {
                    full = true;
                }
            }
            out.push(a);
            types.push(full);
        }
        (BtForest(out), false)
    }
    let mut types = vec![true];
    clip(t, x + 1, x, s, &extra, &low, &mut types).0
}

pub fn through(t: &BtForest, q: i64, s: &pc::Grade, stack: &[Option<Row>]) -> BtForest {
    let p = cutthrough(t, q, s);
    if p == *t {
        p
    } else {
        close_end(&p, q + 1, stack)
    }
}

pub fn process(
    t: &BtForest,
    i: usize,
    q: i64,
    x: i64,
    s: &pc::Grade,
    r: &[(i64, Key)],
    force: bool,
    protected: bool,
    back: bool,
    stack: &[Option<Row>],
) -> BtForest {
    let j = pc::high(t, i + 1, q, s, q - i as i64);
    let a = BtForest(t[i + 1..j].to_vec());
    if !back {
        let p = if protected {
            through(&a, q, s, stack)
        } else {
            BtForest::new()
        };
        if a == p && !force {
            return t.clone();
        }
        let l = i + 1 + p.len();
        let w = q + l as i64 - i as i64;
        let z = intro(&a, q, x, s, r, w, protected, stack);
        let k = if j < t.len() { end(t, j + 1, q + 1) } else { j };
        let mut z = z;
        if j < t.len()
            && t[j][0].0 == q
            && z < copy_forest(
                &BtForest(t[j..k].to_vec()),
                q + j as i64 - i as i64,
                l as i64 - j as i64,
                -1,
                &BtForest::new(),
            )
        {
            z = BtForest::new();
        }
        let mut out: Vec<BtCol> = t[..i + 1].to_vec();
        out.extend(p.iter().cloned());
        out.extend(z.iter().cloned());
        let moved = copy_forest(
            &BtForest(t[j..].to_vec()),
            q + j as i64 - i as i64,
            l as i64 + z.len() as i64 - j as i64,
            -1,
            &BtForest::new(),
        );
        out.extend(moved.iter().cloned());
        return BtForest(out);
    }
    if !a.is_empty() && !protected {
        panic!("overload reverse");
    }
    let u = q + j as i64 - i as i64;
    let expected = target(s, x, r, q, u, false);
    if j == t.len() || t[j] != expected {
        if force {
            if j < t.len() && t[j] >= target(s, x, r, q, u, true) {
                if t[j] == target(s, x, r, q, u, true) && end(t, j + 1, u) == j + 1 {
                    let moved = copy_forest(
                        &BtForest(t[j + 1..].to_vec()),
                        u + 1,
                        -1,
                        -1,
                        &BtForest::new(),
                    );
                    let mut out: Vec<BtCol> = t[..j].to_vec();
                    out.extend(moved.iter().cloned());
                    return BtForest(out);
                }
                return t.clone();
            }
            panic!("missing entry");
        }
        return t.clone();
    }
    let k = pc::high(t, j + 1, u, s, q - i as i64);
    let mut moved = copy_forest(
        &BtForest(t[j + 1..k].to_vec()),
        u,
        q + 1 - u,
        -1,
        &BtForest::new(),
    );
    if protected {
        let lead0 = target(s, x, r, q, q + 1, false);
        let mut ns = stack.to_vec();
        ns.push(read_row(&lead0, q + 1, stack));
        moved = bare_local(&moved, q + 2, &ns, Some(q));
    }
    let (mut p, _fix) = first(&moved, q);
    if protected {
        p = close_local(&p, q + 1, stack, Some(q));
    }
    if p <= a && !force {
        return t.clone();
    }
    if protected && through(&p, q, s, stack) != a {
        panic!("prefix");
    }
    let end_i = end(t, k, u);
    let cut = if intro(&p, q, x, s, r, u, protected, stack)
        == BtForest(t[j..end_i].to_vec())
    {
        end_i
    } else {
        j
    };
    let mut out: Vec<BtCol> = t[..i + 1].to_vec();
    out.extend(p.iter().cloned());
    let moved2 = copy_forest(
        &BtForest(t[cut..].to_vec()),
        q + cut as i64 - i as i64,
        i as i64 + 1 + p.len() as i64 - cut as i64,
        -1,
        &BtForest::new(),
    );
    out.extend(moved2.iter().cloned());
    BtForest(out)
}

pub fn wrap(
    t: &BtForest,
    i: usize,
    q: i64,
    cols: &BtCol,
    force: bool,
    back: bool,
) -> Result<BtForest, String> {
    let mut lead: BtCol = vec![(q, BtForest::new())];
    let wrapped = BtForest(vec![cols.clone()]);
    let copied = copy_forest(&wrapped, q, 1, -1, &BtForest::new());
    lead.extend(copied[0].iter().cloned());
    if !back {
        let j = pc::high(t, i + 1, q, &pc::single(), q - i as i64);
        if j == i + 1 && !force {
            return Ok(t.clone());
        }
        let mut z = BtForest(vec![lead]);
        let moved = copy_forest(
            &BtForest(t[i + 1..j].to_vec()),
            q,
            1,
            -1,
            &BtForest::new(),
        );
        z.extend(moved);
        let k = if j < t.len() { end(t, j + 1, q + 1) } else { j };
        if j < t.len()
            && t[j][0].0 == q
            && z < copy_forest(
                &BtForest(t[j..k].to_vec()),
                q + j as i64 - i as i64,
                i as i64 + 1 - j as i64,
                -1,
                &BtForest::new(),
            )
        {
            z = BtForest::new();
        }
        let mut out: Vec<BtCol> = t[..i + 1].to_vec();
        out.extend(z.iter().cloned());
        let moved2 = copy_forest(
            &BtForest(t[j..].to_vec()),
            q + j as i64 - i as i64,
            i as i64 + 1 + z.len() as i64 - j as i64,
            -1,
            &BtForest::new(),
        );
        out.extend(moved2.iter().cloned());
        return Ok(BtForest(out));
    }
    if i + 1 == t.len() || t[i + 1] != lead {
        if force {
            return Err("missing low".to_string());
        }
        return Ok(t.clone());
    }
    let j = pc::high(t, i + 2, q + 1, &pc::single(), q - i as i64);
    if j == i + 2 && !force {
        return Ok(t.clone());
    }
    let p = copy_forest(
        &BtForest(t[i + 2..j].to_vec()),
        q + 1,
        -1,
        -1,
        &BtForest::new(),
    );
    let k = end(t, j, q + 1);
    let cut = if k == j { k } else { i + 1 };
    let mut out: Vec<BtCol> = t[..i + 1].to_vec();
    out.extend(p.iter().cloned());
    let moved = copy_forest(
        &BtForest(t[cut..].to_vec()),
        q + cut as i64 - i as i64,
        i as i64 + 1 + p.len() as i64 - cut as i64,
        -1,
        &BtForest::new(),
    );
    out.extend(moved.iter().cloned());
    Ok(BtForest(out))
}

pub fn low_step(
    z: &BtForest,
    i: usize,
    q: i64,
    stack: &[Option<Row>],
    back: bool,
) -> BtForest {
    let row = match &stack[q as usize] {
        Some(r) => r.clone(),
        None => return z.clone(),
    };
    let u = z[i][0].0;
    let own = match &stack[u as usize] {
        Some(r) => r.clone(),
        None => return z.clone(),
    };
    let mut l = 0usize;
    while l < z[i].len() && z[i][l].0 == u {
        l += 1;
    }
    let h = pc::price(&z[i][l - 1].1, q);
    let (d, v) = split(&h);
    if row.turn.is_some() {
        return wrap(z, i, q, &z[i], true, back).expect("wrap");
    }
    if let Some(nom) = &row.nominal {
        if nom.e < nom.d && nom.q == u {
            let last_mark = row.marks.last().unwrap();
            let force = !last_mark.gamma.0.is_empty() || last_mark.r.len() > 1;
            return wrap(z, i, q, &z[i], force, back).expect("wrap");
        }
    }
    if !v.0.is_empty() && h <= ref_key(u, d as i64) {
        let mut found = false;
        for atom in &own.marks {
            if h <= atom.gamma {
                let g = pc::raise_grade(&atom.p, h.clone());
                let term = pc::term(u, q, &g);
                if z[i][..l] == term[..] {
                    let force = z[i].len() > l;
                    let out = wrap(z, i, q, &z[i], force, back).expect("wrap");
                    return out;
                }
            }
        }
        if !found {
            if own.open && l == z[i].len() && pc::raise_grade(&own.grade, h.clone()) == row.grade {
                return if back {
                    pc::unwrap(z, i, q)
                } else {
                    pc::wrap(z, i, q)
                };
            }
        }
        let _ = found;
        return z.clone();
    }
    z.clone()
}

pub type ReadFn = dyn Fn(&BtCol, i64, &[Option<Row>]) -> Option<Row>;

pub fn action(
    z: &BtForest,
    i: usize,
    q: i64,
    key: &pc::Grade,
    row: Option<&Row>,
    stack: &[Option<Row>],
    back: bool,
) -> BtForest {
    let row = match row {
        Some(r) => r,
        None => return z.clone(),
    };
    let h = key[key.len() - 1].clone();
    if !earlier(&h, q) {
        return z.clone();
    }
    let mut hit = false;
    for p in &row.marks {
        if h < p.gamma && *key == pc::raise_grade(&p.p, h.clone()) {
            let out = process(
                z,
                i,
                q,
                p.x,
                key,
                &p.r,
                false,
                true,
                back,
                &stack[..((q as usize + 1).min(stack.len()))],
            );
            return out;
        }
        let _ = &mut hit;
    }
    if row.open
        && *key == pc::raise_grade(&row.grade, h.clone())
        && pure_top(z, i, q, row.open, &row.grade).as_ref() != Some(key)
    {
        return process(
            z,
            i,
            q,
            q,
            key,
            &[],
            false,
            true,
            back,
            &stack[..((q as usize + 1).min(stack.len()))],
        );
    }
    let _ = hit;
    z.clone()
}

pub fn wave(
    t: &BtForest,
    stack: &[Option<Row>],
    key: &pc::Grade,
    back: bool,
    read: &ReadFn,
    bases: Option<&[i64]>,
) -> BtForest {
    let mut out: Vec<BtCol> = Vec::new();
    let k = stack.len();
    let mut stack: Vec<Option<Row>> = stack.to_vec();
    for c in t.iter() {
        let row = read(c, stack.len() as i64, &stack);
        stack.push(row);
        if c.iter().any(|(_, h)| !h.is_empty()) {
            let mut col: BtCol = Vec::new();
            for (p, v) in c.iter() {
                let nb: Option<Vec<i64>> = bases.map(|b| {
                    let mut nb = b.to_vec();
                    nb.push(stack.len() as i64);
                    nb
                });
                col.push((
                    *p,
                    wave(v, &stack, key, back, read, nb.as_deref()),
                ));
            }
            out.push(col);
        } else {
            out.push(c.clone());
        }
    }
    let mut z = BtForest(out);
    let decoded: Option<pc::Grade> = match bases {
        Some(b) => match coords::local(key, b) {
            Some(v) => Some(v),
            None => return z,
        },
        None => Some(key.clone()),
    };
    let key = decoded.unwrap();
    let h = key[key.len() - 1].clone();
    for i in (0..z.len()).rev() {
        let q = (k + i) as i64;
        let mut row = stack[q as usize].clone();
        if row.is_none() || !earlier(&h, q) {
            continue;
        }
        if z[i] != t[i] {
            row = read(&z[i], q, &stack[..q as usize]);
        }
        z = action(&z, i, q, &key, row.as_ref(), &stack, back);
    }
    z
}

pub fn recover(
    t: &BtForest,
    stack: &[Option<Row>],
    h: Option<&pc::Grade>,
    read: &ReadFn,
    bases: &[i64],
) -> BtForest {
    if t.is_empty() {
        return BtForest::new();
    }
    let local: Option<pc::Grade> = match h {
        None => None,
        Some(hv) => coords::local(hv, bases),
    };
    let mut z = t.clone();
    let mut out: Vec<BtCol> = Vec::new();
    let mut stack = stack.to_vec();
    let mut i = 0usize;
    while i < z.len() {
        let q = stack.len() as i64;
        let c = z[i].clone();
        let row = read(&c, q, &stack);
        let v = if c.iter().any(|(_, hh)| !hh.is_empty()) {
            let mut sub = stack.clone();
            sub.push(row.clone());
            let mut nb = bases.to_vec();
            nb.push(q + 1);
            let mut col: BtCol = Vec::new();
            for (p, hh) in c.iter() {
                col.push((*p, recover(hh, &sub, h, read, &nb)));
            }
            col
        } else {
            c.clone()
        };
        out.push(v.clone());
        let saved = if h.is_none() || c == v {
            row.clone()
        } else {
            read(&v, q, &stack)
        };
        stack.push(saved);
        if h.is_none() {
            z = low_step(&z, i, q, &stack, true);
        } else if let Some(loc) = &local {
            z = action(&z, i, q, loc, row.as_ref(), &stack, true);
        }
        i += 1;
    }
    BtForest(out)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Branches {
    None,
    Named,
    Tiers,
}

pub fn one_round(
    t: &BtForest,
    h: &pc::Grade,
    back: bool,
    read: &ReadFn,
    layered: bool,
    unwind: bool,
    branches: Branches,
) -> BtForest {
    if branches == Branches::Tiers {
        return super::graded_named::once_tiers(t, h, back, read);
    }
    if branches == Branches::Named {
        return super::graded_named::once(t, h, back, read);
    }
    let actual: Option<pc::Grade> = if layered {
        coords::local(h, &[])
    } else {
        Some(h.clone())
    };
    let outer_step = |v: &BtForest| -> BtForest {
        match &actual {
            Some(a) => action(v, 0, 0, a, Some(&root_row()), &[Some(root_row())], back),
            None => v.clone(),
        }
    };
    if back && layered && unwind {
        let v = outer_step(t);
        let mut out = BtForest(vec![Vec::new()]);
        out.extend(recover(
            &BtForest(v[1..].to_vec()),
            &[Some(root_row())],
            Some(h),
            read,
            &[0],
        ));
        return out;
    }
    let mut out = BtForest(vec![Vec::new()]);
    out.extend(wave(
        &BtForest(t[1..].to_vec()),
        &[Some(root_row())],
        h,
        back,
        read,
        if layered { Some(&[0]) } else { None },
    ));
    outer_step(&out)
}

pub fn candidates(t: &BtForest, layered: bool, branches: Branches) -> Vec<pc::Grade> {
    if branches == Branches::Tiers {
        return super::graded_named::keys_tiers(&BtForest(t[1..].to_vec()));
    }
    if branches == Branches::Named {
        return super::graded_named::keys(&BtForest(t[1..].to_vec()), &super::graded_named::root_chains());
    }
    let avail = if layered {
        coords::available(&BtForest(t[1..].to_vec()), 1, &[0])
    } else {
        pc::available(&BtForest(t[1..].to_vec()), &[Some(pc::base())])
    };
    let mut out = Vec::new();
    for key in avail {
        let (d, h) = split(&key[key.len() - 1]);
        out.push(key.clone());
        if !h.0.is_empty() && h.0[0].len() >= 2 {
            out.push(pc::raise_grade(
                &key[..key.len() - 1],
                l_key(d as i64 + 1),
            ));
        }
    }
    out
}

pub fn orders(
    t: &BtForest,
    back: bool,
    layered: bool,
    unwind: bool,
    branches: Branches,
) -> BtForest {
    let local_read = |c: &BtCol, z: i64, st: &[Option<Row>]| read_row(c, z, st);
    let mut cur = t.clone();
    let mut last: Option<(Key, pc::Grade, i64)> = None;
    loop {
        let cand = candidates(&cur, layered, branches);
        let set: HashSet<pc::Grade> = cand.into_iter().collect();
        let mut keys: Vec<pc::Grade> = set.into_iter().collect();
        keys.sort_by(|a, b| {
            if back {
                pc::key(a).cmp(&pc::key(b))
            } else {
                pc::key(b).cmp(&pc::key(a))
            }
        });
        let mut changed = false;
        for h in keys {
            let k = pc::key(&h);
            let take = match &last {
                None => true,
                Some(l) => {
                    if back {
                        k > *l
                    } else {
                        k < *l
                    }
                }
            };
            if take {
                let v = one_round(&cur, &h, back, &local_read, layered, unwind, branches);
                last = Some(k);
                if v != cur {
                    cur = v;
                    changed = true;
                    break;
                }
            }
        }
        if !changed {
            return cur;
        }
    }
}

pub fn top(t: &BtForest, stack: &[Option<Row>], back: bool) -> BtForest {
    let k = stack.len();
    let mut stack = stack.to_vec();
    if back {
        let mut rows: Vec<BtCol> = Vec::new();
        let mut data: Vec<Option<Row>> = Vec::new();
        for c in t.iter() {
            let q = stack.len() as i64;
            let row = read_row(c, q, &stack);
            let mut sub = stack.clone();
            sub.push(row.clone());
            let d = if c.iter().any(|(_, h)| !h.is_empty()) {
                let mut col: BtCol = Vec::new();
                for (j, v) in c.iter() {
                    col.push((*j, top(v, &sub, true)));
                }
                col
            } else {
                c.clone()
            };
            let row2 = if *c == d {
                row
            } else {
                read_row(&d, q, &stack)
            };
            stack.push(row2.clone());
            data.push(row2);
            rows.push(d);
        }
        let mut z = BtForest(rows);
        for i in (0..z.len()).rev() {
            let row = match &data[i] {
                Some(r) => r,
                None => continue,
            };
            if let Some((x, h, e, force)) = topmark(row, (k + i) as i64, &z, i) {
                z = process(
                    &z,
                    i,
                    (k + i) as i64,
                    x,
                    &h,
                    &e,
                    force,
                    false,
                    true,
                    &[],
                );
            }
        }
        return z;
    }
    let mut z = t.clone();
    let mut i = 0usize;
    while i < z.len() {
        let q = (k + i) as i64;
        let c = z[i].clone();
        let row = read_row(&c, q, &stack);
        stack.push(row.clone());
        if let Some(r) = row.as_ref() {
            if let Some((x, h, e, force)) = topmark(r, q, &z, i) {
                z = process(&z, i, q, x, &h, &e, force, false, false, &[]);
            }
        }
        if c.iter().any(|(_, h)| !h.is_empty()) {
            let mut col: BtCol = Vec::new();
            for (p, h) in c.iter() {
                col.push((*p, top(h, &stack, false)));
            }
            let mut newz: Vec<BtCol> = z[..i].to_vec();
            newz.push(col);
            newz.extend(z[i + 1..].iter().cloned());
            z = BtForest(newz);
        }
        i += 1;
    }
    z
}

pub fn outer(t: &BtForest, back: bool) -> BtForest {
    let r = root_row();
    if let Some(s) = pure_top(t, 0, 0, r.open, &r.grade) {
        process(t, 0, 0, 0, &s, &[], false, false, back, &[])
    } else {
        t.clone()
    }
}

pub fn inflate(t: &BtForest, branches: Branches) -> BtForest {
    let t = outer(t, false);
    let mut t2 = BtForest(vec![Vec::new()]);
    t2.extend(top(&BtForest(t[1..].to_vec()), &[Some(root_row())], false));
    let t2 = orders(&t2, false, true, true, branches);
    let mut out = BtForest(vec![Vec::new()]);
    out.extend(low(&BtForest(t2[1..].to_vec()), &[Some(root_row())], false, true));
    out
}

pub fn deflate(t: &BtForest, branches: Branches) -> BtForest {
    let mut t2 = BtForest(vec![Vec::new()]);
    t2.extend(low(&BtForest(t[1..].to_vec()), &[Some(root_row())], true, true));
    let t2 = orders(&t2, true, true, true, branches);
    let mut t3 = BtForest(vec![Vec::new()]);
    t3.extend(top(&BtForest(t2[1..].to_vec()), &[Some(root_row())], true));
    outer(&t3, true)
}

pub fn low(t: &BtForest, stack: &[Option<Row>], back: bool, unwind: bool) -> BtForest {
    if back && unwind {
        return recover(t, stack, None, &read_row, &[0]);
    }
    let mut out: Vec<BtCol> = Vec::new();
    let k = stack.len();
    let mut stack = stack.to_vec();
    for c in t.iter() {
        let row = read_row(c, stack.len() as i64, &stack);
        let mut sub = stack.clone();
        sub.push(row.clone());
        let updated = if c.iter().any(|(_, h)| !h.is_empty()) {
            let mut col: BtCol = Vec::new();
            for (p, v) in c.iter() {
                col.push((*p, low(v, &sub, back, false)));
            }
            col
        } else {
            c.clone()
        };
        out.push(updated.clone());
        let saved = if *c == updated {
            row
        } else {
            read_row(&updated, stack.len() as i64, &stack)
        };
        stack.push(saved);
    }
    let mut z = BtForest(out);
    for i in (0..z.len()).rev() {
        z = low_step(&z, i, (k + i) as i64, &stack, back);
    }
    z
}
