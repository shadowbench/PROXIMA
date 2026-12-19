//! One validator of one world: Tendermint-style BFT consensus (propose, prevote, precommit, with
//! locking and round changes) over the world's ledger. Four validators tolerate one fault.

use crate::app::App;
use crate::net::{self, Inbound};
use crate::types::*;
use ed25519_dalek::SigningKey;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::net::TcpStream;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Step {
    Propose,
    Prevote,
    Precommit,
}

pub struct Node {
    cfg: Config,
    world: u8,
    me: u8,
    n: usize,
    key: SigningKey,
    genesis_unix_ms: u64,
    peers: Vec<Option<Sender<Msg>>>,
    subscribers: Vec<TcpStream>,
    // chain
    app: App,
    blocks: Vec<(Block, u32, Vec<(u8, Vec<u8>)>)>,
    pending_commits: BTreeMap<u64, (Block, u32, Vec<(u8, Vec<u8>)>)>,
    mempool: Vec<Tx>,
    mempool_ids: HashSet<Hash>,
    // consensus
    height: u64,
    round: u32,
    step: Step,
    locked: Option<(u32, Block)>,
    valid: Option<(u32, Block)>,
    proposals: HashMap<(u64, u32), (Block, i64)>,
    votes: HashMap<(u64, u32, VoteKind), BTreeMap<u8, (Option<Hash>, Vec<u8>)>>,
    validity: HashMap<Hash, bool>,
    timeout: Option<(Instant, Step, u64, u32)>,
    next_height_at: Instant,
    prevote_timer_set: bool,
    precommit_timer_set: bool,
    sent: HashSet<(u64, u32, VoteKind)>,
    log: std::fs::File,
    dir: String,
    sync_tx: Option<Sender<Inbound>>,
    last_sync: Instant,
}

fn now_unix_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64
}

impl Node {
    pub fn run(cfg_path: &str, world: u8, me: u8, genesis_unix_ms: u64, dir: &str) {
        let cfg = Config::load(cfg_path);
        let key = key_from_seed(&format!("proxima-testnet-validator|{}|{}|secret", world, me));
        assert_eq!(key.verifying_key().to_bytes(), cfg.pubkey(world as usize, me as usize), "key mismatch");
        let wc = cfg.worlds[world as usize].clone();
        let n = wc.validators.len();
        let (itx, irx): (Sender<Inbound>, Receiver<Inbound>) = channel();
        let sync_tx = itx.clone();
        net::listen(&wc.addrs[me as usize], itx);
        let peers = (0..n).map(|i| if i == me as usize { None } else { Some(net::peer(wc.addrs[i].clone())) }).collect();
        std::fs::create_dir_all(dir).unwrap();
        let log = std::fs::OpenOptions::new().create(true).append(true).open(format!("{dir}/blocks.jsonl")).unwrap();
        let app = App::genesis(&cfg, world);
        let mut node = Node {
            cfg, world, me, n, key, genesis_unix_ms, peers, subscribers: vec![], app, blocks: vec![],
            pending_commits: BTreeMap::new(), mempool: vec![], mempool_ids: HashSet::new(),
            height: 0, round: 0, step: Step::Propose, locked: None, valid: None,
            proposals: HashMap::new(), votes: HashMap::new(), validity: HashMap::new(), timeout: None,
            next_height_at: Instant::now(), prevote_timer_set: false, precommit_timer_set: false,
            sent: HashSet::new(), log, dir: dir.to_string(), sync_tx: None, last_sync: Instant::now(),
        };
        node.sync_tx = Some(sync_tx);
        // ask peers for blocks we may have missed (a restarted node replays the whole chain)
        node.sync(0);
        node.start_round(0);
        node.event_loop(irx);
    }

    /// Fetches committed blocks from every peer on a dedicated connection.
    fn sync(&mut self, from: u64) {
        self.last_sync = Instant::now();
        let addrs = self.cfg.worlds[self.world as usize].addrs.clone();
        for (i, a) in addrs.into_iter().enumerate() {
            if i == self.me as usize {
                continue;
            }
            let inbox = self.sync_tx.clone().unwrap();
            std::thread::spawn(move || {
                let Ok(mut s) = TcpStream::connect_timeout(&a.parse().unwrap(), Duration::from_millis(300)) else { return };
                s.set_read_timeout(Some(Duration::from_secs(5))).ok();
                if net::write_msg(&mut s, &Msg::GetBlocks { from }).is_err() {
                    return;
                }
                while let Ok(m) = net::read_msg(&mut s) {
                    if inbox.send(Inbound::Msg(m, None)).is_err() {
                        return;
                    }
                }
            });
        }
    }

