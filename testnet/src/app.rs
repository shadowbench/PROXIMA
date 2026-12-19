//! The ledger of one world: balances, fee burning, epoch reports, light clients of the other
//! worlds, issuance by the rule with the hold rule, and burn-and-mint transfers with nullifiers.
//! Execution is deterministic: every validator re-executes a proposed block and must reach the
//! same state hash.

use crate::types::*;
use num_bigint::BigInt;
use proxima_testnet::centaura::{self, anchor::Reading, CloseRecord, Rat};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Recorded {
    pub burned: u64,
    pub on_time: bool,
    pub close_time: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Issue {
    pub floor: u64,
    pub activity: Option<u64>, // None while held
    pub settled_at: Option<u64>, // block time of settlement
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct App {
    pub world: u8,
    pub nworlds: u8,
    pub started: bool,
    pub epoch: u64,
    pub balances: BTreeMap<Key, u64>,
    pub seen: BTreeSet<Hash>,
    pub burned_cur: u64,
    pub outgoing_cur: Vec<Outgoing>,
    pub reports: BTreeMap<(u8, u64), Recorded>,
    pub report_hashes: BTreeMap<(u8, u64), Hash>,
    pub nullifiers: BTreeMap<Hash, u64>,
    pub outgoing_all: BTreeMap<Hash, u64>,
    pub issued: BTreeMap<u64, Issue>,
    pub fees_total: u64,
    pub issued_total: u64,
    pub minted_total: u64,
    pub burned_out_total: u64,
    pub rejected_reports: u64,
    pub duplicate_reports: u64,
    pub conflicting_reports: u64,
    pub centaura: centaura::State,
    pub centaura_readings: Vec<Reading>,
    pub centaura_closes: Vec<CloseRecord>,
    pub centaura_genesis: (i128, i128),
}

pub const CENTAURA_UNIT: i128 = 1_000_000;
pub fn centaura_acct(k: &Key) -> String {
    hex::encode(k)
}

impl App {
    pub fn genesis(cfg: &Config, world: u8) -> App {
        let mut balances = BTreeMap::new();
        for i in 0..cfg.genesis_users {
            balances.insert(user_key(world as usize, i).verifying_key().to_bytes(), cfg.genesis_balance);
        }
        App {
            world,
            nworlds: cfg.worlds.len() as u8,
            started: false,
            epoch: 0,
            balances,
            seen: BTreeSet::new(),
            burned_cur: 0,
            outgoing_cur: vec![],
            reports: BTreeMap::new(),
            report_hashes: BTreeMap::new(),
            nullifiers: BTreeMap::new(),
            outgoing_all: BTreeMap::new(),
            issued: BTreeMap::new(),
            fees_total: 0,
            issued_total: 0,
            minted_total: 0,
            burned_out_total: 0,
            rejected_reports: 0,
            duplicate_reports: 0,
            conflicting_reports: 0,
            centaura: Self::centaura_genesis(cfg, world),
            centaura_readings: vec![],
            centaura_closes: vec![],
            centaura_genesis: (0, 0),
        }
        .with_centaura_supplies()
    }

    /// Centaura at genesis: every user holds 10,000 B and 100 S; the market maker holds
    /// 10,000,000 B and 1,000,000 S. S opens at 10 B.
    fn centaura_genesis(cfg: &Config, world: u8) -> centaura::State {
        let mut b = BTreeMap::new();
        let mut s = BTreeMap::new();
        for i in 0..cfg.genesis_users {
            let k = centaura_acct(&user_key(world as usize, i).verifying_key().to_bytes());
            b.insert(k.clone(), 10_000 * CENTAURA_UNIT);
            s.insert(k, 100 * CENTAURA_UNIT);
        }
        let mm = centaura_acct(&market_maker(world as usize).verifying_key().to_bytes());
        b.insert(mm.clone(), 10_000_000 * CENTAURA_UNIT);
        s.insert(mm, 1_000_000 * CENTAURA_UNIT);
        centaura::State::genesis(centaura::Params::default(), b, s, Some(Rat::from_integer(BigInt::from(10))))
    }

    fn with_centaura_supplies(mut self) -> Self {
        self.centaura_genesis = (self.centaura.supply_b(), self.centaura.supply_s());
        self
    }

    /// Closes one Centaura epoch with the readings collected during it.
    fn centaura_close(&mut self, readings: Vec<Reading>) {
        let snap = self.centaura.clone();
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.centaura.close_epoch_anchored(&readings))) {
            Ok(rec) => self.centaura_closes.push(rec),
            Err(_) => self.centaura = snap, // same on every node: the close is skipped, nothing halts
        }
    }

    fn apply_centaura(&mut self, from: &Key, op: &CentauraOp) {
        let me = centaura_acct(from);
        let r = |n: u64, d: u64| Rat::new(BigInt::from(n), BigInt::from(d.max(1)));
        let _ = match op {
            CentauraOp::Transfer { to, amount } => self.centaura.transfer(&me, &centaura_acct(to), *amount as i128),
            CentauraOp::Exit { amount } => self.centaura.request_exit(&me, *amount as i128),
            CentauraOp::CancelExit => self.centaura.cancel_exit(&me),
            CentauraOp::Entry { amount } => self.centaura.request_entry(&me, *amount as i128),
            CentauraOp::CancelEntry => {
                self.centaura.cancel_entry(&me);
                Ok(())
            }
            CentauraOp::BuyS { q, num, den } => self.centaura.order_buy_s(&me, *q as i128, r(*num, *den)),
            CentauraOp::SellS { s, num, den } => self.centaura.order_sell_s(&me, *s as i128, r(*num, *den)),
            CentauraOp::Reading { chain, issuer, num, den } => {
                // the "proof": signed by that market's own key, for a known chain and issuer
                let known = CENTAURA_CHAINS.contains(&chain.as_str()) && CENTAURA_ISSUERS.contains(&issuer.as_str());
                let proof_ok = known && *from == market_key(chain, issuer).verifying_key().to_bytes();
                self.centaura_readings.push(Reading {
                    chain: chain.clone(),
                    issuer: issuer.clone(),
                    num: *num as i128,
                    den: (*den).max(1) as i128,
                    proof_ok,
                });
                Ok(())
            }
        };
    }

    pub fn state_hash(&self) -> Hash {
        hash_of(self)
    }

    fn credit(&mut self, k: Key, amount: u64) {
        *self.balances.entry(k).or_insert(0) += amount;
    }

    /// Executes a block's contents at block time `time`. Invalid transactions are skipped.
    /// Returns the epoch reports this block closes.
    pub fn execute(&mut self, cfg: &Config, time: u64, txs: &[Tx]) -> Vec<EpochReport> {
        let e_now = cfg.epoch_of(time);
        let mut closed = vec![];
        if !self.started {
            self.started = true;
            self.epoch = e_now;
            self.open_epoch(cfg, e_now);
        } else if e_now > self.epoch {
            // close the current epoch, and any the chain was silent through
            for e in self.epoch..e_now {
                let rep = EpochReport {
                    world: self.world,
                    epoch: e,
                    burned: if e == self.epoch { self.burned_cur } else { 0 },
                    close_time: time,
                    outgoing: if e == self.epoch { std::mem::take(&mut self.outgoing_cur) } else { vec![] },
                };
                self.record(cfg, &rep);
                closed.push(rep);
            }
            self.burned_cur = 0;
            // Centaura closes with Proxima's epochs; epochs the chain was silent through close
            // with no readings, which is safe mode: nothing is minted.
            let readings = std::mem::take(&mut self.centaura_readings);
            self.centaura_close(readings);
            for _ in self.epoch + 1..e_now {
                self.centaura_close(vec![]);
            }
            for e in self.epoch + 1..=e_now {
                self.open_epoch(cfg, e);
            }
            self.epoch = e_now;
        }
        for tx in txs {
            self.apply(cfg, tx);
        }
        self.settle(cfg, time);
        closed
    }

    fn open_epoch(&mut self, cfg: &Config, e: u64) {
        // the floor is paid at once; the activity share waits for the reports of epoch e - 2
        let floor = cfg.global_reward(e) / 5 / self.nworlds as u64;
        self.credit(treasury(self.world), floor);
        self.issued_total += floor;
        self.issued.insert(e, Issue { floor, activity: None, settled_at: None });
    }

    fn record(&mut self, cfg: &Config, r: &EpochReport) {
        let on_time = r.close_time <= (r.epoch + 1) * cfg.epoch_ms + cfg.grace_ms;
        self.reports.insert((r.world, r.epoch), Recorded { burned: r.burned, on_time, close_time: r.close_time });
        self.report_hashes.insert((r.world, r.epoch), hash_of(r));
    }

    fn apply(&mut self, cfg: &Config, tx: &Tx) {
        let id = tx.id();
        if self.seen.contains(&id) || !tx.sig_ok() {
            return;
        }
        match &tx.body {
            TxBody::Transfer { to, amount } => {
                let bal = self.balances.get(&tx.from).copied().unwrap_or(0);
                let Some(need) = amount.checked_add(cfg.fee) else { return };
                if bal < need {
                    return;
                }
                self.balances.insert(tx.from, bal - need);
                self.credit(*to, *amount);
                self.burned_cur += cfg.fee;
                self.fees_total += cfg.fee;
            }
            TxBody::BurnOut { dest, to, amount } => {
                let bal = self.balances.get(&tx.from).copied().unwrap_or(0);
                let Some(need) = amount.checked_add(cfg.fee) else { return };
                if bal < need || *dest == self.world || *dest >= self.nworlds {
                    return;
                }
                self.balances.insert(tx.from, bal - need);
                self.burned_cur += cfg.fee;
                self.fees_total += cfg.fee;
                self.burned_out_total += amount;
                self.outgoing_all.insert(id, *amount);
                self.outgoing_cur.push(Outgoing { id, dest: *dest, to: *to, amount: *amount });
            }
            TxBody::Centaura(op) => {
                // Backstop (red-team code review 1): inputs are validated before any
                // arithmetic, but should a Centaura op ever panic, every node restores the
                // same snapshot and skips the tx instead of halting the chain.
                let snap = self.centaura.clone();
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.apply_centaura(&tx.from, op)));
                if r.is_err() {
                    self.centaura = snap;
                }
            }
            TxBody::Report(p) => {
                if !self.light_client_ok(cfg, p) {
                    self.rejected_reports += 1;
                    return;
                }
                for r in &p.reports {
                    let key = (r.world, r.epoch);
                    if let Some(h) = self.report_hashes.get(&key) {
                        if *h == hash_of(r) {
                            self.duplicate_reports += 1;
                        } else {
                            self.conflicting_reports += 1; // two finalized reports for one epoch: a fork
                        }
                        continue;
                    }
                    self.record(cfg, r);
                    for o in &r.outgoing {
                        if o.dest == self.world && !self.nullifiers.contains_key(&o.id) {
                            self.nullifiers.insert(o.id, o.amount);
                            self.credit(o.to, o.amount);
                            self.minted_total += o.amount;
                        }
                    }
                }
            }
        }
        self.seen.insert(id);
    }

    /// Light client: the header is signed by more than two thirds of the source world's validators,
    /// and the reports are the ones the header commits to.
    fn light_client_ok(&self, cfg: &Config, p: &ReportPacket) -> bool {
        let src = p.src as usize;
        if p.src == self.world || src >= cfg.worlds.len() || p.header.world != p.src {
            return false;
        }
        let n = cfg.worlds[src].validators.len();
        let msg = vote_msg(VoteKind::Precommit, p.src, p.header.height, p.round, Some(hash_of(&p.header)));
        let mut signers = BTreeSet::new();
        for (v, sig) in &p.cert {
            if (*v as usize) < n && verify(&cfg.pubkey(src, *v as usize), &msg, sig) {
                signers.insert(*v);
            }
        }
        if 3 * signers.len() <= 2 * n {
            return false;
        }
        if p.reports.is_empty() || hash_of(&p.reports) != p.header.reports_hash {
            return false;
        }
        p.reports.iter().all(|r| r.world == p.src && r.close_time == p.header.time)
    }

    /// Pays every held activity share whose data is now complete.
    fn settle(&mut self, cfg: &Config, time: u64) {
        let held: Vec<u64> = self.issued.iter().filter(|(_, i)| i.activity.is_none()).map(|(e, _)| *e).collect();
        for e in held {
            let pool = cfg.global_reward(e) - cfg.global_reward(e) / 5;
            let share = if e < 2 {
                Some(pool / self.nworlds as u64)
            } else {
                let d = e - 2;
                let mut burns = vec![];
                for w in 0..self.nworlds {
                    match self.reports.get(&(w, d)) {
                        Some(r) => burns.push(if r.on_time { r.burned } else { 0 }),
                        None => {
                            burns.clear();
                            break;
                        }
                    }
                }
                if burns.len() < self.nworlds as usize {
                    None
                } else {
                    let total: u64 = burns.iter().sum();
                    let b = burns[self.world as usize];
                    Some(if total == 0 { 0 } else { ((pool as u128 * b as u128 / total as u128) as u64).min(b / 2) })
                }
            };
            if let Some(a) = share {
                self.credit(treasury(self.world), a);
                self.issued_total += a;
                let i = self.issued.get_mut(&e).unwrap();
                i.activity = Some(a);
                i.settled_at = Some(time);
            }
        }
    }
}
