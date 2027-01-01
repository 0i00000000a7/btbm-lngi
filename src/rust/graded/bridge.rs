//! BTBMS <-> extraction-free weak omega-Y closed-initial-segment bridge.

use super::bt::{self, BtCol, BtForest};
use super::plain_y::{self, PCol, PTable};
use super::static_norm::{bt_to_vt, normalize_v, VTable};
use super::val::Val;
use crate::Big;
use std::collections::{HashMap, HashSet};

fn empty() -> Val {
    Val::Tup(Vec::new())
}

fn truthy(v: &Val) -> bool {
    match v {
        Val::Empty => false,
        Val::Int(x) => *x != 0,
        Val::Tup(t) => !t.is_empty(),
    }
}

fn pair(p: i64, h: Val) -> Val {
    Val::Tup(vec![Val::Int(p), h])
}

fn table_val(t: &VTable) -> Val {
    Val::Tup(
        t.iter()
            .map(|col| {
                Val::Tup(col.iter().map(|(p, h)| pair(*p, h.clone())).collect())
            })
            .collect(),
    )
}

fn val_table(v: &Val) -> VTable {
    v.as_tup()
        .iter()
        .map(|col| {
            col.as_tup()
                .iter()
                .map(|pr| {
                    let ps = pr.as_tup();
                    (ps[0].as_int(), ps.get(1).cloned().unwrap_or_else(empty))
                })
                .collect()
        })
        .collect()
}

fn bigs(v: &[u64]) -> Vec<Big> {
    v.iter().map(|x| Big::from_u64(*x)).collect()
}

fn y_omega() -> Vec<Big> {
    bigs(&[1, 3, 4, 2, 5, 8, 10])
}

fn y_v() -> Vec<Big> {
    let mut v = y_omega();
    v.extend(bigs(&[4, 9, 14, 16]));
    v
}

fn y_z() -> Vec<Big> {
    let mut v = y_v();
    v.pop();
    v.push(Big::from_u64(17));
    v
}

fn y_max() -> Vec<Big> {
    let mut v = y_z();
    v.push(Big::from_u64(7));
    v
}

fn bt_omega() -> BtForest {
    bt::parse_bt("(0)(1^(2,1))").unwrap()
}

fn bt_d() -> BtForest {
    bt::parse_bt("(0)(1^(2,1))(1,1)(3^(4,3))").unwrap()
}

fn bt_max() -> BtForest {
    let mut v = bt_d().0;
    v.extend(bt::parse_bt("(3,3)").unwrap().0);
    BtForest(v)
}

fn d_const() -> Val {
    Val::Tup(vec![Val::Int(4)])
}

fn g_const() -> Val {
    Val::Tup(vec![Val::Int(3)])
}

fn initial_table() -> VTable {
    vec![vec![], vec![(0, d_const())]]
}

fn inner_table() -> VTable {
    let mut t = initial_table();
    t.push(vec![(0, empty()), (0, empty())]);
    t.push(vec![(2, g_const())]);
    t
}

fn closure(index: &Val) -> Val {
    Val::Tup(vec![Val::Int(1), index.clone(), Val::Int(0)])
}

fn label(table: &VTable) -> Val {
    if table.is_empty() {
        return empty();
    }
    let lead = if table.len() > 1 && !table[1].is_empty() {
        table[1][0].1.clone()
    } else {
        empty()
    };
    let index = if truthy(&lead) {
        lead.as_tup().get(1).cloned().unwrap_or_else(empty)
    } else {
        empty()
    };
    if truthy(&index) {
        let expected: VTable = vec![
            vec![],
            vec![(0, closure(&index))],
        ];
        if *table == expected {
            return closure(&index);
        }
    }
    Val::Tup(vec![
        Val::Int(1),
        index,
        Val::Int(1),
        table_val(table),
    ])
}

fn move_height(h: &Val, owner: i64, q: i64) -> Result<Val, String> {
    let t = val_table(h);
    let mut out: VTable = Vec::new();
    for col in t {
        let mut nc = Vec::new();
        for (p, hh) in col {
            let rebased = if p == q {
                0
            } else if p == owner {
                2
            } else if p < owner {
                return Err("segment cannot use two old roots at the same height".to_string());
            } else {
                p - owner + 3
            };
            nc.push((rebased, move_height(&hh, owner, q)?));
        }
        out.push(nc);
    }
    Ok(table_val(&out))
}

