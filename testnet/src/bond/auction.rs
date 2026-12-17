//! Uniform-price batch auction between B and S. Exact port of ballast/auction.py.

use super::{ceil, floor, Rat};
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive, Zero};
use std::collections::BTreeMap;

/// buys: (who, q, limit); sells: (who, s, limit). Returns the price and, per account,
/// what the trade adds (dB, dS). Escrow is returned by the caller.
pub fn clear(
    buys: &[(String, i128, Rat)],
    sells: &[(String, i128, Rat)],
    last_price: &Rat, // v0.8: the tie-break anchor is the protocol's reference price
) -> (Option<Rat>, BTreeMap<String, (i128, i128)>) {
    // v0.8: demand and supply at each candidate from sorted cumulative sums (O(n log n))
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
    // key = (vol, -dist, -|dem-sup|, -pi): lexicographic, larger wins, first wins on ties
    let mut best: Option<(i128, Rat, i128, Rat, i128, i128)> = None; // (vol, dist, imb, pi, dem, sup)
    for pi in cands {
        if !pi.is_positive() {
            continue;
        }
        let dem: i128 = b_suf[bl.partition_point(|x| x.0 < pi)];
        let sup: i128 = s_pre[sl.partition_point(|x| x.0 <= pi)];
        let vol = dem.min(sup);
        if vol <= 0 {
            continue;
        }
        let dist = if last_price.is_zero() { Rat::zero() } else { (pi.clone() - last_price).abs() };
        let imb = (dem - sup).abs();
        let better = match &best {
            None => true,
            Some((bv, bd, bi, bp, _, _)) => {
                if vol != *bv {
                    vol > *bv
                } else if dist != *bd {
                    dist < *bd
                } else if imb != *bi {
                    imb < *bi
                } else {
                    pi < *bp
                }
            }
        };
        if better {
            best = Some((vol, dist, imb, pi, dem, sup));
        }
    }
    let Some((vol, _, _, pi, dem, _sup)) = best else { return (None, BTreeMap::new()) };
    let mut fills: BTreeMap<String, (i128, i128)> = BTreeMap::new();
    let mut add = |who: &str, db: i128, ds: i128| {
        let e = fills.entry(who.to_string()).or_insert((0, 0));
        e.0 += db;
        e.1 += ds;
    };
    let (mut t_s, mut t_b) = (0i128, 0i128);
    for (who, q, l) in buys {
        if *l >= pi {
            let s_i = q * vol / dem;
            if s_i != 0 {
                let b_i = ceil(&(Rat::from_integer(BigInt::from(s_i)) * &pi));
                add(who, -b_i, s_i);
                t_s += s_i;
                t_b += b_i;
            }
        }
    }
    let elig: Vec<(&String, i128)> = sells.iter().filter(|s| s.2 <= pi).map(|s| (&s.0, s.1)).collect();
    let zi: i128 = elig.iter().map(|e| e.1).sum();
    let given: Vec<(&String, i128)> = elig
        .iter()
        .map(|(w, s)| {
            let g = if t_s != 0 {
                (*s).min(ceil(&Rat::new(BigInt::from(*s) * BigInt::from(t_s), BigInt::from(zi))))
            } else {
                0
            };
            (*w, g)
        })
        .collect();
    let g_tot: i128 = given.iter().map(|g| g.1).sum();
    for (who, s_j) in given {
        if s_j != 0 {
            let a = (BigInt::from(t_b) * BigInt::from(s_j) / BigInt::from(g_tot)).to_i128().unwrap();
            let b = floor(&(Rat::from_integer(BigInt::from(s_j)) * &pi));
            add(who, a.min(b), -s_j);
        }
    }
    (Some(pi), fills)
}
