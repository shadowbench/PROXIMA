"""Step 2c: a split where dishonest validators vote on both sides."""
from hybrid import View, DAY
N = 90
base = {u: 100.0 for u in range(100)}
for bad in (0, 10, 20, 29):
    honest = N - bad
    h1 = set(range(honest // 2)); h2 = set(range(honest // 2, honest)); B = set(range(honest, N))
    a, b = View(N, base, 1), View(N, base, 2)
    while a.time < 30 * DAY and (a.first_final is None or b.first_final is None):
        a.round(h1 | B, payments=0); b.round(h2 | B, payments=0)
    t = max(a.first_final or 0, b.first_final or 0) / DAY
    print(f"{bad:2d} dishonest validators voting on both sides of an even split: fork possible after {t:.1f} days")