fn bt_height(forest: &VTable, owner: i64, q: i64) -> Result<Val, String> {
    let mut wrapped: VTable = vec![vec![], vec![], inner_table()[2].clone(), vec![]];
    for col in forest {
        let mut nc = Vec::new();
        for (p, h) in col {
            let rebased = if *p == q {
                0
            } else if *p == owner {
                2
            } else if *p < owner {
                return Err("segment cannot use two old roots at the same height".to_string());
            } else {
                *p - owner + 3
            };
            nc.push((rebased, move_height(h, owner, q)?));
        }
        wrapped.push(nc);
    }
    let keyed = bt_key(&wrapped, 0, true, true)?;
    Ok(Val::Tup(vec![Val::Int(2), table_val(&keyed)]))
}

fn bt_key(forest: &VTable, base: i64, active: bool, inner: bool) -> Result<VTable, String> {
    let mut out: VTable = Vec::new();
    let mut positions: HashMap<i64, usize> = HashMap::new();
    let mut i: i64 = 0;
    let len = forest.len() as i64;
    while i < len {
        let mut j = i + 1;
        let z = i + base;
        let column = &forest[i as usize];
        positions.insert(z, out.len());
        if inner && (i == 1 || i == 3) {
            out.push(inner_table()[i as usize].clone());
            i = j;
            continue;
        }
        if base != 0
            && !active
            && *column == vec![(base - 1, empty())]
        {
            out.push(vec![]);
            i = j;
            continue;
        }
        let mut row: Vec<(i64, Val)> = Vec::new();
        for (p, h) in column {
            let p = *p;
            if p < base {
                return Err("unresolved outer reference in this layer".to_string());
            }
            let mut handled = false;
            if truthy(h) {
                let hcols = h.as_tup();
                if !hcols.is_empty() {
                    let col0 = hcols[0].as_tup();
                    if col0.len() == 2 {
                        let pr0 = col0[0].as_tup();
                        let pr1 = col0[1].as_tup();
                        let first_ok = pr0.len() == 2
                            && pr0[0].as_int() == z
                            && pr0.get(1).map(|v| !truthy(v)).unwrap_or(true);
                        let second_empty = pr1
                            .get(1)
                            .map(|v| !truthy(v))
                            .unwrap_or(true);
                        if first_ok && second_empty {
                            let mut q = pr1[0].as_int();
                            if !(base <= q && q <= p) {
                                return Err("outer name is not on a root available in this layer".to_string());
                            }
                            let source = &forest[(p - base) as usize];
                            let next_level = q == p
                                && source.len() == 2
                                && source.iter().all(|(_, ht)| !truthy(ht));
                            if next_level {
                                q = source[1].0;
                            }
                            let exponent: Val;
                            if next_level && active && q == base {
                                if inner
                                    || p + 1 != z
                                    || hcols.len() != 1
                                    || column.len() != 1
                                {
                                    return Err(
                                        "mark at the finite height bound must immediately follow its host in the outer table".to_string()
                                    );
                                }
                                exponent = g_const();
                            } else if active && q == base {
                                if q == p {
                                    if hcols.len() != 1 || column.len() != 1 {
                                        return Err("first isolated mark of this layer is incomplete".to_string());
                                    }
                                    exponent = d_const();
                                } else {
                                    exponent = bt_height(&val_table(h), z, q)?;
                                }
                            } else if q == p {
                                exponent = closure(&table_val(&initial_table()));
                            } else {
                                if !row.is_empty()
                                    || z != p + 1
                                    || forest[(p - base) as usize]
                                        != vec![(q, empty()), (q, empty())]
                                {
                                    return Err("external complete segment must start with a double-bare column".to_string());
                                }
                                while j < len
                                    && !forest[j as usize].is_empty()
                                    && forest[j as usize][0].0 >= p
                                {
                                    j += 1;
                                }
                                let mut relative: VTable = vec![vec![]];
                                relative.extend_from_slice(
                                    &forest[(q - base + 1) as usize..j as usize],
                                );
                                let rel_key = bt_key(&relative, q, true, false)?;
                                let pos = positions[&p];
                                row.push((
                                    pos as i64,
                                    closure(&table_val(&rel_key)),
                                ));
                                handled = true;
                                break;
                            }
                            row.push((positions[&p] as i64, exponent));
                            handled = true;
                        }
                    }
                }
            }
            if !handled {
                let hkey = bt_key(&val_table(h), z + 1, false, false)?;
                let exponent = label(&hkey);
                row.push((positions[&p] as i64, exponent));
            }
        }
        out.push(row);
        i = j;
    }
    normalize_v(&out)
}