    fn time_ms(&self) -> u64 {
        now_unix_ms().saturating_sub(self.genesis_unix_ms)
    }

    fn f(&self) -> usize {
        (self.n - 1) / 3
    }
    fn quorum(&self) -> usize {
        2 * self.f() + 1
    }
    fn proposer(&self, h: u64, r: u32) -> u8 {
        ((h + r as u64) % self.n as u64) as u8
    }

    fn broadcast(&self, m: Msg) {
        for p in self.peers.iter().flatten() {
            let _ = p.send(m.clone());
        }
    }

    fn event_loop(&mut self, rx: Receiver<Inbound>) {
        loop {
            let wait = match self.timeout {
                Some((t, ..)) => t.saturating_duration_since(Instant::now()),
                None => Duration::from_millis(50),
            }
            .min(Duration::from_millis(50));
            match rx.recv_timeout(wait) {
                Ok(Inbound::Msg(m, back)) => self.on_msg(m, back),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.on_timer();
            self.check_rules();
            // behind: blocks of later heights are waiting, or peers vote on a later height
            let behind = self.pending_commits.keys().next().is_some_and(|h| *h > self.height)
                || self.votes.keys().any(|(h, ..)| *h > self.height + 1);
            if behind && self.last_sync.elapsed() > Duration::from_secs(2) {
                let h = self.height;
                self.sync(h);
            }
        }
    }

    // ------------------------------------------------------------------ messages --

    fn on_msg(&mut self, m: Msg, back: Option<TcpStream>) {
        match m {
            Msg::Tx { tx, gossip } => {
                let id = tx.id();
                if self.mempool_ids.insert(id) && tx.sig_ok() {
                    self.mempool.push(tx.clone());
                    if gossip {
                        self.broadcast(Msg::Tx { tx, gossip: false });
                    }
                }
            }
            Msg::Proposal { height, round, valid_round, block, sig } => {
                if height < self.height || self.proposals.contains_key(&(height, round)) {
                    return;
                }
                let proposer = self.proposer(height, round);
                let msg = bincode::serialize(&(height, round, valid_round, hash_of(&block.header))).unwrap();
                if block.header.proposer != proposer || !verify(&self.cfg.pubkey(self.world as usize, proposer as usize), &msg, &sig) {
                    return;
                }
                self.proposals.insert((height, round), (block, valid_round));
            }
            Msg::Vote(v) => {
                if v.height < self.height || v.validator as usize >= self.n {
                    return;
                }
                let msg = vote_msg(v.kind, self.world, v.height, v.round, v.hash);
                if !verify(&self.cfg.pubkey(self.world as usize, v.validator as usize), &msg, &v.sig) {
                    return;
                }
                self.votes.entry((v.height, v.round, v.kind)).or_default().entry(v.validator).or_insert((v.hash, v.sig));
            }
            Msg::Commit { block, round, cert } => {
                let h = block.header.height;
                if h >= self.height && self.cert_ok(&block, round, &cert) {
                    self.pending_commits.insert(h, (block, round, cert));
                    self.apply_pending_commits();
                }
            }
            Msg::GetBlocks { from } => {
                if let Some(mut s) = back {
                    for (b, r, c) in self.blocks.iter().skip(from as usize) {
                        if net::write_msg(&mut s, &Msg::Commit { block: b.clone(), round: *r, cert: c.clone() }).is_err() {
                            break;
                        }
                    }
                }
            }
            Msg::Subscribe => {
                if let Some(mut s) = back {
                    for (b, r, c) in self.blocks.iter() {
                        let _ = net::write_msg(&mut s, &Msg::Commit { block: b.clone(), round: *r, cert: c.clone() });
                    }
                    self.subscribers.push(s);
                }
            }
        }
    }

    fn cert_ok(&self, block: &Block, round: u32, cert: &[(u8, Vec<u8>)]) -> bool {
        let msg = vote_msg(VoteKind::Precommit, self.world, block.header.height, round, Some(hash_of(&block.header)));
        let signers: HashSet<u8> = cert
            .iter()
            .filter(|(v, s)| (*v as usize) < self.n && verify(&self.cfg.pubkey(self.world as usize, *v as usize), &msg, s))
            .map(|(v, _)| *v)
            .collect();
        signers.len() >= self.quorum()
    }

    // -------------------------------------------------------------- consensus rules --

    fn start_round(&mut self, r: u32) {
        self.round = r;
        self.step = Step::Propose;
        self.prevote_timer_set = false;
        self.precommit_timer_set = false;
        let dur = Duration::from_millis(600 + 300 * r as u64);
        self.timeout = Some((Instant::now() + dur, Step::Propose, self.height, r));
    }

    fn try_propose(&mut self) {
        if self.step != Step::Propose || self.proposer(self.height, self.round) != self.me {
            return;
        }
        if self.proposals.contains_key(&(self.height, self.round)) || Instant::now() < self.next_height_at {
            return;
        }
        let (block, vr) = match &self.valid {
            Some((vr, b)) => (b.clone(), *vr as i64),
            None => (self.build_block(), -1),
        };
        let msg = bincode::serialize(&(self.height, self.round, vr, hash_of(&block.header))).unwrap();
        let sig = sign(&self.key, &msg);
        let m = Msg::Proposal { height: self.height, round: self.round, valid_round: vr, block: block.clone(), sig };
        self.broadcast(m);
        self.proposals.insert((self.height, self.round), (block, vr));
    }

    fn build_block(&mut self) -> Block {
        let prev = self.blocks.last().map(|(b, ..)| hash_of(&b.header)).unwrap_or([0; 32]);
        let last_t = self.blocks.last().map(|(b, ..)| b.header.time).unwrap_or(0);
        let time = self.time_ms().max(last_t + 1);
        let mut app = self.app.clone();
        let mut txs = vec![];
        for tx in self.mempool.iter() {
            if txs.len() >= 400 {
                break;
            }
            if !app.seen.contains(&tx.id()) {
                txs.push(tx.clone());
            }
        }
        let reports = app.execute(&self.cfg, time, &txs);
        let header = Header {
            world: self.world,
            height: self.height,
            time,
            prev,
            proposer: self.me,
            txs_hash: hash_of(&txs),
            reports_hash: if reports.is_empty() { [0; 32] } else { hash_of(&reports) },
            state_hash: app.state_hash(),
        };
        Block { header, txs, reports }
    }

    /// Re-executes a proposed block and checks every field of its header.
    fn block_valid(&mut self, b: &Block) -> bool {
        let id = hash_of(&b.header);
        if let Some(v) = self.validity.get(&id) {
            return *v;
        }
        let prev = self.blocks.last().map(|(b, ..)| hash_of(&b.header)).unwrap_or([0; 32]);
        let last_t = self.blocks.last().map(|(b, ..)| b.header.time).unwrap_or(0);
        let h = &b.header;
        let mut ok = h.world == self.world
            && h.height == self.height
            && h.prev == prev
            && h.time > last_t
            && h.time <= self.time_ms() + 1500
            && h.txs_hash == hash_of(&b.txs);
        if ok {
            let mut app = self.app.clone();
            let reports = app.execute(&self.cfg, h.time, &b.txs);
            let rh = if reports.is_empty() { [0; 32] } else { hash_of(&reports) };
            ok = reports == b.reports && rh == h.reports_hash && app.state_hash() == h.state_hash;
        }
        self.validity.insert(id, ok);
        ok
    }

    fn count(&self, h: u64, r: u32, k: VoteKind, val: Option<Option<Hash>>) -> usize {
        self.votes.get(&(h, r, k)).map(|m| m.values().filter(|(x, _)| val.is_none_or(|v| *x == v)).count()).unwrap_or(0)
    }

    fn vote(&mut self, kind: VoteKind, hash: Option<Hash>) {
        let k = (self.height, self.round, kind);
        if !self.sent.insert(k) {
            return;
        }
        let sig = sign(&self.key, &vote_msg(kind, self.world, self.height, self.round, hash));
        let v = Vote { kind, height: self.height, round: self.round, hash, validator: self.me, sig };
        self.votes.entry(k).or_default().insert(self.me, (hash, v.sig.clone()));
        self.broadcast(Msg::Vote(v));
    }

    fn check_rules(&mut self) {
        for _ in 0..8 {
            let (h, r) = (self.height, self.round);
            self.try_propose();
            let q = self.quorum();
            // proposal, first look
            if self.step == Step::Propose {
                if let Some((b, vr)) = self.proposals.get(&(h, r)).cloned() {
                    let id = hash_of(&b.header);
                    let valid = self.block_valid(&b);
                    if vr < 0 {
                        let ok = valid && self.locked.as_ref().is_none_or(|(_, lb)| hash_of(&lb.header) == id);
                        self.vote(VoteKind::Prevote, if ok { Some(id) } else { None });
                        self.step = Step::Prevote;
                    } else if (vr as u32) < r && self.count(h, vr as u32, VoteKind::Prevote, Some(Some(id))) >= q {
                        let ok = valid && self.locked.as_ref().is_none_or(|(lr, lb)| *lr as i64 <= vr || hash_of(&lb.header) == id);
                        self.vote(VoteKind::Prevote, if ok { Some(id) } else { None });
                        self.step = Step::Prevote;
                    }
                }
            }
            // a quorum of prevotes for the proposal: lock and precommit
            if self.step >= Step::Prevote {
                if let Some((b, _)) = self.proposals.get(&(h, r)).cloned() {
                    let id = hash_of(&b.header);
                    if self.count(h, r, VoteKind::Prevote, Some(Some(id))) >= q && self.block_valid(&b) {
                        if self.step == Step::Prevote {
                            self.locked = Some((r, b.clone()));
                            self.vote(VoteKind::Precommit, Some(id));
                            self.step = Step::Precommit;
                        }
                        self.valid = Some((r, b));
                    }
                }
            }
            if self.step == Step::Prevote {
                if self.count(h, r, VoteKind::Prevote, Some(None)) >= q {
                    self.vote(VoteKind::Precommit, None);
                    self.step = Step::Precommit;
                } else if !self.prevote_timer_set && self.count(h, r, VoteKind::Prevote, None) >= q {
                    self.prevote_timer_set = true;
                    self.timeout = Some((Instant::now() + Duration::from_millis(400), Step::Prevote, h, r));
                }
            }
            if !self.precommit_timer_set && self.count(h, r, VoteKind::Precommit, None) >= q {
                self.precommit_timer_set = true;
                self.timeout = Some((Instant::now() + Duration::from_millis(400), Step::Precommit, h, r));
            }
            // a quorum of precommits for a block, in any round: commit
            let rounds: Vec<u32> = self.proposals.keys().filter(|(ph, _)| *ph == h).map(|(_, pr)| *pr).collect();
            for pr in rounds {
                let (b, _) = self.proposals[&(h, pr)].clone();
                let id = hash_of(&b.header);
                if self.count(h, pr, VoteKind::Precommit, Some(Some(id))) >= q && self.block_valid(&b) {
                    let cert: Vec<(u8, Vec<u8>)> = self.votes[&(h, pr, VoteKind::Precommit)]
                        .iter()
                        .filter(|(_, (x, _))| *x == Some(id))
                        .map(|(v, (_, s))| (*v, s.clone()))
                        .collect();
                    self.commit(b, pr, cert);
                    break;
                }
            }
            // f + 1 messages from a later round: skip ahead
            let later: Option<u32> = self
                .votes
                .iter()
                .filter(|((vh, vr, _), m)| *vh == self.height && *vr > self.round && m.len() > self.f())
                .map(|((_, vr, _), _)| *vr)
                .max();
            if let Some(lr) = later {
                self.start_round(lr);
            }
            if (h, r) == (self.height, self.round) {
                break;
            }
        }
    }

    fn on_timer(&mut self) {
        let Some((t, step, h, r)) = self.timeout else { return };
        if Instant::now() < t || h != self.height || r != self.round {
            return;
        }
        self.timeout = None;
        match step {
            Step::Propose if self.step == Step::Propose => {
                self.vote(VoteKind::Prevote, None);
                self.step = Step::Prevote;
            }
            Step::Prevote if self.step == Step::Prevote => {
                self.vote(VoteKind::Precommit, None);
                self.step = Step::Precommit;
            }
            Step::Precommit => self.start_round(r + 1),
            _ => {}
        }
        if self.timeout.is_none() && self.step != Step::Propose {
            // keep a timer running so a stuck round always moves on
            self.timeout = Some((Instant::now() + Duration::from_millis(800), Step::Precommit, self.height, self.round));
        }
    }

    // ---------------------------------------------------------------------- commit --

    fn commit(&mut self, b: Block, round: u32, cert: Vec<(u8, Vec<u8>)>) {
        let reports = self.app.execute(&self.cfg, b.header.time, &b.txs);
        debug_assert_eq!(reports, b.reports);
        assert_eq!(self.app.state_hash(), b.header.state_hash, "state diverged at height {}", b.header.height);
        let id = hash_of(&b.header);
        writeln!(
            self.log,
            "{{\"h\":{},\"hash\":\"{}\",\"time\":{},\"round\":{},\"proposer\":{},\"txs\":{},\"epoch\":{},\"reports\":{}}}",
            b.header.height, hex::encode(id), b.header.time, round, b.header.proposer, b.txs.len(),
            self.cfg.epoch_of(b.header.time), b.reports.len()
        )
        .ok();
        let m = Msg::Commit { block: b.clone(), round, cert: cert.clone() };
        self.subscribers.retain_mut(|s| net::write_msg(s, &m).is_ok());
        self.broadcast(m);
        let included: HashSet<Hash> = b.txs.iter().map(|t| t.id()).collect();
        self.mempool.retain(|t| !included.contains(&t.id()) && !self.app.seen.contains(&t.id()));
        if self.mempool.len() > 20_000 {
            self.mempool.drain(..self.mempool.len() - 20_000);
        }
        self.blocks.push((b, round, cert));
        self.height += 1;
        self.locked = None;
        self.valid = None;
        let hh = self.height;
        self.proposals.retain(|(h, _), _| *h >= hh);
        self.votes.retain(|(h, _, _), _| *h >= hh);
        self.sent.retain(|(h, _, _)| *h >= hh);
        self.validity.clear();
        self.next_height_at = Instant::now() + Duration::from_millis(self.cfg.block_ms);
        if self.height % 10 == 0 {
            self.dump_state();
        }
        self.start_round(0);
    }

    fn apply_pending_commits(&mut self) {
        while let Some((b, r, c)) = self.pending_commits.remove(&self.height) {
            let prev = self.blocks.last().map(|(b, ..)| hash_of(&b.header)).unwrap_or([0; 32]);
            if b.header.prev != prev {
                continue;
            }
            self.commit(b, r, c);
        }
        let hh = self.height;
        self.pending_commits.retain(|h, _| *h >= hh);
    }

    pub fn dump_state(&self) {
        let a = &self.app;
        let issued: Vec<_> = a.issued.iter().map(|(e, i)| serde_json::json!([e, i.floor, i.activity, i.settled_at])).collect();
        let reports: Vec<_> = a.reports.iter().map(|((w, e), r)| serde_json::json!([w, e, r.burned, r.on_time, r.close_time])).collect();
        let j = serde_json::json!({
            "world": self.world, "validator": self.me, "height": self.height,
            "last_hash": self.blocks.last().map(|(b, ..)| hex::encode(hash_of(&b.header))),
            "time": self.blocks.last().map(|(b, ..)| b.header.time),
            "balances_total": a.balances.values().sum::<u64>(),
            "fees_total": a.fees_total, "issued_total": a.issued_total,
            "minted_total": a.minted_total, "burned_out_total": a.burned_out_total,
            "outgoing_ids": a.outgoing_all.iter().map(|(k, v)| (hex::encode(k), *v)).collect::<BTreeMap<_, _>>(),
            "minted_ids": a.nullifiers.iter().map(|(k, v)| (hex::encode(k), *v)).collect::<BTreeMap<_, _>>(),
            "rejected_reports": a.rejected_reports, "duplicate_reports": a.duplicate_reports,
            "conflicting_reports": a.conflicting_reports,
            "issued": issued, "reports": reports, "epoch": a.epoch,
            "centaura": {
                "genesis_B": a.centaura_genesis.0.to_string(), "genesis_S": a.centaura_genesis.1.to_string(),
                "supply_B": a.centaura.supply_b().to_string(), "supply_S": a.centaura.supply_s().to_string(),
                "last_price": format!("{}/{}", a.centaura.last_price.numer(), a.centaura.last_price.denom()),
                "state_hash": hex::encode(hash_of(&a.centaura)),
                "closes": a.centaura_closes.iter().map(|c| serde_json::json!({
                    "epoch": c.epoch.to_string(), "anchored": c.anchored, "traded": c.auction_traded,
                    "exit_filled_B": c.exit_filled_b.to_string(), "reserve_burned": c.reserve_burned.to_string(),
                    "b_minted": c.b_minted.to_string(), "s_minted": c.s_minted.to_string(),
                    "entry_burned_S": c.entry_burned_s.to_string(), "s_dust_burned": c.s_dust_burned.to_string(),
                    "auction_dust_S": c.auction_dust_s.to_string(), "buyback_S": c.buyback_s.to_string(),
                    "refunded": c.refunded.to_string(), "settled": c.episode_settled,
                })).collect::<Vec<_>>(),
                "exit_queue": a.centaura.exit_q.values().sum::<i128>().to_string(),
            },
        });
        let tmp = format!("{}/state.json.tmp", self.dir);
        std::fs::write(&tmp, j.to_string()).ok();
        std::fs::rename(&tmp, format!("{}/state.json", self.dir)).ok();
    }
}
