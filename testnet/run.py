"""Proxima testnet v0: runs three worlds of four validators, a relay and a load generator, injects
faults and attacks on a fixed schedule, then checks the results. Usage: python3 run.py [outdir]"""
import json, os, subprocess, sys, time, collections

OUT = sys.argv[1] if len(sys.argv) > 1 else "/tmp/proxima-testnet"
BIN = os.path.join(os.path.dirname(os.path.abspath(__file__)), "target/release/proxima-testnet")
NAMES = ["earth", "moon", "mars"]
subprocess.run(["rm", "-rf", OUT]); os.makedirs(OUT)
CFG, CTL = f"{OUT}/config.json", f"{OUT}/control.json"
subprocess.run([BIN, "init", CFG], check=True)
cfg = json.load(open(CFG))
EP = cfg["epoch_ms"] / 1000
control = {"blocked": [], "attacks": [], "load_paused": [], "centaura_run": False}
def write_control():
    json.dump(control, open(CTL + ".tmp", "w")); os.replace(CTL + ".tmp", CTL)
write_control()

G = int(time.time() * 1000) + 1500
procs, dirs = {}, collections.defaultdict(list)
def start(w, i, tag=""):
    d = f"{OUT}/{NAMES[w]}-{i}{tag}"
    dirs[(w, i)].append(d)
    procs[(w, i)] = subprocess.Popen([BIN, "node", CFG, str(w), str(i), str(G), d], stdout=open(d + ".log", "w"), stderr=subprocess.STDOUT)
for w in range(3):
    for i in range(4):
        start(w, i)
relay = subprocess.Popen([BIN, "relay", CFG, CTL, f"{OUT}/relay_events.log"], stdout=open(f"{OUT}/relay.out", "w"), stderr=subprocess.STDOUT)
load = subprocess.Popen([BIN, "load", CFG, CTL, "40"], stdout=open(f"{OUT}/load.out", "w"), stderr=subprocess.STDOUT)
events = []
def at_epoch(e):
    while time.time() * 1000 < G + e * cfg["epoch_ms"] + 300:
        time.sleep(0.05)
def event(e, text):
    events.append((e, text)); print(f"epoch {e:2d}: {text}", flush=True)

at_epoch(8);  procs[(1, 3)].kill(); event(8, "Moon validator 3 crashes (1 of 4)")
at_epoch(12); control["blocked"] = [[2, 0], [2, 1], [0, 2], [1, 2]]; write_control(); event(12, "Mars blackout begins: no link to or from Mars")
at_epoch(16); control["blocked"] = []; write_control(); event(16, "Mars blackout ends")
at_epoch(20); control["attacks"] = ["forge", "tamper"]; write_control(); event(20, "relay attacks: forged Mars report, tampered Mars report")
at_epoch(22); control["attacks"] += ["replay"]; write_control(); event(22, "relay attack: replays every report that carried transfers")
at_epoch(23); control["centaura_run"] = True; write_control(); event(23, "bank run on Centaura: a fifth of users rush to exit 80% of their B, on every world")
at_epoch(25); control["centaura_run"] = False; write_control(); event(25, "bank run ends")
at_epoch(26); procs[(0, 2)].kill(); procs[(0, 3)].kill(); event(26, "Earth validators 2 and 3 crash: Earth has no quorum and halts")
at_epoch(32); start(0, 2, "-restarted"); start(0, 3, "-restarted"); event(32, "Earth validators 2 and 3 restart from nothing and resync")
at_epoch(38); control["load_paused"] = [0, 1, 2]; write_control(); event(38, "load stops")
at_epoch(42); event(42, "end")
for p in list(procs.values()) + [relay, load]:
    p.terminate()
time.sleep(1)

# ------------------------------------------------------------------------- analysis --
R = {"events": events, "config": {k: cfg[k] for k in ["epoch_ms", "grace_ms", "halving_epochs", "block_ms", "r0_total", "fee"]}}
def blocks(d):
    p = f"{d}/blocks.jsonl"
    return [json.loads(l) for l in open(p)] if os.path.exists(p) else []
safety, heights, halt = {}, {}, {}
for w in range(3):
    by_h = collections.defaultdict(set)
    for i in range(4):
        for d in dirs[(w, i)]:
            for b in blocks(d):
                by_h[b["h"]].add(b["hash"])
    safety[NAMES[w]] = {"heights": len(by_h), "heights_with_two_hashes": sum(1 for s in by_h.values() if len(s) > 1)}
    bs = blocks(dirs[(w, 0)][-1])
    gaps = [(bs[k]["time"] - bs[k - 1]["time"], bs[k - 1]["time"]) for k in range(1, len(bs))]
    g = max(gaps)
    halt[NAMES[w]] = {"longest_gap_s": g[0] / 1000, "from_epoch": round(g[1] / cfg["epoch_ms"], 1)}
    heights[NAMES[w]] = {"blocks": len(bs), "txs": sum(b["txs"] for b in bs), "rounds_above_0": sum(1 for b in bs if b["round"] > 0)}
R["safety"], R["liveness"], R["longest_gap"] = safety, heights, halt

def state(w):
    # the live validator with the highest height
    best = None
    for i in range(4):
        p = f"{dirs[(w, i)][-1]}/state.json"
        if os.path.exists(p):
            s = json.load(open(p))
            if best is None or s["height"] > best["height"]:
                best = s
    return best
