//! Centaura: a peer-to-peer stable money system. Exact Rust port of the Python reference
//! (ballast/centaura/protocol.py, v0.9): every amount is an integer in micro-units (i128), every
//! price an exact rational. A differential test replays random operation logs through both
//! and requires identical state after every epoch.

pub mod anchor;
pub mod auction;

use anchor::Reading;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Rat = BigRational;
pub const UNIT: i128 = 1_000_000;
const PROT: &str = "__protocol__";

/// Every amount is bounded at the door (max_amount, max_limit_micro), and every product is
/// computed in big integers, so these conversions cannot fail for any reachable state
/// (supplies far below 1e38 micro-units). Should one ever fail, the node's executor catches
/// the panic and skips the transaction instead of halting (red-team code review 1).
pub fn floor(r: &Rat) -> i128 {
    r.floor().to_integer().to_i128().expect("i128 overflow")
}
pub fn ceil(r: &Rat) -> i128 {
    r.ceil().to_integer().to_i128().expect("i128 overflow")
}
fn bi(n: i128) -> BigInt {
    BigInt::from(n)
}
/// floor(a * b / c) in big integers (c > 0)
fn muldiv(a: i128, b: i128, c: i128) -> i128 {
    let (n, d) = (bi(a) * bi(b), bi(c));
    let q = &n / &d;
    let q = if (&n % &d).is_negative() { q - 1 } else { q };
    q.to_i128().expect("i128 overflow")
}
fn rat(n: i128) -> Rat {
    Rat::from_integer(BigInt::from(n))
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Params {
    pub epochs_per_day: i128,
    pub g_ppm_per_day: i128,
    pub e_ppm_per_day: i128,
    pub fee_ppm: i128,
    pub rho_ppm: i128,
    pub episode_max_days: i128,
    pub episode_dust_ppm: i128,
    pub payee_share_ppm: i128,
    pub stale_epochs: i128,
    pub vest_days: i128,
    pub price_window: usize,
    pub ref_step_ppm: i128,
    pub min_order: i128,
    pub ref_step_down_ppm: i128,
    // v0.9
    pub min_exit: i128,
    pub exit_lock_epochs: i128,
    pub min_trade_b: i128,
    pub min_trade_ppm: i128,
    pub min_cover_ppm: i128,
    pub max_amount: i128,
    pub max_limit_micro: i128,
    pub entry_window: usize,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            epochs_per_day: 1,
            g_ppm_per_day: 20_000,
            e_ppm_per_day: 20_000,
            fee_ppm: 1_000,
            rho_ppm: 100_000,
            episode_max_days: 90,
            episode_dust_ppm: 1_000,
            payee_share_ppm: 500_000,
            stale_epochs: 5,
            vest_days: 30,
            price_window: 5,
            ref_step_ppm: 50_000,
            min_order: 1_000,
            ref_step_down_ppm: 50_000,
            min_exit: 1_000_000,
            exit_lock_epochs: 3,
            min_trade_b: 1_000_000,
            min_trade_ppm: 1_000,
            min_cover_ppm: 100_000,
            max_amount: 1_000_000_000_000_000_000,
            max_limit_micro: 1_000_000_000_000_000_000,
            entry_window: 30,
        }
    }
}

#[derive(Debug)]
pub struct ProtocolError(pub &'static str);

/// What one epoch close did (the parts the tests and the network report).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct CloseRecord {
    pub epoch: i128,
    pub anchored: bool,
    pub reserve_burned: i128,
    pub exit_filled_b: i128,
    pub s_minted: i128,
    pub s_dust_burned: i128,
    pub episode_settled: bool,
    pub entry_burned_s: i128,
    pub b_minted: i128,
    pub refunded: i128,
    pub auction_traded: bool,
    pub auction_dust_s: i128,
    pub buyback_s: i128,
    pub claim_paid_b: i128,
}

