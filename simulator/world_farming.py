"""World farming: what the issuance rules of simulator v0.1 give to a new world,
whoever founds it, and what a fixed global pool would give instead.

v0.1 rule: every admitted world mints on its own halving clock (floor = half its reward,
paid whatever its activity) and receives 24 reserve tranches. Nothing limits the number of worlds
except one world per celestial body."""
from sim import R0, TAIL, HALVING_EPOCHS, RESERVE, RESERVE_TRANCHE, RESERVE_TRANCHES, KEPLER, reward, Simulation

def floor_minted(epochs):
    return sum(reward(a) // 2 for a in range(epochs)) / KEPLER

s = Simulation(seed=7).run()
supply = s.timeline[-1]["supply"] / KEPLER
grant = RESERVE_TRANCHE * RESERVE_TRANCHES / KEPLER
print(f"Total PXA in circulation at the end of the 22-year run: {supply:,.0f}")
print("\nOne new world with NO economic activity, under the v0.1 rules:")
for years in (4.27, 8.5, 17.1, 30):
    ep = int(years * 365.25 / 30)
    f = floor_minted(ep)
    print(f"  after {years:5.2f} years: floor minted {f:10,.0f} + reserve {grant:,.0f} = {f + grant:10,.0f} PXA "
          f"({(f + grant) / supply * 100:5.1f}% of the whole supply)")
print(f"  and then {TAIL / 2 / KEPLER:,.0f} PXA per epoch for ever, per world")
print("\nMany empty worlds (one per asteroid), 17 years after founding:")
ep = int(17.1 * 365.25 / 30)
for k in (1, 5, 20, 100):
    tot = k * floor_minted(ep) + min(k * grant, RESERVE / KEPLER - grant)   # the reserve is finite; Mars has used one grant
    print(f"  {k:3d} outposts: {tot:12,.0f} PXA created = {tot / supply:5.1f} times today's supply; holders keep {supply / (supply + tot) * 100:5.1f}% of their share")
print("\nWith a fixed global pool instead (issuance independent of the number of worlds):")
print("  dilution of holders by new worlds: 0%, whatever their number")
for k in (1, 5, 20, 100):
    print(f"  {k:3d} outposts take {k / (3 + k) * 100:4.0f}% of an equally split floor (half the pool), leaving the 3 real worlds {3 / (3 + k) * 100:4.0f}%")