S = [state(w) for w in range(3)]
def pool(e):
    r = max(cfg["r0_total"] >> (e // cfg["halving_epochs"]), cfg["r0_total"] // 16)  # global reward, with its tail
    return r - r // 5
issue_check, held_info = {}, {}
for w in range(3):
    rep = {(r[0], r[1]): r for r in S[w]["reports"]}
    bad = checked = 0; held = []
    for e, floor, act, settled in S[w]["issued"]:
        if act is None:
            held.append(e); continue
        if e < 2:
            exp = pool(e) // 3
        else:
            bb = [rep[(x, e - 2)][2] if rep[(x, e - 2)][3] else 0 for x in range(3)]
            T = sum(bb); exp = 0 if T == 0 else min(pool(e) * bb[w] // T, bb[w] // 2)
        checked += 1; bad += exp != act
        delay = (settled - (e + 1) * cfg["epoch_ms"]) / cfg["epoch_ms"]
        if delay > 0.5:
            held_info.setdefault(NAMES[w], []).append([e, round(delay, 1)])
    issue_check[NAMES[w]] = {"epochs_checked": checked, "mismatches": bad, "still_held_at_end": held}
R["issuance_recomputed"], R["held_then_settled_epochs_late"] = issue_check, held_info
binding = sum(1 for w in range(3) for e, f, a, s in S[w]["issued"] if a is not None and e >= 2
              and a < ({(r[0], r[1]): r for r in S[w]["reports"]}[(w, e - 2)][2] // 2))
R["epochs_where_pool_share_binds_below_cap"] = binding
# all worlds recorded the same reports
agree = conflicts = 0
allrep = collections.defaultdict(set)
for w in range(3):
    for r in S[w]["reports"]:
        allrep[(r[0], r[1])].add((r[2], r[3]))
R["report_agreement"] = {"reports": len(allrep), "with_different_values": sum(1 for v in allrep.values() if len(v) > 1)}
late = sorted({(NAMES[k[0]], k[1]) for k, v in allrep.items() for x in v if not x[1]})
R["reports_counted_zero_as_late"] = late
R["light_client"] = {NAMES[w]: {"rejected": S[w]["rejected_reports"], "duplicates_ignored": S[w]["duplicate_reports"], "conflicts": S[w]["conflicting_reports"]} for w in range(3)}
out_ids = {k: v for s in S for k, v in s["outgoing_ids"].items()}
minted = collections.Counter(k for s in S for k in s["minted_ids"])
R["transfers"] = {"sent": len(out_ids), "minted": len(minted), "minted_twice": sum(1 for c in minted.values() if c > 1),
                  "minted_without_burn": sum(1 for k in minted if k not in out_ids), "in_flight": len(set(out_ids) - set(minted))}
genesis = 3 * cfg["genesis_users"] * cfg["genesis_balance"]
in_flight = sum(v for k, v in out_ids.items() if k not in minted)
lhs = sum(s["balances_total"] for s in S) + in_flight
rhs = genesis + sum(s["issued_total"] for s in S) - sum(s["fees_total"] for s in S)
R["supply_audit"] = {"balances_plus_in_flight": lhs, "genesis_plus_issued_minus_fees": rhs, "equal": lhs == rhs}
R["relay_events"] = open(f"{OUT}/relay_events.log").read().strip().splitlines() if os.path.exists(f"{OUT}/relay_events.log") else []
# ------------------------------------------------------------------ Centaura on each world --
centaura = {}
for w in range(3):
    b = S[w]["centaura"]; C = b["closes"]
    I = lambda k: sum(int(c[k]) for c in C)
    supB = int(b["genesis_B"]) - I("exit_filled_B") - I("reserve_burned") + I("b_minted")
    supS = int(b["genesis_S"]) + I("s_minted") - I("entry_burned_S") - I("s_dust_burned") - I("auction_dust_S") - I("buyback_S")
    # every live validator that reached the same height holds the same Centaura state
    hashes = collections.defaultdict(set)
    for i in range(4):
        p = f"{dirs[(w, i)][-1]}/state.json"
        if os.path.exists(p):
            s2 = json.load(open(p)); hashes[s2["height"]].add(s2["centaura"]["state_hash"])
    num, den = map(int, b["last_price"].split("/"))
    centaura[NAMES[w]] = {
        "epochs_closed": len(C), "anchored": sum(c["anchored"] for c in C),
        "safe_mode": sum(not c["anchored"] for c in C),
        "auctions_cleared": sum(c["traded"] for c in C), "episodes_settled": sum(c["settled"] for c in C),
        "exits_filled_B": I("exit_filled_B") / 1e6, "S_minted": I("s_minted") / 1e6,
        "refunded_B": I("refunded") / 1e6, "S_bought_back": I("buyback_S") / 1e6,
        "exit_queue_at_end_B": int(b["exit_queue"]) / 1e6, "last_S_price": round(num / den, 4),
        "supply_audit_B": supB == int(b["supply_B"]), "supply_audit_S": supS == int(b["supply_S"]),
        "validators_with_different_centaura_state_at_same_height": sum(1 for v in hashes.values() if len(v) > 1),
        "S_supply_growth": round(int(b["supply_S"]) / int(b["genesis_S"]), 4),
    }
R["centaura"] = centaura
json.dump(R, open(f"{OUT}/results.json", "w"), indent=1)
print(json.dumps({k: v for k, v in R.items() if k != "config"}, indent=1))