/// v0.9 exit claim: B value owed (total), B value paid so far, first epoch it pays.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Vest {
    pub who: String,
    pub total: i128,
    pub released: i128,
    pub start: i128,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct State {
    pub p: Params,
    pub b: BTreeMap<String, i128>,
    pub s: BTreeMap<String, i128>,
    pub exit_q: BTreeMap<String, i128>,
    pub entry_q: BTreeMap<String, i128>,
    pub fees_paid: BTreeMap<String, i128>,
    pub credits: BTreeMap<String, i128>,
    pub epochs_since_trade: i128,
    pub pool: i128,
    pub reserve: i128,
    pub epoch: i128,
    pub s_day_start: i128,
    pub b_day_start: i128,
    pub s_minted_today: i128,
    pub b_minted_today: i128,
    pub ep_pool: i128,
    pub ep_filled: BTreeMap<String, i128>,
    pub ep_start: i128,
    pub vest: Vec<Vest>,
    pub exit_t: BTreeMap<String, i128>,
    pub buys: Vec<(String, i128, Rat, i128)>, // who, S wanted, max B per S, B escrowed
    pub sells: Vec<(String, i128, Rat)>,      // who, S escrowed, min B per S
    pub last_price: Rat,
    pub prices: Vec<Rat>,
    pub long_prices: Vec<Rat>,
    pub epoch_price: Option<Rat>,
    pub refp: Rat,
}

fn get(m: &BTreeMap<String, i128>, k: &str) -> i128 {
    m.get(k).copied().unwrap_or(0)
}
fn add(m: &mut BTreeMap<String, i128>, k: &str, x: i128) {
    *m.entry(k.to_string()).or_insert(0) += x;
}
fn ppm(x: i128) -> Rat {
    Rat::new(bi(x), bi(1_000_000))
}

impl State {
    pub fn genesis(p: Params, b: BTreeMap<String, i128>, s: BTreeMap<String, i128>, price: Option<Rat>) -> State {
        let mut st = State {
            p,
            b: b.into_iter().filter(|(_, v)| *v != 0).collect(),
            s: s.into_iter().filter(|(_, v)| *v != 0).collect(),
            exit_q: BTreeMap::new(),
            entry_q: BTreeMap::new(),
            fees_paid: BTreeMap::new(),
            credits: BTreeMap::new(),
            epochs_since_trade: 0,
            pool: 0,
            reserve: 0,
            epoch: 0,
            s_day_start: 0,
            b_day_start: 0,
            s_minted_today: 0,
            b_minted_today: 0,
            ep_pool: 0,
            ep_filled: BTreeMap::new(),
            ep_start: -1,
            vest: vec![],
            exit_t: BTreeMap::new(),
            buys: vec![],
            sells: vec![],
            last_price: Rat::zero(),
            prices: vec![],
            long_prices: vec![],
            epoch_price: None,
            refp: Rat::zero(),
        };
        st.s_day_start = st.supply_s();
        st.b_day_start = st.supply_b();
        if let Some(p) = price {
            st.prices = vec![p.clone(); st.p.price_window];
            st.refp = p.clone();
            st.long_prices = vec![p.clone(); st.p.entry_window];
            st.last_price = p;
        }
        st
    }

    pub fn supply_b(&self) -> i128 {
        self.b.values().sum::<i128>()
            + self.exit_q.values().sum::<i128>()
            + self.pool
            + self.reserve
            + self.buys.iter().map(|x| x.3).sum::<i128>()
    }
    /// Exit claims are B value owed, not S: S is minted only as each tranche is paid.
    pub fn supply_s(&self) -> i128 {
        self.s.values().sum::<i128>()
            + self.entry_q.values().sum::<i128>()
            + self.ep_pool
            + self.sells.iter().map(|x| x.1).sum::<i128>()
    }
    pub fn claims_b(&self) -> i128 {
        self.vest.iter().map(|v| v.total - v.released).sum()
    }

    // ---------------- validation ----------------
    fn who_ok(who: &str) -> Result<(), ProtocolError> {
        if who == PROT { Err(ProtocolError("reserved account")) } else { Ok(()) }
    }
    fn amt_ok(&self, x: i128) -> Result<(), ProtocolError> {
        if x <= 0 || x > self.p.max_amount { Err(ProtocolError("bad amount")) } else { Ok(()) }
    }
    /// Limits are integer micro-B per whole S, at most max_limit_micro.
    fn limit_ok(&self, lim: &Rat) -> Result<(), ProtocolError> {
        let m = lim.clone() * rat(UNIT);
        if !m.is_integer() || !m.is_positive() || m > rat(self.p.max_limit_micro) {
            return Err(ProtocolError("bad limit"));
        }
        Ok(())
    }

