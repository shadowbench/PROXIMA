"""Does the simulator catch broken rules? Each run removes one rule on purpose."""
from sim import Simulation
def report(name, s):
    probs, _ = s.entitlement_check()
    over = sum(x[2] for x in probs if x[2] > 0) / 1e8
    v = {}
    for x in s.violations: v[x[0]] = v.get(x[0], 0) + 1
    print(f"{name:42s} violations={v}  over-issued={over:,.0f} PXA  held={s.log['held_shares']}  replays_rejected={s.log['replays_rejected']}")
report("Correct rules", Simulation(seed=7).run())
report("No hold rule (missing data counts as zero)", Simulation(seed=7, hold=False).run())
report("Lag of 1 epoch instead of 2", Simulation(seed=7, lag=1).run())
report("Lag 1 and no hold rule", Simulation(seed=7, lag=1, hold=False).run())
report("No nullifiers", Simulation(seed=7, nullifiers=False).run())
