"""
Proxima simulator - step 2b: the hybrid rule for small-world security.

Separates "usable" from "final":
1. Provisional blocks: produced every minute by whoever is reachable, so
   everyday payments never stop.
2. Finality: a block is final only when validators holding more than two
   thirds of the total voting weight sign it.
3. Merge: when a split heals, the provisional histories are combined;
   every payment that still fits is kept, conflicting ones are dropped.
4. Inactivity leak: a validator that stops voting loses voting weight
   linearly, reaching zero after LEAK_DAYS of continuous absence.
"""

import copy
import random

BLOCK_TIME = 60            # seconds
DAY = 86_400
LEAK_DAYS = 28             # absence needed to lose all voting weight


class View:
    """One side's view of a world's chain, starting from a shared base."""

    def __init__(self, n_validators, balances, seed, leak_days=LEAK_DAYS):
        self.rng = random.Random(seed)
        self.n = n_validators
        self.last_vote = {v: 0.0 for v in range(n_validators)}
        self.leak = leak_days * DAY
        self.balance = dict(balances)
        self.txs = []                     # provisional payments, in order
        self.time = 0.0
        self.provisional_blocks = 0
        self.first_final = None           # time of first finality during the run (any kind)
        self.first_strong = None          # > 2/3 of the full, unleaked weight
        self.first_leaked = None          # > 2/3 only because absent validators lost weight

    def weight(self, v):
        absent = self.time - self.last_vote[v]
        return max(0.0, 1.0 - absent / self.leak)

    def pay(self, a, b, amount):
        if 0 < amount <= self.balance[a]:
            self.balance[a] -= amount
            self.balance[b] += amount
            self.txs.append((a, b, amount))

    def round(self, voters, payments=5, check=True):
        """One minute: a provisional block, then a finality check."""
        self.time += BLOCK_TIME
        if not voters:
            return
        users = list(self.balance)
        for _ in range(payments):
            a, b = self.rng.sample(users, 2)
            self.pay(a, b, round(self.rng.uniform(0.1, 5.0), 2))
        self.provisional_blocks += 1
        for v in voters:
            self.last_vote[v] = self.time
        if not check:
            return
        total = sum(self.weight(v) for v in range(self.n))
        signed = sum(self.weight(v) for v in voters)
        if signed > 2 / 3 * total and self.first_final is None:
            self.first_final = self.time
        if len(voters) > 2 / 3 * self.n and self.first_strong is None:
            self.first_strong = self.time
        elif signed > 2 / 3 * total and self.first_leaked is None:
            self.first_leaked = self.time


def merge(base_balances, side_a, side_b):
    """Replay side A, then side B on top. Returns B's kept and dropped payments."""
    balance = dict(base_balances)
    for a, b, amount in side_a.txs:
        balance[a] -= amount
        balance[b] += amount
    kept, dropped = [], []
    for a, b, amount in side_b.txs:
        if amount <= balance[a] + 1e-9:
            balance[a] -= amount
            balance[b] += amount
            kept.append((a, b, amount))
        else:
            dropped.append((a, b, amount))
    return kept, dropped, balance


class Notary:
    """Another world's chain. It stamps at most one leak-based checkpoint per
    world and height: the first request to arrive wins, any later one is refused."""

    def __init__(self):
        self.stamped = {}

    def request(self, world, height, side, arrival_time):
        key = (world, height)
        if key in self.stamped and self.stamped[key][0] != side:
            return False
        self.stamped.setdefault(key, (side, arrival_time))
        return True