fn y_key(g: &[PCol], active: bool, inner: bool) -> Result<VTable, String> {
    let atoms = pack_y(g, active, inner)?;
    let count = atoms.len();
    let mut roots: Vec<Vec<i64>> = Vec::new();
    for (p, _) in &atoms {
        let mut r = Vec::new();
        for (row, a) in p.iter().enumerate() {
            let aa = *a as usize;
            let v = if roots[aa].len() == row {
                *a
            } else {
                roots[aa][row]
            };
            r.push(v);
        }
        roots.push(r);
    }
    let mut end: Vec<usize> = (0..count).map(|i| i + 1).collect();
    for j in (0..count).rev() {
        let p = &atoms[j].0;
        if let Some(first) = p.first() {
            let f = *first as usize;
            if end[j] > end[f] {
                end[f] = end[j];
            }
        }
    }
    let mut heads: HashMap<i64, usize> = HashMap::new();
    let mut omitted: HashSet<usize> = HashSet::new();
    let mut names: HashMap<usize, usize> = HashMap::new();
    let mut out: VTable = Vec::new();
    for j in 0..count {
        let (p, h) = &atoms[j];
        if h.is_some() {
            if let Some(first) = p.first() {
                heads.insert(*first, j);
            }
        }
        if omitted.contains(&j) {
            continue;
        }
        names.insert(j, out.len());
        let mut col: Vec<(i64, Val)> = Vec::new();
        for (r, (u, q)) in p.iter().zip(roots[j].iter()).enumerate() {
            let a = heads.get(q).copied();
            let mut e = empty();
            if let Some(a) = a {
                if j < end[a] {
                    if r + 1 < p.len() || h.is_some() || j + 1 < end[a] {
                        e = atoms[a].1.clone().unwrap_or_else(empty);
                    } else if j + 1 < count
                        && atoms[j + 1].1.is_some()
                        && atoms[j + 1].0.first().copied() == Some(*q)
                    {
                        e = atoms[j + 1].1.clone().unwrap_or_else(empty);
                        if end[j + 1] == j + 2 {
                            omitted.insert(j + 1);
                        }
                    }
                }
            }
            let parent = names[&(*u as usize)] as i64;
            while let Some(last) = col.last() {
                if last.0 == parent && last.1 < e {
                    col.pop();
                } else {
                    break;
                }
            }
            col.push((parent, e));
        }
        out.push(col);
    }
    if active {
        let mut trimmed: VTable = Vec::new();
        for c in out.into_iter().skip(1) {
            if c.len() == 1 && c[0].0 == 0 && c[0].1.is_empty() {
                trimmed.push(vec![]);
            } else {
                trimmed.push(c.into_iter().map(|(p, h)| (p - 1, h)).collect());
            }
        }
        out = trimmed;
    }
    normalize_v(&out)
}

fn add_group(target: &mut PTable, g: &[PCol], mut j: i64, q: i64) -> i64 {
    let first = j;
    let mut names: HashMap<i64, i64> = HashMap::new();
    names.insert(first, target.len() as i64);
    names.insert(q, 1);
    target.push((vec![3, 1], false));
    j += 1;
    if j + 1 == g.len() as i64
        || g[j as usize].0.is_empty()
        || g[j as usize].0[0] < j
    {
        j += 1;
    }
    while j < g.len() as i64
        && !g[j as usize].0.is_empty()
        && g[j as usize].0[0] >= first
    {
        let (parents, tag) = &g[j as usize];
        names.insert(j, target.len() as i64);
        let np: Vec<i64> = parents.iter().map(|a| names[a]).collect();
        target.push((np, *tag));
        j += 1;
    }
    j
}

fn relative_y(g: &[PCol], q: i64, end: usize) -> Result<Val, String> {
    let mut part: PTable = vec![(vec![], false), (vec![0], false)];
    for (parents, high) in &g[(q + 1) as usize..end] {
        if parents.is_empty() || parents.iter().any(|a| *a < q) {
            return Err("outer name table has an early parent that cannot be rebased".to_string());
        }
        part.push((parents.iter().map(|a| a - q + 1).collect(), *high));
    }
    let k = y_key(&part, true, false)?;
    Ok(table_val(&k))
}

fn y_height(supported: &[PCol], ordinary: &VTable) -> Result<Val, String> {
    let mut table = y_key(supported, true, true)?;
    let start = table.len() as i64;
    for c in ordinary {
        if c.is_empty() {
            table.push(vec![(2, empty())]);
        } else {
            table.push(
                c.iter()
                    .map(|(p, h)| (p + start, h.clone()))
                    .collect(),
            );
        }
    }
    let n = normalize_v(&table)?;
    Ok(Val::Tup(vec![Val::Int(2), table_val(&n)]))
}

