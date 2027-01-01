//! Minimal prefix that installs a double-bare root block as its last block.

use super::bt::{copy_forest, prefix, reachable_stream, word0, BtCol, BtForest, Key, Tok};
use super::embedding::limit_ref;
use super::template_support as ts;

fn tail_words(f: &BtForest, pos: usize, t: i64) -> Vec<Tok> {
    let mut out = Vec::new();
    for (k, q, p) in word0(&BtForest(f[pos..].to_vec())) {
        if p < t {
            out.push((k, q, 0));
            return out;
        }
        out.push((k, q, p - t));
    }
    out
}

fn bigger(f: &BtForest, pos: usize, t: i64, best: &BtForest) -> bool {
    let a = tail_words(f, pos, t);
    let b = if best.len() > 1 {
        word0(&BtForest(best[1..].to_vec()))
    } else {
        Vec::new()
    };
    let n = a.len().max(b.len());
    for i in 0..n {
        let x = a.get(i);
        let y = b.get(i);
        if x != y {
            return match x {
                None => false,
                Some(_) => match y {
                    None => true,
                    Some(yy) => x > Some(yy),
                },
            };
        }
    }
    false
}

fn make(f: &BtForest, pos: usize, t: i64) -> BtForest {
    let slice = BtForest(f[pos..].to_vec());
    for (n, (_, _, p)) in word0(&slice).into_iter().enumerate() {
        if p < t {
            let u = prefix(&slice, (n + 1) as i64);
            let moved = copy_forest(&u, 0, -t, -1, &BtForest::new());
            let repl = ts::replace_last_pub(&moved, 0);
            let mut out = ts::root();
            out.extend(repl);
            return out;
        }
    }
    let mut out = ts::root();
    out.extend(copy_forest(&slice, 0, -t, -1, &BtForest::new()));
    out
}

fn visit(
    f: &BtForest,
    stack: &mut Vec<(BtCol, Vec<Key>)>,
    best: &mut BtForest,
) -> Result<(), String> {
    let base = stack.len();
    for (i, c) in f.iter().enumerate() {
        let t = stack.len();
        if t == 0 {
            stack.push((Vec::new(), Vec::new()));
            continue;
        }
        if c.is_empty() || (base > 0 && c[0].0 < base as i64 - 1) {
            return Err("wrong first parent in layer".to_string());
        }
        let mut w: Vec<Key> = Vec::new();
        let keys = ts::keys_col(c, t as i64);
        for (j, ((p, h), a)) in c.iter().zip(keys.iter()).enumerate() {
            if !(0 <= *p && *p < t as i64) {
                return Err("parent does not point to an earlier visible column".to_string());
            }
            if !h.is_empty() {
                stack.push((c[..=j].to_vec(), keys[..j].to_vec()));
                visit(h, stack, best)?;
                stack.pop();
            }
            w = ts::append_key(w, a.clone());
        }
        if i + 1 < f.len() {
            let mut p = c[c.len() - 1].0;
            while p != 0 {
                let (col, visible) = &stack[p as usize];
                let k = ts::cursor(visible, &w);
                if k == col.len() {
                    break;
                }
                p = col[k].0;
            }
            if p == 0 && bigger(f, i + 1, t as i64, best) {
                *best = make(f, i + 1, t as i64);
            }
        }
        stack.push((c.clone(), keys));
    }
    stack.truncate(base);
    Ok(())
}

pub fn support(d: &BtForest) -> Result<BtForest, String> {
    let mut v = ts::root();
    v.extend(d.iter().cloned());
    if d.is_empty()
        || !d.iter().all(|c| !c.is_empty())
        || d[0][0].0 != 0
        || d[1..].iter().any(|c| c[0].0 == 0)
    {
        return Err("template must have exactly one root child tree".to_string());
    }
    if v >= *limit_ref() {
        return Err("root block reached the limit".to_string());
    }
    let mut best = ts::root();
    let mut stack: Vec<(BtCol, Vec<Key>)> = Vec::new();
    visit(&v, &mut stack, &mut best)?;
    if best >= *limit_ref() {
        return Err("necessary internal material reached limit".to_string());
    }
    let a = ts::floor(&best, d);
    let witness = ts::place(&a, d);
    if witness >= *limit_ref() || !reachable_stream(limit_ref(), &witness) {
        return Err("root block failed native expansion check".to_string());
    }
    Ok(a)
}
