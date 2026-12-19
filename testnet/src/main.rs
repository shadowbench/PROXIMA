//! Proxima testnet v0: three worlds, each a BFT chain of four validators, linked by an untrusted
//! relay. No monetary value: every key is derived from a public seed.
//!
//!   proxima-testnet init <config.json>
//!   proxima-testnet node <config.json> <world> <validator> <genesis_unix_ms> <dir>
//!   proxima-testnet relay <config.json> <control.json> <log>
//!   proxima-testnet load <config.json> <control.json> <tx_per_second_per_world>

mod app;
mod net;
mod node;
mod relay;
mod types;

use rand::Rng;
use std::time::Duration;
use types::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("init") => init(&a[2]),
        Some("node") => node::Node::run(&a[2], a[3].parse().unwrap(), a[4].parse().unwrap(), a[5].parse().unwrap(), &a[6]),
        Some("relay") => relay::run(&a[2], &a[3], &a[4]),
        Some("load") => load(&a[2], &a[3], a[4].parse().unwrap()),
        _ => eprintln!("usage: init | node | relay | load"),
    }
}

fn init(path: &str) {
    let names = ["earth", "moon", "mars"];
    let worlds = names
        .iter()
        .enumerate()
        .map(|(w, n)| WorldCfg {
            name: n.to_string(),
            validators: (0..4)
                .map(|i| hex::encode(key_from_seed(&format!("proxima-testnet-validator|{w}|{i}|secret")).verifying_key().to_bytes()))
                .collect(),
            addrs: (0..4).map(|i| format!("127.0.0.1:{}", 27000 + 10 * w + i)).collect(),
        })
        .collect();
    let cfg = Config {
        epoch_ms: 4000,
        grace_ms: 1000,
        halving_epochs: 8,
        block_ms: 250,
        r0_total: 120 * KEPLER, // small on purpose, so the pro-rata share of the pool binds as well as the cap
        tail_total: 120 * KEPLER / 16,
        fee: KEPLER / 2,
        genesis_users: 50,
        genesis_balance: 10_000 * KEPLER,
        worlds,
    };
    std::fs::write(path, serde_json::to_string_pretty(&cfg).unwrap()).unwrap();
}

#[derive(serde::Deserialize, Default)]
struct LoadCtl {
    #[serde(default)]
    load_paused: Vec<u8>,
    #[serde(default)]
    centaura_run: bool, // a bank run on Centaura: users rush to exit
}

const BU: u64 = 1_000_000; // one Centaura unit in micro-units

/// Centaura activity for one world: users pay, trade S and sometimes exit; the market maker
/// quotes S around 10 B; every market posts its reading of B against its dollar token.
fn centaura_load(cfg: &Config, w: usize, tick: u64, run: bool, rng: &mut impl Rng) -> Vec<Tx> {
    let mut out = vec![];
    let user = |i: usize| user_key(w, i);
    for _ in 0..4 {
        let i = rng.gen_range(0..cfg.genesis_users);
        let r: f64 = rng.gen();
        let op = if r < 0.6 {
            let j = rng.gen_range(0..cfg.genesis_users);
            CentauraOp::Transfer { to: user(j).verifying_key().to_bytes(), amount: rng.gen_range(1..50) * BU }
        } else if r < 0.7 {
            CentauraOp::Exit { amount: rng.gen_range(1..100) * BU }
        } else if r < 0.75 {
            CentauraOp::Entry { amount: rng.gen_range(1..5) * BU }
        } else if r < 0.875 {
            CentauraOp::BuyS { q: rng.gen_range(1..5) * BU, num: rng.gen_range(95..=101), den: 10 }
        } else {
            CentauraOp::SellS { s: rng.gen_range(1..5) * BU, num: rng.gen_range(99..=105), den: 10 }
        };
        out.push(Tx::signed(&user(i), TxBody::Centaura(op), rng.gen()));
    }
    if run {
        // a bank run: a fifth of users try to leave with 80% of their B, all at once
        for _ in 0..5 {
            let i = rng.gen_range(0..cfg.genesis_users / 5);
            out.push(Tx::signed(&user(i), TxBody::Centaura(CentauraOp::Exit { amount: 8_000 * BU }), rng.gen()));
        }
    }
    if tick % 10 == 0 {
        let mm = market_maker(w);
        // the heartbeat trade at 10 B is 3,000 S (0.3% of S supply): above v0.9's counted-trade floor
        for (q, num, kind) in [(20_000, 99, 0), (20_000, 101, 1), (3_000, 100, 0), (3_000, 100, 1)] {
            let op = if kind == 0 {
                CentauraOp::BuyS { q: q * BU, num, den: 10 }
            } else {
                CentauraOp::SellS { s: q * BU, num, den: 10 }
            };
            out.push(Tx::signed(&mm, TxBody::Centaura(op), rng.gen()));
        }
        for c in CENTAURA_CHAINS {
            for i in CENTAURA_ISSUERS {
                // honest markets read B at 1.000 +- 0.3%; one market is compromised and lies
                let num = if c == "tron" && i == "USDT" { 500 } else { rng.gen_range(997..=1003) };
                let op = CentauraOp::Reading { chain: c.into(), issuer: i.into(), num, den: 1000 };
                out.push(Tx::signed(&market_key(c, i), TxBody::Centaura(op), rng.gen()));
            }
        }
        // an impostor posts readings for a market it does not control: the proof fails
        let evil = key_from_seed("proxima-testnet-impostor");
        let op = CentauraOp::Reading { chain: "ethereum".into(), issuer: "USDC".into(), num: 1, den: 100 };
        out.push(Tx::signed(&evil, TxBody::Centaura(op), rng.gen()));
    }
    out
}

fn load(cfg_path: &str, control: &str, rate: u64) {
    let cfg = Config::load(cfg_path);
    let nw = cfg.worlds.len();
    let senders: Vec<Vec<_>> = cfg.worlds.iter().map(|wc| wc.addrs.iter().map(|a| net::peer(a.clone())).collect()).collect();
    let keys: Vec<Vec<_>> = (0..nw).map(|w| (0..cfg.genesis_users).map(|i| user_key(w, i)).collect()).collect();
    let mut rng = rand::thread_rng();
    let mut k = 0usize;
    let mut tick = 0u64;
    loop {
        tick += 1;
        let ctl: LoadCtl = std::fs::read_to_string(control).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        for w in 0..nw {
            if ctl.load_paused.contains(&(w as u8)) {
                continue;
            }
            for _ in 0..(rate / 10).max(1) {
                let from = &keys[w][rng.gen_range(0..cfg.genesis_users)];
                let amount = rng.gen_range(1..20) * KEPLER;
                let body = if rng.gen_bool(0.05) {
                    let mut dest = rng.gen_range(0..nw);
                    if dest == w {
                        dest = (dest + 1) % nw;
                    }
                    let to = keys[dest][rng.gen_range(0..cfg.genesis_users)].verifying_key().to_bytes();
                    TxBody::BurnOut { dest: dest as u8, to, amount }
                } else {
                    let to = keys[w][rng.gen_range(0..cfg.genesis_users)].verifying_key().to_bytes();
                    TxBody::Transfer { to, amount }
                };
                let tx = Tx::signed(from, body, rng.gen());
                k += 1;
                let _ = senders[w][k % senders[w].len()].send(Msg::Tx { tx, gossip: true });
            }
            for tx in centaura_load(&cfg, w, tick, ctl.centaura_run, &mut rng) {
                k += 1;
                let _ = senders[w][k % senders[w].len()].send(Msg::Tx { tx, gossip: true });
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