fn pack_y(
    g: &[PCol],
    active: bool,
    inner: bool,
) -> Result<Vec<(Vec<i64>, Option<Val>)>, String> {
    let mut atoms: Vec<(Vec<i64>, Option<Val>)> = Vec::new();
    let mut names: HashMap<i64, i64> = HashMap::new();
    let mut i: i64 = 0;
    let len = g.len() as i64;
    while i < len {
        let (p, tag) = &g[i as usize];
        names.insert(i, atoms.len() as i64);
        let mut j = i + 1;
        let mut exponent: Option<Val> = None;
        if inner && (i == 2 || i == 4) {
            exponent = Some(if i == 2 { d_const() } else { g_const() });
        } else if *tag {
            let anchor = p[0];
            if p.iter().any(|a| *a != anchor) {
                return Err("secondary column without a parent column".to_string());
            }
            let paired = |k: i64| -> bool {
                if k + 1 >= len {
                    return false;
                }
                if p.len() < 2 {
                    return false;
                }
                let mut ep = vec![i];
                ep.extend_from_slice(&p[1..]);
                let gk = &g[k as usize];
                let gk1 = &g[(k + 1) as usize];
                gk.0 == ep
                    && gk.1
                    && !gk1.1
                    && gk1.0.len() == 2
                    && gk1.0[0] == k
            };
            let mut supported: Option<PTable> = None;
            if paired(j) {
                let mut q = g[(j + 1) as usize].0[1];
                let next_level =
                    q == anchor && g[anchor as usize].0.len() == 2;
                if next_level {
                    q = g[anchor as usize].0[1];
                }
                if next_level && active && q == 1 {
                    if inner || i != anchor + 1 {
                        return Err("this mark must immediately follow the two-row host".to_string());
                    }
                    exponent = Some(g_const());
                    j += 2;
                } else if active && q == 1 {
                    if q == anchor {
                        exponent = Some(d_const());
                        j += 2;
                    } else {
                        let mut sup: PTable = vec![
                            (vec![], false),
                            (vec![0], false),
                            (vec![1, 1], false),
                            (vec![1, 1], false),
                            (vec![3, 3, 3], false),
                        ];
                        while paired(j) && g[(j + 1) as usize].0[1] == q {
                            j = add_group(&mut sup, g, j, q);
                        }
                        supported = Some(sup);
                    }
                } else if q == anchor {
                    exponent = Some(closure(&table_val(&initial_table())));
                    j += 2;
                } else {
                    if g[anchor as usize].0 != vec![q, q]
                        || g[anchor as usize].1
                    {
                        return Err("secondary column with an outer name does not match the initial segment head".to_string());
                    }
                    j += 2;
                    while j < len
                        && !g[j as usize].0.is_empty()
                        && g[j as usize].0[0] >= anchor
                    {
                        j += 1;
                    }
                    let rel = relative_y(g, q, j as usize)?;
                    exponent = Some(closure(&rel));
                }
            }
            if exponent.is_none() {
                let mut private: PTable = Vec::new();
                while j < len
                    && g[j as usize].1
                    && g[j as usize].0[0] == i
                    && *g[j as usize].0.last().unwrap() == anchor
                {
                    let mut k = j + 1;
                    while k < len
                        && !g[k as usize].0.is_empty()
                        && g[k as usize].0[0] >= j
                    {
                        k += 1;
                    }
                    let delta = private.len() as i64 - j;
                    private.push((vec![], false));
                    for (t, high) in &g[(j + 1) as usize..k as usize] {
                        if t.iter().any(|a| *a < j) {
                            return Err("secondary column subtree exceeds this segment".to_string());
                        }
                        private.push((
                            t.iter().map(|a| a + delta).collect(),
                            *high,
                        ));
                    }
                    j = k;
                }
                if supported.is_none()
                    && !private.iter().any(|(t, _)| !t.is_empty())
                {
                    private.push((vec![], false));
                }
                let ordinary = y_key(&private, false, false)?;
                exponent = Some(match &supported {
                    Some(sup) => y_height(sup, &ordinary)?,
                    None => label(&ordinary),
                });
            }
        }
        let np: Vec<i64> = p.iter().map(|a| names[a]).collect();
        atoms.push((np, exponent));
        i = j;
    }
    Ok(atoms)
}

