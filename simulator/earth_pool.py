"""Earth's validator pool: how likely is a randomly drawn pool to contain
enough attackers to finalize two conflicting blocks?

Each epoch a pool of N seats is drawn at random from all registered bonded
seats. A block is final with more than 2/3 of N signatures; two conflicting
blocks can both be final only if at least 2q - N seats sign both."""
from math import comb

def tail(n, k, f):
    return sum(comb(n, i) * f ** i * (1 - f) ** (n - i) for i in range(k, n + 1))

print(f"{'pool':>5} {'final at':>8} {'break needs':>11} | chance per epoch that the attacker holds enough seats")
print(f"{'':>5} {'':>8} {'':>11} | attacker owns 20% / 25% / 30% of all registered seats")
for n in (90, 300, 1000):
    q = (2 * n) // 3 + 1
    need = 2 * q - n
    print(f"{n:>5} {q:>8} {need:>11} | " + "  ".join(f"{tail(n, need, f):.1e}" for f in (0.2, 0.25, 0.3)))
