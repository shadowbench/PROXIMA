"""Step 2e: several notary worlds.

The reviewer's case: Mars splits in two; both sides reach leak-based finality
and ask for a stamp. Earth and the Moon each stamp the first request they
receive, and the requests may arrive in opposite orders.

Rule tested: a leak-based checkpoint counts only with stamps from MORE THAN
HALF of the other worlds. Each world stamps at most one checkpoint per
(world, height), so two conflicting checkpoints can never both gather a
majority: any two majorities share at least one notary."""
import itertools
from hybrid import Notary

def outcome(notaries, arrival_orders, rule):
    """arrival_orders: for each notary, the order in which sides A and B arrive."""
    stamps = {"A": 0, "B": 0}
    for n, order in zip(notaries, arrival_orders):
        for side in order:
            if n.request("mars", 0, side, 0):
                stamps[side] += 1
    need = 1 if rule == "any" else len(notaries) // 2 + 1
    final = [s for s in stamps if stamps[s] >= need]
    return final

for k in (2, 3, 4, 5):
    for rule in ("any", "majority"):
        forks = stuck = ok = 0
        for orders in itertools.product([("A", "B"), ("B", "A")], repeat=k):
            final = outcome([Notary() for _ in range(k)], orders, rule)
            if len(final) == 2: forks += 1
            elif len(final) == 0: stuck += 1
            else: ok += 1
        print(f"{k} notary worlds, rule '{rule:8s}': {2**k} arrival orders -> "
              f"fork {forks}, one side final {ok}, both wait {stuck}")

print("\nCrash, no split: only one side asks.")
for k in (2, 3, 5):
    final = outcome([Notary() for _ in range(k)], [("A",)] * k, "majority")
    print(f"{k} notary worlds: final = {final}")
