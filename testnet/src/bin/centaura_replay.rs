//! Replays a Centaura operation log (JSON lines) and prints the state digest after every epoch
//! close, one JSON line each. Used by the differential test against the Python reference.

use num_bigint::BigInt;
use proxima_testnet::centaura::{anchor::Reading, Params, Rat, State};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{BufRead, Write};

fn i(v: &Value) -> i128 {
    v.as_str().map(|s| s.parse().unwrap()).unwrap_or_else(|| v.as_i64().unwrap() as i128)
}
fn big(v: &Value) -> BigInt {
    v.as_str().map(|s| s.parse().unwrap()).unwrap_or_else(|| BigInt::from(v.as_i64().unwrap()))
}
fn r(n: &Value, d: &Value) -> Rat {
    Rat::new(big(n), big(d))
}
fn rs(x: &Rat) -> String {
    format!("{}/{}", x.numer(), x.denom())
}
fn m(x: &BTreeMap<String, i128>) -> BTreeMap<String, String> {
    x.iter().filter(|(_, v)| **v != 0).map(|(k, v)| (k.clone(), v.to_string())).collect()
}

fn digest(st: &State, rec: &proxima_testnet::centaura::CloseRecord) -> Value {
    let mut vest: Vec<(String, String, String, String)> = st
        .vest
        .iter()
        .map(|v| (v.who.clone(), v.total.to_string(), v.released.to_string(), v.start.to_string()))
        .collect();
    vest.sort();
    json!({
        "epoch": st.epoch.to_string(),
        "supply_B": st.supply_b().to_string(), "supply_S": st.supply_s().to_string(),
        "B": m(&st.b), "S": m(&st.s), "exit_q": m(&st.exit_q), "entry_q": m(&st.entry_q),
        "ep_filled": m(&st.ep_filled), "ep_pool": st.ep_pool.to_string(), "ep_start": st.ep_start.to_string(),
        "reserve": st.reserve.to_string(), "vest": vest,
        "last_price": rs(&st.last_price), "ref": rs(&st.refp), "prices": st.prices.iter().map(rs).collect::<Vec<_>>(),
        "since_trade": st.epochs_since_trade.to_string(),
        "anchored": rec.anchored, "s_minted": rec.s_minted.to_string(), "b_minted": rec.b_minted.to_string(),
        "refunded": rec.refunded.to_string(), "buyback_S": rec.buyback_s.to_string(),
        "settled": rec.episode_settled,
        "exit_t": m(&st.exit_t), "long_prices": st.long_prices.iter().map(rs).collect::<Vec<_>>(),
        "epoch_price": st.epoch_price.as_ref().map(rs), "claim_paid": rec.claim_paid_b.to_string(),
        "entry_burned": rec.entry_burned_s.to_string(), "exit_filled": rec.exit_filled_b.to_string(),
    })
}

fn main() {
    let stdin = std::io::stdin();
    let mut out = std::io::BufWriter::new(std::io::stdout());
    let mut st: Option<State> = None;
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        if line.trim().is_empty() {
            continue;
        }
        let v: Value = serde_json::from_str(&line).unwrap();
        let op = v["op"].as_str().unwrap();
        if op == "genesis" {
            let mut p = Params::default();
            p.epochs_per_day = i(&v["epd"]);
            let bal = |k: &str| v[k].as_object().unwrap().iter().map(|(a, x)| (a.clone(), i(x))).collect();
            st = Some(State::genesis(p, bal("B"), bal("S"), Some(r(&v["pn"], &v["pd"]))));
            continue;
        }
        let s = st.as_mut().unwrap();
        let w = |k: &str| v[k].as_str().unwrap().to_string();
        let _ = match op {
            "transfer" => s.transfer(&w("a"), &w("b"), i(&v["x"])),
            "exit" => s.request_exit(&w("a"), i(&v["x"])),
            "entry" => s.request_entry(&w("a"), i(&v["x"])),
            "cancel_exit" => s.cancel_exit(&w("a")),
            "cancel_entry" => { s.cancel_entry(&w("a")); Ok(()) }
            "buy" => s.order_buy_s(&w("a"), i(&v["x"]), r(&v["n"], &v["d"])),
            "sell" => s.order_sell_s(&w("a"), i(&v["x"]), r(&v["n"], &v["d"])),
            "close" => {
                let rd: Vec<Reading> = v["readings"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| Reading {
                        chain: x["c"].as_str().unwrap().into(),
                        issuer: x["i"].as_str().unwrap().into(),
                        num: i(&x["n"]),
                        den: i(&x["d"]),
                        proof_ok: x["ok"].as_bool().unwrap(),
                    })
                    .collect();
                let rec = s.close_epoch_anchored(&rd);
                writeln!(out, "{}", digest(s, &rec)).unwrap();
                Ok(())
            }
            other => panic!("unknown op {other}"),
        };
    }
}
