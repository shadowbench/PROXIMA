"""Step 2b: the hybrid rule against crashes and network splits."""
from hybrid import View, merge, DAY, BLOCK_TIME

N, USERS = 90, 1_000
base = {u: 100.0 for u in range(USERS)}

def days(t):
    return "never" if t is None else f"{t / DAY:.1f} days"

print("=== C. 35 validators crash for good, 6 weeks ===")
v = View(N, base, seed=1)
alive = set(range(35, N))
while v.time < 42 * DAY:
    v.round(alive)
print(f"Provisional blocks: {v.provisional_blocks} of {int(42*DAY/BLOCK_TIME)} minutes "
      f"(payments never stopped)")
print(f"Finality resumes after: {days(v.first_final)}")

def split(sizes, duration_days, seed=2, cheat=True):
    s1, s2 = set(range(sizes[0])), set(range(sizes[0], N))
    a, b = View(N, base, seed), View(N, base, seed + 100)
    if cheat:                     # user 0 spends their whole balance on both sides
        a.pay(0, 1, 100.0)
        b.pay(0, 2, 100.0)
    while a.time < duration_days * DAY:
        a.round(s1)
        b.round(s2)
    return a, b

print("\n=== D. Split 50 / 40 for 6 hours, with a cheater, then healed ===")
a, b = split((50, 40), 0.25)
print(f"Finality during split: side 50 {days(a.first_final)}, side 40 {days(b.first_final)}")
kept, dropped, final_bal = merge(base, a, b)
cheat_dropped = (0, 2, 100.0) in dropped
honest_dropped = len(dropped) - int(cheat_dropped)
print(f"Payments on side 50: {len(a.txs)} all kept")
print(f"Payments on side 40: {len(kept)} kept, {len(dropped)} dropped "
      f"(cheater's double spend dropped: {cheat_dropped}; "
      f"other payments dropped: {honest_dropped})")
print(f"Total money after merge: {sum(final_bal.values()):.2f} (start {sum(base.values()):.2f})")

print("\n=== E. Long splits, no cheater: when could both sides finalize (a fork)? ===")
for sizes in [(45, 45), (50, 40), (60, 30), (70, 20)]:
    a, b = split(sizes, 30, cheat=False)
    fork_at = None if (a.first_final is None or b.first_final is None) else max(a.first_final, b.first_final)
    print(f"Split {sizes[0]}/{sizes[1]}: side {sizes[0]} final after {days(a.first_final)}, "
          f"side {sizes[1]} after {days(b.first_final)} -> fork possible after {days(fork_at)}")
