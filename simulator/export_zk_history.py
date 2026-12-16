"""Export the issuance inputs of every world for every epoch of periods 0-4 (epochs 0-259), for
zk/recursive. One row per (epoch, world):
  epoch, world, floor, pool, total, counted_lagged_burn, genesis_share, genesis, issued
'counted_lagged_burn' is the burn of epoch e-2 as the rule counts it (0 before admission or if its
proof was late); 'total' is the sum of those over all worlds (1 in the two genesis epochs, where
the rule splits the pool equally instead)."""
from sim import Simulation, WORLDS, HALVING_EPOCHS, EPOCH_H, DEADLINE_GRACE_H

s = Simulation(seed=7).run()
E = 5 * HALVING_EPOCHS
m = s.mars_effective_epoch
rows, bad = [], 0


def counted(w, d):
    if d < 0 or not s.true_admitted(w, d):
        return 0
    b, posted, valid = s.true_proofs[(w, d)]
    return b if (valid and posted <= (d + 1) * EPOCH_H + DEADLINE_GRACE_H) else 0


for e in range(E):
    vec = s.oracle_vector(e)
    assert vec is not None
    pool = s.activity_pool(WORLDS, e)
    genesis = e < s.lag
    L = {w: counted(w, e - s.lag) for w in WORLDS}
    total = 1 if genesis else sum(L.values())
    members = [w for w in WORLDS if s.true_admitted(w, e)]
    for w in WORLDS:
        fl = s.floor_share(w, e) if s.true_admitted(w, e) else 0
        x = pool // len(members) if (genesis and w in members) else 0
        rule = fl + (x if genesis else min(pool * L[w] // total, L[w] // 2))
        got = s.worlds[w].issued.get(e, 0)
        if got != rule:
            bad += 1
            print("mismatch", e, w, got, rule)
        rows.append((e, w, fl, pool, total, L[w], x, int(genesis), got))
with open("../zk/history.csv", "w") as f:
    f.write(f"# mars_admission_epoch={m}\n")
    f.write("# epoch,world,floor,pool,total,counted_lagged_burn,genesis_share,genesis,issued\n")
    for r in rows:
        f.write(",".join(map(str, r)) + "\n")
print("epochs", E, "rows", len(rows), "mismatches", bad, "mars admitted at", m,
      "max bits", max(max(r[2:]).bit_length() for r in rows))
late = sum(1 for e in range(2, E) for w in WORLDS if s.true_admitted(w, e - 2) and counted(w, e - 2) != s.true_proofs[(w, e - 2)][0])
print("late (zeroed) burns:", late)
