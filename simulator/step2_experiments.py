"""Step 2 experiments: safety, liveness and payments on one world."""
from chain import Chain, double_sign_attack, threshold, MAX_MISSES

print("=== A. Double-signing attack (worst-case split), pool of 90 ===")
first_break = None
for bad in range(0, 46):
    a, b = double_sign_attack(90, bad)
    if a and b and first_break is None:
        first_break = bad
print(f"Signatures needed: {threshold(90)}")
print(f"Conflicting blocks both final from {first_break} dishonest validators upwards; "
      f"never with {first_break - 1} or fewer.")

print("\n=== B. Payments on a healthy chain: one simulated day ===")
c = Chain(seed=1)
rounds = 24 * 3600 // 60
for _ in range(rounds):
    c.round()
print(f"Blocks finalized: {len(c.blocks)}, time per block: 60 s")
print(f"Payments accepted: {c.ledger.accepted}, rejected (overspends, double spends): {c.ledger.rejected}")
total = sum(c.ledger.balance.values())
print(f"Total money on the world: {total:.2f} (started at {1000*100:.2f})")

for rule in ("naive", "safe"):
    print(f"\n=== C. 35 validators crash (rule: {rule} removal), 12 hours ===")
    c = Chain(seed=2, removal=rule)
    for v in range(35):
        c.validators[v].online = False
    stalled_until = None
    while c.time < 12 * 3600:
        ok = c.round()
        if ok and stalled_until is None:
            stalled_until = c.time
    print(f"Pool size: {len(c.pool)}, blocks finalized: {len(c.blocks)}")
    print("First block finalized after "
          + (f"{stalled_until/60:.0f} minutes" if stalled_until else "never (chain halted)"))

for rule in ("naive", "safe"):
    print(f"\n=== D. Network split 50 / 40, no one dishonest (rule: {rule} removal), 6 hours ===")
    side1, side2 = set(range(50)), set(range(50, 90))
    v1, v2 = Chain(seed=3, removal=rule), Chain(seed=3, removal=rule)
    while v1.time < 6 * 3600:
        v1.round(reachable=side1)
    while v2.time < 6 * 3600:
        v2.round(reachable=side2)
    fork = len(v1.blocks) > 0 and len(v2.blocks) > 0
    print(f"Side of 50: pool {len(v1.pool)}, finalized {len(v1.blocks)} blocks")
    print(f"Side of 40: pool {len(v2.pool)}, finalized {len(v2.blocks)} blocks")
    print("RESULT: " + ("FORK - two conflicting histories are both final" if fork else "no fork"))