    // ---------------- user actions ----------------
    pub fn transfer(&mut self, frm: &str, to: &str, amount: i128) -> Result<(), ProtocolError> {
        if amount <= 0 || amount > self.p.max_amount {
            return Err(ProtocolError("insufficient B"));
        }
        let fee = muldiv(amount, self.p.fee_ppm, 1) + 999_999;
        let fee = fee / 1_000_000; // rounded up
        if get(&self.b, frm) < amount + fee {
            return Err(ProtocolError("insufficient B"));
        }
        add(&mut self.b, frm, -(amount + fee));
        add(&mut self.b, to, amount);
        self.pool += fee;
        add(&mut self.fees_paid, frm, fee);
        let to_payee = muldiv(fee, self.p.payee_share_ppm, 1_000_000);
        add(&mut self.credits, frm, fee - to_payee);
        add(&mut self.credits, to, to_payee);
        Ok(())
    }
    pub fn request_exit(&mut self, who: &str, amount: i128) -> Result<(), ProtocolError> {
        State::who_ok(who)?;
        self.amt_ok(amount)?;
        if amount < self.p.min_exit || get(&self.b, who) < amount {
            return Err(ProtocolError("insufficient B"));
        }
        add(&mut self.b, who, -amount);
        add(&mut self.exit_q, who, amount);
        self.exit_t.insert(who.to_string(), self.epoch);
        Ok(())
    }
    /// v0.9: a request is locked for exit_lock_epochs (no free option to crowd the queue).
    pub fn cancel_exit(&mut self, who: &str) -> Result<(), ProtocolError> {
        if self.exit_q.contains_key(who)
            && self.epoch - self.exit_t.get(who).copied().unwrap_or(-1_000_000_000) < self.p.exit_lock_epochs
        {
            return Err(ProtocolError("exit locked"));
        }
        let amt = self.exit_q.remove(who).unwrap_or(0);
        self.exit_t.remove(who);
        if amt != 0 {
            add(&mut self.b, who, amt);
        }
        Ok(())
    }
    pub fn request_entry(&mut self, who: &str, amount: i128) -> Result<(), ProtocolError> {
        State::who_ok(who)?;
        self.amt_ok(amount)?;
        if get(&self.s, who) < amount {
            return Err(ProtocolError("insufficient S"));
        }
        add(&mut self.s, who, -amount);
        add(&mut self.entry_q, who, amount);
        Ok(())
    }
    pub fn cancel_entry(&mut self, who: &str) {
        let amt = self.entry_q.remove(who).unwrap_or(0);
        if amt != 0 {
            add(&mut self.s, who, amt);
        }
    }
    pub fn order_buy_s(&mut self, who: &str, q: i128, lim: Rat) -> Result<(), ProtocolError> {
        let bad = ProtocolError("bad buy order");
        if State::who_ok(who).is_err() || self.amt_ok(q).is_err() || self.limit_ok(&lim).is_err() || q < self.p.min_order.max(1) {
            return Err(bad);
        }
        let esc = ceil(&(rat(q) * &lim)); // validated first: no overflow (code review 1)
        if get(&self.b, who) < esc {
            return Err(bad);
        }
        add(&mut self.b, who, -esc);
        self.buys.push((who.to_string(), q, lim, esc));
        Ok(())
    }
    pub fn order_sell_s(&mut self, who: &str, s: i128, lim: Rat) -> Result<(), ProtocolError> {
        let bad = ProtocolError("bad sell order");
        if State::who_ok(who).is_err() || self.amt_ok(s).is_err() || self.limit_ok(&lim).is_err() || s < self.p.min_order.max(1) || get(&self.s, who) < s {
            return Err(bad);
        }
        add(&mut self.s, who, -s);
        self.sells.push((who.to_string(), s, lim));
        Ok(())
    }

    pub fn reference_price(&self) -> Rat {
        if self.refp.is_positive() { self.refp.clone() } else { self.last_price.clone() }
    }

