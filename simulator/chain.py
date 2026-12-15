"""
Proxima simulator - step 2: one world's chain.

A home chain secured by whole-pool voting (section 8 of the whitepaper):
- a pool of validators, each with a bond;
- a proposer drawn at random for each block (stands in for the VRF);
- a block is final when more than two thirds of the pool sign it;
- emergency rule: if a block is not final within the timeout, a new proposer
  is drawn and validators who did not vote are penalized; after too many
  misses in a row they are removed from the pool;
- double-signing costs the whole bond;
- a ledger of users making local payments, where overspending and
  double spends are rejected.

Time advances in rounds. A successful round lasts BLOCK_TIME seconds,
a failed one lasts TIMEOUT seconds.
"""

import hashlib
import random
from dataclasses import dataclass, field

BLOCK_TIME = 60          # seconds per block when all goes well
TIMEOUT = 180            # about three minutes before a new proposer is drawn
MAX_MISSES = 20          # consecutive missed votes before removal
MIN_BOND = 1_000         # PXA
MISS_PENALTY = 0.01      # share of bond lost per missed vote


def threshold(pool_size):
    """Signatures needed: more than two thirds of the pool (61 of 90)."""
    return (2 * pool_size) // 3 + 1


@dataclass
class Validator:
    vid: int
    bond: float = MIN_BOND
    honest: bool = True
    online: bool = True
    misses: int = 0


@dataclass
class Block:
    height: int
    proposer: int
    prev_hash: str
    payments: list
    signers: set = field(default_factory=set)

    @property
    def hash(self):
        body = f"{self.height}|{self.proposer}|{self.prev_hash}|{self.payments}"
        return hashlib.sha256(body.encode()).hexdigest()


class Ledger:
    """Balances of users on one world."""

    def __init__(self, users, start_balance, rng):
        self.balance = {u: start_balance for u in range(users)}
        self.rng = rng
        self.accepted = 0
        self.rejected = 0

    def random_payments(self, n, double_spend_rate=0.02):
        """Generate n payment attempts; a few are deliberate double spends."""
        txs = []
        users = list(self.balance)
        for _ in range(n):
            a, b = self.rng.sample(users, 2)
            amount = round(self.rng.uniform(0.1, 5.0), 2)
            txs.append((a, b, amount))
            if self.rng.random() < double_spend_rate:
                # the same user tries to spend their whole balance twice
                c = self.rng.choice(users)
                txs.append((a, c, self.balance[a]))
                txs.append((a, b, self.balance[a]))
        return txs

    def apply(self, txs):
        """Keep only payments the sender can afford, in order. Returns the valid ones."""
        valid = []
        for a, b, amount in txs:
            if 0 < amount <= self.balance[a]:
                self.balance[a] -= amount
                self.balance[b] += amount
                valid.append((a, b, amount))
                self.accepted += 1
            else:
                self.rejected += 1
        return valid


class Chain:
    """One world's view of its chain."""

    def __init__(self, n_validators=90, seed=0, users=1_000, removal="safe"):
        self.rng = random.Random(seed)
        self.validators = {i: Validator(i) for i in range(n_validators)}
        self.pool = set(self.validators)          # active validators in this view
        self.blocks = []                          # finalized blocks
        self.time = 0.0
        self.failed_rounds = 0
        self.slashed = set()
        self.ledger = Ledger(users, 100.0, self.rng)
        # "naive": a node removes validators it has not heard from, on its own.
        # "safe":  removal is a decision that must itself be finalized by the pool.
        self.removal = removal

    @property
    def head_hash(self):
        return self.blocks[-1].hash if self.blocks else "genesis"

    def draw_proposer(self, candidates):
        """Stand-in for the VRF: unpredictable, but the same for everyone."""
        seed = hashlib.sha256(f"{self.head_hash}|{self.failed_rounds}".encode()).hexdigest()
        ordered = sorted(candidates)
        return ordered[int(seed, 16) % len(ordered)]

    def round(self, reachable=None, payments_per_block=20):
        """One attempt to finalize a block.
        reachable: validators this view can hear from (models a network split)."""
        reachable = self.pool if reachable is None else (self.pool & reachable)
        online = {v for v in reachable if self.validators[v].online}
        if not online:
            self._fail(online)
            return False
        proposer = self.draw_proposer(online)
        txs = self.ledger.random_payments(payments_per_block)
        block = Block(len(self.blocks), proposer, self.head_hash, [])
        block.signers = set(online)
        if len(block.signers) >= threshold(len(self.pool)):
            block.payments = self.ledger.apply(txs)
            self.blocks.append(block)
            for v in block.signers:
                self.validators[v].misses = 0
            self.time += BLOCK_TIME
            self.failed_rounds = 0
            return True
        self._fail(online)
        return False

    def _fail(self, voters):
        """Emergency rule: timeout, new proposer, penalize non-voters."""
        self.time += TIMEOUT
        self.failed_rounds += 1
        for v in self.pool - voters:
            val = self.validators[v]
            val.misses += 1
            val.bond *= (1 - MISS_PENALTY)
        if self.removal == "naive":
            gone = {v for v in self.pool if self.validators[v].misses >= MAX_MISSES}
            self.pool -= gone
        # with "safe" removal, nobody can be removed without a finalized block,
        # and no block can be finalized right now, so the pool stays as it is.

    def slash(self, vids):
        """Double-signing: the whole bond is lost and the validator is expelled."""
        for v in vids:
            self.validators[v].bond = 0
            self.pool.discard(v)
            self.slashed.add(v)


def double_sign_attack(n_validators, n_bad):
    """Worst case: a dishonest proposer sends block A to exactly half of the
    honest validators and block B to the other half. Dishonest validators
    sign both. Returns (A final, B final)."""
    honest = n_validators - n_bad
    sees_a = honest // 2
    sees_b = honest - sees_a
    need = threshold(n_validators)
    return sees_a + n_bad >= need, sees_b + n_bad >= need
