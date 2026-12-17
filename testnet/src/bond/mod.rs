//! Bond: a peer-to-peer stable money system. Exact Rust port of the Python reference
//! (ballast/protocol.py, v0.7): every amount is an integer in micro-units (i128), every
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

pub fn floor(r: &Rat) -> i128 {
    r.floor().to_integer().to_i128().expect("i128 overflow")
}
pub fn ceil(r: &Rat) -> i128 {
    r.ceil().to_integer().to_i128().expect("i128 overflow")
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
}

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
    pub buys: Vec<(String, i128, Rat, i128)>, // who, S wanted, max B per S, B escrowed
    pub sells: Vec<(String, i128, Rat)>,      // who, S escrowed, min B per S
    pub last_price: Rat,
    pub prices: Vec<Rat>,
    pub refp: Rat, // v0.8: reference price of S, step-limited median of the window
}

fn get(m: &BTreeMap<String, i128>, k: &str) -> i128 {
    m.get(k).copied().unwrap_or(0)
}
fn add(m: &mut BTreeMap<String, i128>, k: &str, x: i128) {
    *m.entry(k.to_string()).or_insert(0) += x;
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
            buys: vec![],
            sells: vec![],
            last_price: Rat::zero(),
            prices: vec![],
            refp: Rat::zero(),
        };
        st.s_day_start = st.supply_s();
        st.b_day_start = st.supply_b();
        if let Some(p) = price {
            st.prices = vec![p.clone(); st.p.price_window];
            st.refp = p.clone();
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
    pub fn supply_s(&self) -> i128 {
        self.s.values().sum::<i128>()
            + self.entry_q.values().sum::<i128>()
            + self.ep_pool
            + self.vest.iter().map(|v| v.total - v.released).sum::<i128>()
            + self.sells.iter().map(|x| x.1).sum::<i128>()
    }

    // ---------------- user actions ----------------
    pub fn transfer(&mut self, frm: &str, to: &str, amount: i128) -> Result<(), ProtocolError> {
        let fee = (amount * self.p.fee_ppm + 999_999) / 1_000_000; // rounded up (v0.8)
        if amount <= 0 || get(&self.b, frm) < amount + fee {
            return Err(ProtocolError("insufficient B"));
        }
        add(&mut self.b, frm, -(amount + fee));
        add(&mut self.b, to, amount);
        self.pool += fee;
        add(&mut self.fees_paid, frm, fee);
        let to_payee = fee * self.p.payee_share_ppm / 1_000_000;
        add(&mut self.credits, frm, fee - to_payee);
        add(&mut self.credits, to, to_payee);
        Ok(())
    }
    pub fn request_exit(&mut self, who: &str, amount: i128) -> Result<(), ProtocolError> {
        if amount <= 0 || get(&self.b, who) < amount {
            return Err(ProtocolError("insufficient B"));
        }
        add(&mut self.b, who, -amount);
        add(&mut self.exit_q, who, amount);
        Ok(())
    }
    pub fn cancel_exit(&mut self, who: &str) {
        let amt = self.exit_q.remove(who).unwrap_or(0);
        add(&mut self.b, who, amt);
    }
    pub fn request_entry(&mut self, who: &str, amount: i128) -> Result<(), ProtocolError> {
        if amount <= 0 || get(&self.s, who) < amount {
            return Err(ProtocolError("insufficient S"));
        }
        add(&mut self.s, who, -amount);
        add(&mut self.entry_q, who, amount);
        Ok(())
    }
    pub fn cancel_entry(&mut self, who: &str) {
        let amt = self.entry_q.remove(who).unwrap_or(0);
        add(&mut self.s, who, amt);
    }
    pub fn order_buy_s(&mut self, who: &str, q: i128, lim: Rat) -> Result<(), ProtocolError> {
        let esc = ceil(&(rat(q) * &lim));
        if q < self.p.min_order.max(1) || !lim.is_positive() || get(&self.b, who) < esc {
            return Err(ProtocolError("bad buy order"));
        }
        add(&mut self.b, who, -esc);
        self.buys.push((who.to_string(), q, lim, esc));
        Ok(())
    }
    pub fn order_sell_s(&mut self, who: &str, s: i128, lim: Rat) -> Result<(), ProtocolError> {
        if s < self.p.min_order.max(1) || get(&self.s, who) < s || !lim.is_positive() {
            return Err(ProtocolError("bad sell order"));
        }
        add(&mut self.s, who, -s);
        self.sells.push((who.to_string(), s, lim));
        Ok(())
    }

    pub fn reference_price(&self) -> Rat {
        if self.refp.is_positive() { self.refp.clone() } else { self.last_price.clone() }
    }

    /// Entries: the lowest of the reference and every price in the window (v0.8).
    pub fn entry_price(&self) -> Rat {
        let mut xs: Vec<Rat> = self.prices.clone();
        if self.refp.is_positive() {
            xs.push(self.refp.clone());
        }
        xs.into_iter().min().unwrap_or_else(|| self.last_price.clone())
    }

    /// Clears the epoch's auction (with the reserve's buyback). Returns (price, dust S, buyback S).
    fn run_auction(&mut self) -> (Option<Rat>, i128, i128) {
        let r = self.reference_price();
        if self.reserve > 0 && r.is_positive() {
            let lim = r.clone();
            let q = floor(&(rat(self.reserve) / &lim));
            if q > 0 {
                let esc = ceil(&(rat(q) * &lim)).min(self.reserve);
                self.reserve -= esc;
                self.buys.push((PROT.to_string(), q, lim, esc));
            }
        }
        let b3: Vec<(String, i128, Rat)> = self.buys.iter().map(|x| (x.0.clone(), x.1, x.2.clone())).collect();
        let anchor = if r.is_positive() { r.clone() } else { self.last_price.clone() };
        let (pi, fills) = auction::clear(&b3, &self.sells, &anchor);
        for (who, _, _, esc) in std::mem::take(&mut self.buys) {
            add(&mut self.b, &who, esc);
        }
        for (who, x, _) in std::mem::take(&mut self.sells) {
            add(&mut self.s, &who, x);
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
        self.reserve += self.b.remove(PROT).unwrap_or(0);
        let buyback = self.s.remove(PROT).unwrap_or(0);
        self.epochs_since_trade = if pi.is_some() { 0 } else { self.epochs_since_trade + 1 };
        if let Some(p) = &pi {
            self.last_price = p.clone();
        }
        if self.last_price.is_positive() {
            self.prices.push(self.last_price.clone());
            let k = self.prices.len().saturating_sub(self.p.price_window);
            self.prices.drain(..k);
            let mut xs = self.prices.clone();
            xs.sort();
            let target = xs[(xs.len() - 1) / 2].clone();
            if !self.refp.is_positive() {
                self.refp = target;
            } else {
                let step = Rat::new(BigInt::from(self.p.ref_step_ppm), BigInt::from(1_000_000));
                let one = Rat::from_integer(BigInt::from(1));
                let lo = self.refp.clone() * (one.clone() - step.clone());
                let hi = self.refp.clone() * (one + step);
                self.refp = target.max(lo).min(hi);
            }
        }
        (pi, dust_s, buyback)
    }

    /// v0.5+ close: B's price in REF from proven readings; safe mode mints nothing.
    pub fn close_epoch_anchored(&mut self, readings: &[Reading]) -> CloseRecord {
        let mut price = anchor::anchor_price(readings);
        let (pi, dust, buyback) = self.run_auction(); // first: this epoch's trade counts (v0.8)
        if price.is_some() && self.epochs_since_trade >= self.p.stale_epochs {
            price = None;
        }
        let mut rec = match price {
            None => {
                let ps = floor(&(self.reference_price() * rat(UNIT))).max(1);
                self.close_epoch(ps, UNIT, true, ps)
            }
            Some(pb) => {
                if !self.last_price.is_positive() {
                    panic!("no auction price yet");
                }
                let price_b = floor(&(pb * rat(UNIT)));
                let ps = floor(&(self.reference_price() * rat(price_b))).max(1);
                let pe = floor(&(self.entry_price() * rat(price_b))).max(1);
                let mut r = self.close_epoch(ps, price_b, false, pe);
                r.anchored = true;
                r
            }
        };
        rec.auction_traded = pi.is_some();
        rec.auction_dust_s = dust;
        rec.buyback_s = buyback;
        rec
    }

    fn close_epoch(&mut self, price_s: i128, price_b: i128, safe: bool, pe: i128) -> CloseRecord {
        let p = self.p.clone();
        let (g_ppm, e_ppm) = if safe { (0, 0) } else { (p.g_ppm_per_day, p.e_ppm_per_day) };
        let epd = p.epochs_per_day;
        if self.epoch % epd == 0 {
            self.s_day_start = self.supply_s();
            self.b_day_start = self.supply_b();
            self.s_minted_today = 0;
            self.b_minted_today = 0;
        }
        let mut rec = CloseRecord { epoch: self.epoch, ..Default::default() };
        rec.reserve_burned = self.reserve;
        self.reserve = 0;

        // contraction
        let q_tot: i128 = self.exit_q.values().sum();
        let cap_day = self.s_day_start * g_ppm / 1_000_000;
        let cap_epoch = 0i128.max((cap_day - self.s_minted_today).min(if epd > 1 { cap_day / epd } else { cap_day }));
        let a = cap_epoch * price_s / UNIT;
        let f_tot = q_tot.min(a);
        let mut minted = 0;
        if q_tot != 0 && f_tot != 0 {
            // v0.8: each fill paid at this epoch's reference price, vesting from next epoch
            let mut new_q = BTreeMap::new();
            let mut filled = 0;
            for (who, q) in &self.exit_q {
                let f = q * f_tot / q_tot;
                let s_i = f * UNIT / price_s;
                if s_i != 0 {
                    self.vest.push(Vest { who: who.clone(), total: s_i, released: 0, start: self.epoch + 1 });
                }
                minted += s_i;
                filled += f;
                if q - f != 0 {
                    new_q.insert(who.clone(), q - f);
                }
            }
            self.exit_q = new_q;
            rec.exit_filled_b = filled;
        }
        self.s_minted_today += minted;
        rec.s_minted = minted;

        // expansion
        let e_tot: i128 = self.entry_q.values().sum();
        let mut b_minted = 0;
        if price_b > UNIT && e_tot != 0 {
            let cap_b_day = self.b_day_start * e_ppm / 1_000_000;
            let cap_b = 0i128.max((cap_b_day - self.b_minted_today).min(if epd > 1 { cap_b_day / epd } else { cap_b_day }));
            let want = e_tot * pe / UNIT;
            let g_tot = want.min(cap_b);
            let mut new_e = BTreeMap::new();
            let mut burned_s = 0;
            let entries: Vec<(String, i128)> = self.entry_q.iter().map(|(k, v)| (k.clone(), *v)).collect();
            for (who, e) in entries {
                let mut g = g_tot * e / e_tot;
                let mut s_used = -((-g * UNIT).div_euclid(pe)); // ceil(g*UNIT/pe), g >= 0
                if s_used > e {
                    s_used = e;
                    g = e * pe / UNIT;
                }
                let user_b = g - g * p.rho_ppm / 1_000_000;
                add(&mut self.b, &who, user_b);
                self.pool += g - user_b;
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

        // refunds by refund rights
        let t: i128 = self.credits.values().sum();
        let mut refunded = 0;
        if t != 0 {
            let budget = self.pool.min(t);
            for (who, c) in std::mem::take(&mut self.credits) {
                let r = c * budget / t;
                add(&mut self.b, &who, r);
                refunded += r;
            }
        }
        self.reserve += self.pool - refunded;
        self.pool = 0;
        self.fees_paid.clear();
        self.credits.clear();
        rec.refunded = refunded;

        // vesting
        let span = (p.vest_days * epd).max(1);
        let ep = self.epoch;
        let mut keep = vec![];
        for mut v in std::mem::take(&mut self.vest) {
            let due = v.total * span.min(0i128.max(ep + 1 - v.start)) / span;
            if due > v.released {
                add(&mut self.s, &v.who, due - v.released);
                v.released = due;
            }
            if v.released < v.total {
                keep.push(v);
            }
        }
        self.vest = keep;
        self.epoch += 1;
        rec
    }
}