    /// Entries: the lowest of the reference, the last counted trade, this epoch's clearing
    /// (counted or not) and, once 30 counted prices exist, their lower median.
    pub fn entry_price(&self) -> Rat {
        let mut lp = self.long_prices.clone();
        lp.sort();
        let long_med = if lp.len() >= self.p.entry_window && !lp.is_empty() { lp[(lp.len() - 1) / 2].clone() } else { Rat::zero() };
        let ep = self.epoch_price.clone().unwrap_or_else(Rat::zero);
        [self.refp.clone(), self.last_price.clone(), ep, long_med]
            .into_iter()
            .filter(|x| x.is_positive())
            .min()
            .unwrap_or_else(Rat::zero)
    }

    /// v0.9 auction: the market sets the price alone; the reserve then buys, at that price,
    /// from sellers left unfilled at or below it, only when it is at or below the reference.
    /// A trade counts as a price only above the notional floor. Returns (price, dust, buyback).
    fn run_auction(&mut self) -> (Option<Rat>, i128, i128) {
        let r = self.reference_price();
        let b3: Vec<(String, i128, Rat)> = self.buys.iter().map(|x| (x.0.clone(), x.1, x.2.clone())).collect();
        let anchor = if r.is_positive() { r.clone() } else { self.last_price.clone() };
        let (pi, fills, mut given) = auction::clear(&b3, &self.sells, &anchor);
        for (who, _, _, esc) in std::mem::take(&mut self.buys) {
            add(&mut self.b, &who, esc);
        }
        for (who, x, _) in self.sells.iter() {
            add(&mut self.s, who, *x);
        }
        let (mut db_tot, mut ds_tot) = (0i128, 0i128);
        for (who, (db, ds)) in fills {
            add(&mut self.b, &who, db);
            add(&mut self.s, &who, ds);
            db_tot += db;
            ds_tot += ds;
        }
        self.reserve += -db_tot;
        let dust_s = -ds_tot;
        let mut buyback = 0i128;
        let notional = match &pi { Some(p) => floor(&(rat(given.iter().sum::<i128>()) * p)), None => 0 };
        if let Some(p) = &pi {
            let left: Vec<(usize, i128)> = self
                .sells
                .iter()
                .enumerate()
                .filter(|(k, (_, x, l))| l <= p && x - given[*k] > 0)
                .map(|(k, (_, x, _))| (k, x - given[k]))
                .collect();
            if !left.is_empty() && self.reserve > 0 && r.is_positive() && *p <= r {
                let cap = floor(&(rat(self.reserve) / p));
                let t = left.iter().map(|x| x.1).sum::<i128>().min(cap);
                let parts = auction::alloc(t, &left.iter().map(|x| x.1).collect::<Vec<_>>());
                for ((k, _), part) in left.iter().zip(parts) {
                    if part != 0 {
                        let paid = floor(&(rat(part) * p));
                        let seller = self.sells[*k].0.clone();
                        add(&mut self.s, &seller, -part);
                        add(&mut self.b, &seller, paid);
                        self.reserve -= paid;
                        given[*k] += part;
                        buyback += part;
                    }
                }
            }
        }
        self.sells.clear();
        let mut floor_b = self.p.min_trade_b;
        if let Some(p) = &pi {
            let mv = floor(&(rat(self.supply_s()) * p));
            floor_b = floor_b.max(muldiv(mv, self.p.min_trade_ppm, 1_000_000));
        }
        let counted = pi.is_some() && notional >= floor_b;
        self.epochs_since_trade = if counted { 0 } else { self.epochs_since_trade + 1 };
        self.epoch_price = pi.clone();
        if counted {
            let p = pi.clone().unwrap();
            self.last_price = p.clone();
            self.prices.push(p.clone());
            let k = self.prices.len().saturating_sub(self.p.price_window.max(1));
            self.prices.drain(..k);
            self.long_prices.push(p);
            let k = self.long_prices.len().saturating_sub(self.p.entry_window.max(1));
            self.long_prices.drain(..k);
            let mut xs = self.prices.clone();
            xs.sort();
            let target = xs[(xs.len() - 1) / 2].clone();
            if !self.refp.is_positive() {
                self.refp = target;
            } else {
                let one = rat(1);
                let lo = self.refp.clone() * (one.clone() - ppm(self.p.ref_step_down_ppm));
                let hi = self.refp.clone() * (one + ppm(self.p.ref_step_ppm));
                let rr = target.max(lo.clone()).min(hi.clone());
                // bounded size: round to 1e-12, staying inside the band
                let tp = bi(1_000_000_000_000);
                let mut q = Rat::new((rr.clone() * Rat::from_integer(tp.clone())).trunc().to_integer(), tp.clone());
                if q < lo {
                    q += Rat::new(bi(1), tp);
                }
                self.refp = if lo <= q && q <= hi && q.is_positive() { q } else { rr };
            }
        }
        (pi, dust_s, buyback)
    }

