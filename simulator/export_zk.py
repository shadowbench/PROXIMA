"""Export one halving period of issuance data for all worlds, for the zk/ provers.
Writes zk/worlds_rule.csv: epoch, world, floor, activity_pool, total_burns_lagged, burned, issued."""
import sim
from sim import Simulation, WORLDS, HALVING_EPOCHS

s = Simulation(seed=7).run()
E0, E1 = 156, 208
rows, bad = [], 0
for e in range(E0, E1):
    vec = s.oracle_vector(e)
    d = e - s.lag
    total = sum(s.true_proofs[(w, d)][0] if s.true_admitted(w, d) else 0 for w in WORLDS)
    for w in WORLDS:
        fl = s.floor_share(w, e)
        pool = s.activity_pool(WORLDS, e)
        got = s.worlds[w].issued.get(e, 0)
        if got != fl + vec[w]:
            bad += 1
        rows.append((e, w, fl, pool, total, s.worlds[w].burned.get(e, 0), got))
# burns two epochs before the period, per world
prev = {w: (s.worlds[w].burned.get(E0 - 1, 0), s.worlds[w].burned.get(E0 - 2, 0)) for w in WORLDS}
# the lagged burns used by the rule must be the burns the world recorded
for (e, w, *_ ) in rows:
    d = e - 2
    if s.true_proofs[(w, d)][0] != s.worlds[w].burned.get(d, 0):
        bad += 1
with open("../zk/worlds_rule.csv", "w") as f:
    for w in WORLDS:
        f.write(f"# {w} prev1={prev[w][0]} prev2={prev[w][1]}\n")
    f.write("# epoch,world,floor,activity_pool,total_burns_lagged,burned,issued\n")
    for r in rows:
        f.write(",".join(map(str, r)) + "\n")
print("rows", len(rows), "mismatches", bad)
print("max value bits", max(max(r[2:]).bit_length() for r in rows))
