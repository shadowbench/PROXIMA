"""World farming under v0.1 (each world its own clock) and v0.2 (fixed global pool).
k empty outposts, mature one halving period after Mars's admission, with no economy."""
from sim import Simulation, KEPLER

def run(k, v01):
    s = Simulation(seed=7, farmed_worlds=k, farmed_from_epoch=0, v01_issuance=v01).run()
    real = sum(s.worlds[w].supply - s.worlds[w].unrecognized for w in s.worlds) / KEPLER
    return s, real, s.farm_supply / KEPLER

base_v02 = run(0, False)
print("v0.2, fixed global pool:")
for k in (0, 5, 20, 100):
    s, real, farm = run(k, False)
    tot = real + farm
    print(f"  {k:3d} empty outposts: total supply {tot:12,.0f} PXA | taken by outposts {farm:10,.0f} ({farm / tot * 100:4.1f}%) "
          f"| violations {len(s.violations)} | total vs no farming {tot / (base_v02[1]) * 100:6.1f}%")
s, real, _ = run(0, True)
print(f"\nv0.1 for comparison, no outposts: total supply {real:,.0f} PXA (see world_farming.py for v0.1 with outposts)")
