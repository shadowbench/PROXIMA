"""Run the complete simulation and print every result used in the report."""
import json, statistics
from sim import Simulation, hour_to_date, HOURS, N_EPOCHS, EPOCH_H

def summarize(s):
    probs, pending = s.entitlement_check()
    lat = {}
    for h0, src, dst, L in s.latency:
        lat.setdefault((src, dst), []).append(L)
    conj = s.links.conjunctions
    def in_conj(h):
        d = hour_to_date(h)
        return any(a <= d <= b for a, b in conj)
    em = [L for h0, src, dst, L in s.latency if {src, dst} == {"earth", "mars"}]
    em_conj = [L for h0, src, dst, L in s.latency if {src, dst} == {"earth", "mars"} and in_conj(h0)]
    return {
        "violations": len(s.violations), "entitlement_problems": len(probs),
        "log": s.log, "outstanding_end": len(s.outstanding),
        "transfers_refused_or_minted": s.log["transfers_minted"] + s.log["invalid_source_rejected"],
        "earth_moon_median_h": statistics.median([L for (a, b), v in lat.items() if {a, b} == {"earth", "moon"} for L in v]),
        "earth_mars_median_h": statistics.median(em), "earth_mars_max_h": max(em),
        "earth_mars_conj_median_h": statistics.median(em_conj) if em_conj else None,
        "provisional_share": {w: s.worlds[w].provisional_hours for w in s.worlds},
        "mars_effective": str(hour_to_date(s.mars_effective_epoch * EPOCH_H).date()),
        "mars_reserve": s.worlds["mars"].reserve_received / 1e8,
        "final_supply": s.timeline[-1]["supply"] / 1e8,
        "unexpected_outages": len(s.unexpected) if hasattr(s, "unexpected") else len(s.links.unexpected),
        "conjunctions": len(conj),
        "splits": {w: len(s.worlds[w].splits) for w in s.worlds},
    }

main = Simulation(seed=7).run()
r = summarize(main)
print(json.dumps(r, indent=1, default=str))
print("\n=== 10 more seeds ===")
for seed in range(1, 11):
    s = Simulation(seed=seed).run(); x = summarize(s)
    print(seed, "violations", x["violations"], "entitlement", x["entitlement_problems"],
          "held", x["log"]["held_shares"], "settled", x["log"]["held_shares_settled"],
          "replays", x["log"]["replays_rejected"], "local double spends dropped", x["log"]["local_double_spends_dropped"],
          "honest dropped", x["log"]["local_honest_payments_dropped"])
