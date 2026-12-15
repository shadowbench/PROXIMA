"""Step 2d: long splits with and without the notary rule.

A side may treat a block as final if
- strong: more than 2/3 of ALL validators signed it (no leak needed), or
- leaked: more than 2/3 of the remaining weight signed it, AND another
  world's chain stamped that checkpoint (notary rule).
Both sides of a split ask the notary about the same height (the last block
before the split); the notary stamps only the first request to arrive."""
from hybrid import View, Notary, DAY

N = 90
DELAY = 20 * 60                       # one-way light time to the notary, seconds
base = {u: 100.0 for u in range(10)}

def run(sizes_honest, bad, days, notary_rule):
    honest = sum(sizes_honest)
    h1 = set(range(sizes_honest[0])); h2 = set(range(sizes_honest[0], honest))
    B = set(range(honest, honest + bad))
    a, b = View(N, base, 1), View(N, base, 2)
    while a.time < days * DAY:
        a.round(h1 | B, payments=0); b.round(h2 | B, payments=0)
    if not notary_rule:
        return a.first_final is not None and b.first_final is not None
    notary = Notary()
    finals = []
    reqs = []
    for side, v in (("A", a), ("B", b)):
        if v.first_strong is not None:
            finals.append(side)
        elif v.first_leaked is not None:
            reqs.append((v.first_leaked + DELAY, side))
    for arrival, side in sorted(reqs):           # notary handles requests in arrival order
        if notary.request("mars", 0, side, arrival) and side not in finals:
            finals.append(side)
    return len(finals) == 2

print("Conflicting finality after a split lasting the given number of days")
print(f"{'split':>12} {'dishonest':>9} | " + " ".join(f"{d:>4}d" for d in (7, 14, 30, 60)) + " | rule")
for bad in (0, 10, 20, 29, 31, 32):
    honest = N - bad
    sizes = (honest // 2, honest - honest // 2)
    for rule in (False, True):
        cells = ["FORK" if run(sizes, bad, d, rule) else "  ok" for d in (7, 14, 30, 60)]
        print(f"{sizes[0]:>5}/{sizes[1]:<6} {bad:>9} | " + " ".join(f"{c:>5}" for c in cells) + " | " + ("notary" if rule else "leak only"))

# crash recovery with the notary rule
v = View(N, base, 3)
alive = set(range(35, N))
while v.first_leaked is None and v.time < 60 * DAY:
    v.round(alive, payments=0)
print(f"\n35 validators crash: leak-based finality after {v.first_leaked/DAY:.1f} days, "
      f"stamped {2*DELAY/60:.0f} minutes later (round trip to the notary).")
