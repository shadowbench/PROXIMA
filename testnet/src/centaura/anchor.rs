//! The anchor: B's price in REF from proven market readings. Exact port of ballast/anchor.py.

use super::Rat;
use num_bigint::BigInt;
use num_traits::{Signed, Zero};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const QUORUM: usize = 3;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Reading {
    pub chain: String,
    pub issuer: String,
    pub num: i128,
    pub den: i128,
    pub proof_ok: bool,
}

/// Lower median: an actual reading, never a midpoint (v0.8).
fn median(xs: &mut Vec<Rat>) -> Rat {
    xs.sort();
    xs[(xs.len() - 1) / 2].clone()
}

/// Median of issuer medians, with quorum and majority agreement. None = safe mode.
pub fn anchor_price(readings: &[Reading]) -> Option<Rat> {
    let max_spread = Rat::new(BigInt::from(2), BigInt::from(100));
    // v0.8: every reading of a (chain, issuer) counts (their median), not the first to arrive
    let mut per_src: BTreeMap<(String, String), Vec<Rat>> = BTreeMap::new();
    for r in readings {
        if r.den == 0 {
            continue;
        }
        let p = Rat::new(BigInt::from(r.num), BigInt::from(r.den));
        if !r.proof_ok || !p.is_positive() {
            continue;
        }
        per_src.entry((r.chain.clone(), r.issuer.clone())).or_default().push(p);
    }
    let mut per_issuer: BTreeMap<String, Vec<Rat>> = BTreeMap::new();
    for ((_, issuer), mut ps) in per_src {
        per_issuer.entry(issuer).or_default().push(median(&mut ps));
    }
    let mut votes: Vec<Rat> = vec![];
    for (_, mut ps) in per_issuer {
        let m = median(&mut ps);
        let ok = ps.iter().filter(|x| ((*x).clone() - &m).abs() <= &max_spread * &m).count();
        if 2 * ok > ps.len() {
            votes.push(m);
        }
    }
    if votes.len() < QUORUM {
        return None;
    }
    let med = median(&mut votes);
    let agree = votes.iter().filter(|v| ((*v).clone() - &med).abs() <= &max_spread * &med).count();
    if 2 * agree <= votes.len() || med.is_zero() {
        return None;
    }
    Some(med)
}