    /// v0.5+ close: B's price in REF from proven readings; safe mode mints nothing.
    pub fn close_epoch_anchored(&mut self, readings: &[Reading]) -> CloseRecord {
        let mut price = anchor::anchor_price(readings);
        let (pi, dust, buyback) = self.run_auction(); // first: this epoch's trade counts
        if price.is_some() && self.epochs_since_trade >= self.p.stale_epochs {
            price = None;
        }
        let live = price.is_some() && self.reference_price().is_positive();
        let mut rec = if !live {
            let rp = self.reference_price();
            let ps = if rp.is_positive() { rp * rat(UNIT) } else { rat(1) };
            self.close_epoch(ps, rat(UNIT), true, None)
        } else {
            let price_b = rat(floor(&(price.unwrap() * rat(UNIT))));
            let ps = self.reference_price() * &price_b;
            let pe = self.entry_price() * &price_b;
            let mut r = self.close_epoch(ps, price_b, false, Some(pe));
            r.anchored = true;
            r
        };
        rec.auction_traded = pi.is_some();
        rec.auction_dust_s = dust;
        rec.buyback_s = buyback;
        rec
    }

    fn close_epoch(&mut self, price_s: Rat, price_b: Rat, safe: bool, pe: Option<Rat>) -> CloseRecord {
        let p = self.p.clone();
        let pe = pe.unwrap_or_else(|| price_s.clone());
        let (g_ppm, e_ppm) = if safe { (0, 0) } else { (p.g_ppm_per_day, p.e_ppm_per_day) };
        let epd = p.epochs_per_day.max(1);
        if self.epoch % epd == 0 {
            self.s_day_start = self.supply_s();
            self.b_day_start = self.supply_b();
            self.s_minted_today = 0;
            self.b_minted_today = 0;
        }
        let mut rec = CloseRecord { epoch: self.epoch, ..Default::default() };
        rec.reserve_burned = self.reserve;
        self.reserve = 0;

        let cap_day = muldiv(self.s_day_start, g_ppm, 1_000_000);
        let cap_epoch = 0i128.max((cap_day - self.s_minted_today).min(if epd > 1 { cap_day / epd } else { cap_day }));
        let span = (p.vest_days * epd).max(1);
        let unit = rat(UNIT);

        // 2a. pay the tranches due on open claims, at this epoch's price, within the cap
        let due: Vec<i128> = self
            .vest
            .iter()
            .map(|v| {
                let sched = muldiv(v.total, span.min(0i128.max(self.epoch + 1 - v.start)), span);
                0i128.max(sched - v.released)
            })
            .collect();
        let d_tot: i128 = due.iter().sum();
        let cap_value = rat(cap_epoch) * &price_s / &unit;
        let payable = d_tot.min(floor(&cap_value));
        let (mut minted, mut paid_b) = (0i128, 0i128);
        if d_tot != 0 && payable != 0 {
            let parts = auction::alloc(payable, &due);
            for (v, part) in self.vest.iter_mut().zip(parts) {
                if part == 0 {
                    continue;
                }
                let s_i = floor(&(rat(part) * &unit / &price_s));
                if s_i != 0 {
                    let used = ceil(&(rat(s_i) * &price_s / &unit)).min(part);
                    add(&mut self.s, &v.who, s_i);
                    v.released += used;
                    minted += s_i;
                    paid_b += used;
                }
            }
        }
        let dust_unit = price_s.clone() / &unit;
        self.vest.retain(|v| v.total - v.released > 0 && rat(v.total - v.released) >= dust_unit);
        rec.claim_paid_b = paid_b;

        // 2b. fill new exits (B at or below REF) as claims, admitted while payments fit the cap
        let q_tot: i128 = self.exit_q.values().sum();
        let mut filled = 0;
        if q_tot != 0 && price_b <= unit {
            let ep = self.epoch;
            let rate: i128 = self
                .vest
                .iter()
                .map(|v| {
                    let left = (span - 0i128.max(ep - v.start)).max(1);
                    (v.total - v.released + left - 1) / left
                })
                .sum();
            let headroom = 0i128.max(floor(&cap_value) - rate) * span;
            let f_tot = q_tot.min(headroom);
            if f_tot != 0 {
                let accts: Vec<(String, i128)> = self.exit_q.iter().map(|(k, v)| (k.clone(), *v)).collect();
                let parts = auction::alloc(f_tot, &accts.iter().map(|x| x.1).collect::<Vec<_>>());
                let mut new_q = BTreeMap::new();
                for ((a, q), f) in accts.into_iter().zip(parts) {
                    if f != 0 {
                        self.vest.push(Vest { who: a.clone(), total: f, released: 0, start: self.epoch + 1 });
                        filled += f;
                    }
                    if q - f != 0 {
                        new_q.insert(a, q - f);
                    } else {
                        self.exit_t.remove(&a);
                    }
                }
                self.exit_q = new_q;
            }
        }
        rec.exit_filled_b = filled;
        self.s_minted_today += minted;
        rec.s_minted = minted;

        // 3. expansion: B above REF and S's market value covers min_cover of B supply
        let e_tot: i128 = self.entry_q.values().sum();
        let mut b_minted = 0;
        let cover_ok = rat(self.supply_s()) * &price_s / &unit * rat(1_000_000)
            >= rat(p.min_cover_ppm) * rat(self.supply_b()) * &price_b / &unit;
        if price_b > unit && e_tot != 0 && cover_ok {
            let cap_b_day = muldiv(self.b_day_start, e_ppm, 1_000_000);
            let cap_b = 0i128.max((cap_b_day - self.b_minted_today).min(if epd > 1 { cap_b_day / epd } else { cap_b_day }));
            let want = floor(&(rat(e_tot) * &pe / &unit));
            let g_tot = want.min(cap_b);
            let prem = (price_b.clone() - &unit) / &price_b;
            let accts: Vec<(String, i128)> = self.entry_q.iter().map(|(k, v)| (k.clone(), *v)).collect();
            let parts = auction::alloc(g_tot, &accts.iter().map(|x| x.1).collect::<Vec<_>>());
            let mut new_e = BTreeMap::new();
            let mut burned_s = 0;
            for ((who, e), g0) in accts.into_iter().zip(parts) {
                let mut g = g0;
                let mut s_used = if g != 0 { ceil(&(rat(g) * &unit / &pe)) } else { 0 };
                if s_used > e {
                    s_used = e;
                    g = floor(&(rat(e) * &pe / &unit));
                }
                let fee = floor(&(rat(g) * rat(p.rho_ppm) * &prem / rat(1_000_000)));
                add(&mut self.b, &who, g - fee);
                self.pool += fee;
                b_minted += g;
                burned_s += s_used;
                if e - s_used != 0 {
                    new_e.insert(who, e - s_used);
                }
            }
            self.entry_q = new_e;
            self.b_minted_today += b_minted;
            rec.entry_burned_s = burned_s;
        }
        rec.b_minted = b_minted;

        // 4. refunds by refund rights
        let t: i128 = self.credits.values().sum();
        let mut refunded = 0;
        if t != 0 {
            let budget = self.pool.min(t);
            for (who, c) in std::mem::take(&mut self.credits) {
                let r = muldiv(c, budget, t);
                add(&mut self.b, &who, r);
                refunded += r;
            }
        }
        self.reserve += self.pool - refunded;
        self.pool = 0;
        self.fees_paid.clear();
        self.credits.clear();
        rec.refunded = refunded;
        self.epoch += 1;
        rec
    }
}
