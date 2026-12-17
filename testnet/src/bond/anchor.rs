//! The anchor: B's price in REF from proven market readings. Exact port of ballast/anchor.py.

use super::Rat;
use num_bigint::BigInt;
use num_traits::{Signed, Zero};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const QUORUM: usize = 3;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Reading {
    pub chain: String,
    pub issuer: String,
    pub num: i128,
    pub den: i128,
    pub proof_ok: bool,
}

fn median(xs: &mut Vec<Rat>) -> Rat {
    xs.sort();
    let n = xs.len();
    if n % 2 == 1 {
        xs[n / 2].clone()
    } else {
        (xs[n / 2 - 1].clone() + xs[n / 2].clone()) / Rat::from_integer(BigInt::from(2))
    }
}

/// Median of issuer medians, with quorum and majority agreement. None = safe mode.
pub fn anchor_price(readings: &[Reading]) -> Option<Rat> {
    let max_spread = Rat::new(BigInt::from(2), BigInt::from(100));
    let mut per_issuer: BTreeMap<String, Vec<Rat>> = BTreeMap::new();
    let mut seen: BTreeSet<(String, String)> = BTreeSet::new();
    for r in readings {
        if r.den == 0 {
            continue;
        }
        let p = Rat::new(BigInt::from(r.num), BigInt::from(r.den));
        let key = (r.chain.clone(), r.issuer.clone());
        if !r.proof_ok || !p.is_positive() || seen.contains(&key) {
            continue;
        }
        seen.insert(key);
        per_issuer.entry(r.issuer.clone()).or_default().push(p);
    }
    let mut votes: Vec<Rat> = per_issuer.into_values().map(|mut v| median(&mut v)).collect();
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
