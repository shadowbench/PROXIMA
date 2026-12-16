"""How big should the equal floor be? For each floor size: what 20 empty outposts capture,
and how well Mars, a genuine small colony, is paid in its first years and once mature."""
from sim import Simulation, KEPLER, EPOCH_H, HALVING_EPOCHS, N_EPOCHS

def mars_income(s):
    """Mars's income per epoch: issuance plus its bootstrap grant from the reserve."""
    m = s.worlds["mars"]; start = s.mars_effective_epoch
    boot = {}
    # reconstruct the bootstrap per epoch from the rule (same formula as sim.py)
    g = s.grant
    for e in range(start, N_EPOCHS):
        boot[e] = (g // (2 * HALVING_EPOCHS)) >> ((e - start) // HALVING_EPOCHS)
    inc = {e: (m.issued.get(e, 0) + boot.get(e, 0)) / KEPLER for e in range(start, N_EPOCHS)}
    young = [inc[e] for e in range(start, start + HALVING_EPOCHS)]
    mature = [inc[e] for e in range(start + HALVING_EPOCHS, N_EPOCHS)]
    return sum(young) / len(young), min(mature), sum(mature) / len(mature)

print(f"{'floor':>6} | {'20 outposts: share of new PXA':>30} | {'share of coins held 2049':>25} | {'Mars, first 4.3 years':>22} | {'Mars once mature: average / worst month':>40} | supply 2049")
for pct in (5, 10, 20, 50):
    s0 = Simulation(seed=7, floor_pct=pct).run()
    s20 = Simulation(seed=7, floor_pct=pct, farmed_worlds=20).run()
    tot20 = sum(w.supply - w.unrecognized for w in s20.worlds.values()) / KEPLER + s20.farm_supply / KEPLER
    young, worst, avg = mars_income(s0)
    print(f"{pct:5d}% | {s20.farm_supply / s20.issued_total * 100:28.1f}% | {s20.farm_supply / KEPLER / tot20 * 100:23.1f}% | {young:16,.0f} PXA/mo | {avg:22,.0f} / {worst:,.0f} PXA/mo"
          f" | {s0.timeline[-1]['supply'] / KEPLER / 1e6:5.2f}M | viol {len(s0.violations) + len(s20.violations)}")