fn image<T>(
    top: &T,
    n: i64,
    step: &impl Fn(&T, i64) -> Result<T, String>,
    read: &impl Fn(&T) -> Result<VTable, String>,
) -> Result<(VTable, T), String> {
    let t = step(top, n)?;
    let v = read(&t)?;
    Ok((v, t))
}

fn locate<T: Clone + PartialEq>(
    mut top: T,
    key: &VTable,
    step: impl Fn(&T, i64) -> Result<T, String>,
    read: impl Fn(&T) -> Result<VTable, String>,
) -> Result<T, String> {
    loop {
        let mut hi: i64 = 0;
        let (mut value, mut z) = image(&top, hi, &step, &read)?;
        if value < *key {
            let mut lo: i64 = 0;
            hi = 1;
            loop {
                let previous = z.clone();
                let (v, zz) = image(&top, hi, &step, &read)?;
                value = v;
                z = zz;
                if value >= *key {
                    break;
                }
                if previous == z {
                    return Err("no branch covers the target; check standardness".to_string());
                }
                lo = hi;
                hi *= 2;
            }
            while hi - lo > 1 {
                let mid = (hi + lo) / 2;
                let (v, t) = image(&top, mid, &step, &read)?;
                if v < *key {
                    lo = mid;
                } else {
                    value = v;
                    z = t;
                    hi = mid;
                }
            }
        }
        if value == *key {
            return Ok(z);
        }
        if z == top {
            return Err("target not found".to_string());
        }
        top = z;
    }
}

pub fn is_standard_y(y: &[Big]) -> bool {
    plain_y::reachable(&y_max(), y)
}

pub fn is_standard_bt(t: &BtForest) -> bool {
    bt::reachable(&bt_max(), t)
}

fn install_closed(table: &VTable, base: i64) -> BtForest {
    let mut out: Vec<BtCol> = Vec::new();
    for (idx, col) in table.iter().enumerate() {
        let j = base + idx as i64;
        if col.is_empty() && base != 0 {
            out.push(vec![(base - 1, BtForest::new())]);
        } else {
            out.push(
                col.iter()
                    .map(|(p, h)| {
                        let hh = if truthy(h) {
                            let hh = h.as_tup();
                            if hh.len() > 3 {
                                install_closed(&val_table(&hh[3]), j + 1)
                            } else {
                                BtForest::new()
                            }
                        } else {
                            BtForest::new()
                        };
                        (p + base, hh)
                    })
                    .collect(),
            );
        }
    }
    BtForest(out)
}

pub fn to_bt(y: &[Big], check: bool) -> Result<BtForest, String> {
    if y.iter().any(|n| *n < Big::one()) || (!y.is_empty() && y[0] != Big::one()) {
        return Err("non-empty omega-Y must start with 1 and all entries must be positive integers".to_string());
    }
    let ymax = y_max();
    if y > ymax.as_slice() {
        return Err("outside the omega-Y closed interval handled by this program".to_string());
    }
    if check && !is_standard_y(y) {
        return Err("input is not a standard omega-Y term in this initial segment".to_string());
    }
    if y == ymax.as_slice() {
        return Ok(bt_max());
    }
    if y == y_omega().as_slice() {
        return Ok(bt_omega());
    }
    let score = y_key(&plain_y::encode(y)?, false, false)?;
    if y < y_omega().as_slice() {
        return Ok(install_closed(&score, 0));
    }
    let top = bt_max();
    let step = |t: &BtForest, n: i64| bt::bt_step(t, n);
    let read = |t: &BtForest| bt_key(&bt_to_vt(t), 0, false, false);
    locate(top, &score, step, read)
}

pub fn from_bt(t: &BtForest, check: bool) -> Result<Vec<Big>, String> {
    let bmax = bt_max();
    if t > &bmax {
        return Err("outside the BT closed interval handled by this program".to_string());
    }
    if check && !is_standard_bt(t) {
        return Err("input is not a standard BT term in this initial segment".to_string());
    }
    if t == &bmax {
        return Ok(y_max());
    }
    if t == &bt_omega() {
        return Ok(y_omega());
    }
    let top_y = if t > &bt_omega() { y_max() } else { y_omega() };
    let top = plain_y::encode(&top_y)?;
    let key = bt_key(&bt_to_vt(t), 0, false, false)?;
    let step = |g: &PTable, n: i64| Ok(plain_y::step_profile(g, n));
    let read = |g: &PTable| y_key(g, false, false);
    let g = locate(top, &key, step, read)?;
    Ok(plain_y::decode(&g))
}
