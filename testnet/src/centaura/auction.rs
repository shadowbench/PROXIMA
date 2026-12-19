//! Uniform-price batch auction between B and S. Exact port of ballast/centaura/auction.py (v0.9).

use super::{ceil, floor, Rat};
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive};
use std::collections::BTreeMap;

/// Split integer `total` in proportion to `weights`: floor, then the largest remainders
/// get one more (ties: earlier index first), so the parts sum to `total` exactly.
pub fn alloc(total: i128, weights: &[i128]) -> Vec<i128> {
    let w_sum: i128 = weights.iter().sum();
    if w_sum == 0 || total == 0 {
        return vec![0; weights.len()];
    }
    let t = BigInt::from(total);
    let ws = BigInt::from(w_sum);
    let mut base: Vec<i128> = Vec::with_capacity(weights.len());
    let mut rems: Vec<(BigInt, usize)> = Vec::with_capacity(weights.len());
    for (k, w) in weights.iter().enumerate() {
        let prod = &t * BigInt::from(*w);
        base.push((&prod / &ws).to_i128().expect("alloc"));
        rems.push((prod % &ws, k));
    }
    let left = total - base.iter().sum::<i128>();
    rems.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for (_, k) in rems.into_iter().take(left.max(0) as usize) {
        base[k] += 1;
    }
    base
}

/// v0.9 clearing. buys: (who, q, limit); sells: (who, s, limit). Returns the price, per
/// account what the trade adds (dB, dS), and the S each sell order gave (in order).
/// Price choice: largest volume, then smallest imbalance, then closest to the anchor
/// (lower price on a tie); with no anchor, the lower median of the tied prices.
pub fn clear(
    buys: &[(String, i128, Rat)],
    sells: &[(String, i128, Rat)],
    anchor: &Rat,
) -> (Option<Rat>, BTreeMap<String, (i128, i128)>, Vec<i128>) {
    let none = || (None, BTreeMap::new(), vec![0i128; sells.len()]);
    let mut bl: Vec<(Rat, i128)> = buys.iter().map(|b| (b.2.clone(), b.1)).collect();
    bl.sort();
    let mut sl: Vec<(Rat, i128)> = sells.iter().map(|s| (s.2.clone(), s.1)).collect();
    sl.sort();
    let mut b_suf = vec![0i128; bl.len() + 1];
    for i in (0..bl.len()).rev() {
        b_suf[i] = b_suf[i + 1] + bl[i].1;
    }
    let mut s_pre = vec![0i128; sl.len() + 1];
    for i in 0..sl.len() {
        s_pre[i + 1] = s_pre[i] + sl[i].1;
    }
    let mut cands: Vec<Rat> = buys.iter().map(|b| b.2.clone()).chain(sells.iter().map(|s| s.2.clone())).collect();
    cands.sort();
    cands.dedup();
    let mut scored: Vec<(i128, i128, Rat, i128, i128)> = vec![]; // (vol, imb, pi, dem, sup), pi ascending
    for pi in cands {
        if !pi.is_positive() {
            continue;
        }
        let dem: i128 = b_suf[bl.partition_point(|x| x.0 < pi)];
        let sup: i128 = s_pre[sl.partition_point(|x| x.0 <= pi)];
        let vol = dem.min(sup);
        if vol > 0 {
            scored.push((vol, (dem - sup).abs(), pi, dem, sup));
        }
    }
    if scored.is_empty() {
        return none();
    }
    let vmax = scored.iter().map(|x| x.0).max().unwrap();
    let imin = scored.iter().filter(|x| x.0 == vmax).map(|x| x.1).min().unwrap();
    let top: Vec<&(i128, i128, Rat, i128, i128)> = scored.iter().filter(|x| x.0 == vmax && x.1 == imin).collect();
    let pick = if anchor.is_positive() {
        let mut best = top[0];
        for x in &top[1..] {
            let (d, bd) = ((x.2.clone() - anchor).abs(), (best.2.clone() - anchor).abs());
            if d < bd || (d == bd && x.2 < best.2) {
                best = x;
            }
        }
        best
    } else {
        top[(top.len() - 1) / 2]
    };
    let (vol, pi, dem) = (pick.0, pick.2.clone(), pick.3);
    let mut fills: BTreeMap<String, (i128, i128)> = BTreeMap::new();
    let mut add = |who: &str, db: i128, ds: i128| {
        let e = fills.entry(who.to_string()).or_insert((0, 0));
        e.0 += db;
        e.1 += ds;
    };
    let den = pi.denom().to_i128().expect("price denominator");
    let mut t_s = 0i128;
    for (who, q, l) in buys {
        if *l >= pi {
            let mut s_i = (BigInt::from(*q) * BigInt::from(vol) / BigInt::from(dem)).to_i128().expect("fill");
            let ri = |s: i128| Rat::from_integer(BigInt::from(s));
            if s_i != 0 && Rat::from_integer(BigInt::from(ceil(&(ri(s_i) * &pi)))) > ri(s_i) * l {
                s_i -= s_i % den; // never pay above the limit: s_i * pi is then whole micro-B
            }
            if s_i != 0 {
                add(who, -ceil(&(ri(s_i) * &pi)), s_i);
                t_s += s_i;
            }
        }
    }
    if t_s == 0 {
        return none();
    }
    let idx: Vec<usize> = (0..sells.len()).filter(|&k| sells[k].2 <= pi).collect();
    let parts = alloc(t_s, &idx.iter().map(|&k| sells[k].1).collect::<Vec<_>>());
    let mut given = vec![0i128; sells.len()];
    for (&k, s_j) in idx.iter().zip(parts) {
        if s_j != 0 {
            add(&sells[k].0, floor(&(Rat::from_integer(BigInt::from(s_j)) * &pi)), -s_j);
            given[k] = s_j;
        }
    }
    (Some(pi), fills, given)
}
