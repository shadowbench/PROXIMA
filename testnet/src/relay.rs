//! An untrusted relay: it follows every world's finalized blocks and carries their epoch reports to
//! the other worlds after a light delay. A control file can black out links and make the relay
//! attack (forged, tampered and replayed reports). The receiving light clients must catch all of it.

use crate::net;
use crate::types::*;
use rand::{Rng, RngCore};
use std::collections::{BTreeSet, VecDeque};
use std::io::Write;
use std::net::TcpStream;
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};

#[derive(serde::Deserialize, Default)]
struct Control {
    #[serde(default)]
    blocked: Vec<(u8, u8)>,
    #[serde(default)]
    attacks: Vec<String>,
}

fn delay_ms(a: u8, b: u8) -> u64 {
    // one-way light time, scaled like the epochs (30 days -> epoch_ms); tiny next to an epoch,
    // so the relay adds a fixed network latency on top
    let (lo, hi) = if a.min(b) == 0 && a.max(b) == 1 { (0, 0) } else { (0, 1) };
    50 + 200 * (lo + hi)
}

pub fn run(cfg_path: &str, control_path: &str, log_path: &str) {
    let cfg = Config::load(cfg_path);
    let nw = cfg.worlds.len();
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open(log_path).unwrap();
    let (ctx, crx) = channel::<(u8, Block, u32, Vec<(u8, Vec<u8>)>)>();
    for w in 0..nw {
        follow(cfg.clone(), w, ctx.clone());
    }
    let senders: Vec<Vec<Sender<Msg>>> = cfg.worlds.iter().map(|wc| wc.addrs.iter().map(|a| net::peer(a.clone())).collect()).collect();
    let deliver = |dst: usize, tx: &Tx| {
        for s in &senders[dst] {
            let _ = s.send(Msg::Tx { tx: tx.clone(), gossip: false });
        }
    };
    let mut queue: VecDeque<(Instant, u8, u8, ReportPacket)> = VecDeque::new();
    let mut seen_heights: Vec<BTreeSet<u64>> = vec![BTreeSet::new(); nw];
    let mut history: Vec<ReportPacket> = vec![];
    let mut done_attacks: BTreeSet<String> = BTreeSet::new();
    let mut rng = rand::thread_rng();
    loop {
        while let Ok((w, b, round, cert)) = crx.try_recv() {
            if !seen_heights[w as usize].insert(b.header.height) || b.reports.is_empty() {
                continue;
            }
            let p = ReportPacket { src: w, header: b.header.clone(), round, cert, reports: b.reports.clone() };
            for d in 0..nw as u8 {
                if d != w {
                    queue.push_back((Instant::now() + Duration::from_millis(delay_ms(w, d)), w, d, p.clone()));
                }
            }
            history.push(p);
        }
        let ctl: Control = std::fs::read_to_string(control_path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let blocked: BTreeSet<(u8, u8)> = ctl.blocked.iter().copied().collect();
        let mut keep = VecDeque::new();
        while let Some((t, s, d, p)) = queue.pop_front() {
            if Instant::now() >= t && !blocked.contains(&(s, d)) {
                deliver(d as usize, &Tx::report(p));
            } else {
                keep.push_back((t, s, d, p)); // held during a blackout, retransmitted after
            }
        }
        queue = keep;
        for a in ctl.attacks {
            if !done_attacks.insert(a.clone()) {
                continue;
            }
            let msg = match a.as_str() {
                "forge" => {
                    // a report from Mars that no Mars validator signed, claiming huge burns
                    let mut fake_keys: Vec<_> = (0..4).map(|_| { let mut s = [0u8; 32]; rng.fill_bytes(&mut s); ed25519_dalek::SigningKey::from_bytes(&s) }).collect();
                    let last = history.iter().rev().find(|p| p.src == 2).cloned();
                    if let Some(mut p) = last {
                        for r in p.reports.iter_mut() {
                            r.burned *= 1000;
                            r.epoch += 1;
                        }
                        p.header.reports_hash = hash_of(&p.reports);
                        let m = vote_msg(VoteKind::Precommit, 2, p.header.height, p.round, Some(hash_of(&p.header)));
                        p.cert = fake_keys.iter_mut().enumerate().map(|(i, k)| (i as u8, sign(k, &m))).collect();
                        deliver(0, &Tx::report(p.clone()));
                        deliver(1, &Tx::report(p));
                        "forge: sent a Mars report signed by 4 unknown keys, burns x1000, to Earth and the Moon".to_string()
                    } else {
                        "forge: no Mars report yet".to_string()
                    }
                }
                "tamper" => {
                    // a real, correctly signed Mars header, with the report body changed: more burns
                    // and an invented transfer to the attacker
                    if let Some(mut p) = history.iter().rev().find(|p| p.src == 2).cloned() {
                        p.reports[0].burned += 1_000_000 * KEPLER;
                        p.reports[0].outgoing.push(Outgoing { id: [7; 32], dest: 0, to: [9; 32], amount: 1_000_000 * KEPLER });
                        deliver(0, &Tx::report(p.clone()));
                        deliver(1, &Tx::report(p));
                        "tamper: sent a real Mars header with altered burns and an invented 1,000,000 PXA transfer".to_string()
                    } else {
                        "tamper: no Mars report yet".to_string()
                    }
                }
                "replay" => {
                    // every earlier report that carried transfers, sent again as new transactions
                    let mut n = 0;
                    for p in history.iter().filter(|p| p.reports.iter().any(|r| !r.outgoing.is_empty())) {
                        for d in 0..nw as u8 {
                            if d != p.src {
                                let mut tx = Tx::report(p.clone());
                                tx.salt = rng.gen_range(1..u64::MAX);
                                deliver(d as usize, &tx);
                            }
                        }
                        n += 1;
                    }
                    format!("replay: resent {n} reports that carried transfers, as fresh transactions")
                }
                other => format!("unknown attack {other}"),
            };
            writeln!(log, "{msg}").ok();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Follows one world's committed blocks, moving to another validator if one stops answering.
fn follow(cfg: Config, w: usize, out: Sender<(u8, Block, u32, Vec<(u8, Vec<u8>)>)>) {
    std::thread::spawn(move || {
        let addrs = cfg.worlds[w].addrs.clone();
        let mut i = 0;
        loop {
            if let Ok(mut s) = TcpStream::connect_timeout(&addrs[i % addrs.len()].parse().unwrap(), Duration::from_millis(300)) {
                s.set_read_timeout(Some(Duration::from_secs(3))).ok();
                if net::write_msg(&mut s, &Msg::Subscribe).is_ok() {
                    while let Ok(m) = net::read_msg(&mut s) {
                        if let Msg::Commit { block, round, cert } = m {
                            if out.send((w as u8, block, round, cert)).is_err() {
                                return;
                            }
                        }
                    }
                }
            }
            i += 1;
            std::thread::sleep(Duration::from_millis(200));
        }
    });
}
