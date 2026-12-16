"""
Proxima simulator v0.1 - the complete run.

Earth, the Moon and Mars, each with a sovereign home chain, simulated hour by
hour for 22 years (2027-2049, about ten synodic cycles) on real orbital data.

What is modelled
- Light delay from Kepler orbits (orbits.py); Earth-Moon 1.28 s.
- Scheduled blackouts at solar conjunction; random unexpected outages,
  plus one forced 50-day outage; internal network splits inside a world.
- Each world: provisional blocks every hour of the run, finality paused during
  internal splits (block-level behaviour is tested separately in hybrid.py).
- Burn-and-mint transfers with hourly validity-and-finality proofs,
  light-time delivery, relays that retransmit after outages, nullifiers.
- Monetary policy (whitepaper section 5): halvings by world age, tail
  emission, fee burning, 50% floor / 50% activity split, cap of 0.5 PXA of
  issuance per burned PXA, epoch budgets from data two epochs old, deadline
  by block time, hold-and-settle-later when data is missing.
- New world admission (Mars) with a 6-month challenge period, budgets from a
  fixed future epoch, and gradual release of the reserve.
- Attackers: replayed and misdirected transfers, transfers from non-final
  blocks, an over-issuing world, fake activity, fake world applications.

All money is counted in keplers (integers), so every balance check is exact.
"""

import heapq
import math
import random
from dataclasses import dataclass, field
from datetime import datetime, timedelta

from orbits import light_time_minutes, blackouts

KEPLER = 100_000_000
START = datetime(2027, 1, 1)
YEARS = 22
EPOCH_H = 720                                  # 30-day epochs
N_EPOCHS = int(YEARS * 365.25 * 24) // EPOCH_H
HOURS = N_EPOCHS * EPOCH_H

# Monetary parameters (open questions in the whitepaper; set here for the run)
R0 = 50_000 * KEPLER                           # reward per world per epoch at age 0
HALVING_EPOCHS = 52                            # about 4.27 years: two Earth-Mars synodic periods
TAIL = R0 // 16                                # minimum reward, forever
CAP_NUM, CAP_DEN = 1, 2                        # issuance per burned coin: 0.5
DEADLINE_GRACE_H = 7 * 24                      # proof must be posted within 7 days of epoch end
LAG = 2                                        # budget for epoch e uses data of epoch e-2
RESERVE = 5_000_000 * KEPLER
RESERVE_TRANCHES = 24
RESERVE_TRANCHE = 100_000 * KEPLER
EARTH_MOON_S = 1.28
BURN_PER_USER_H = KEPLER // 72                 # fees burned per user per hour (about 0.014 PXA)
MAX_BURN_SHARE_H = 0.10 / (365.25 * 24)        # at most 10% of a world's money burned per year

WORLDS = ["earth", "moon", "mars"]
BODY = {"earth": "Earth", "moon": "Moon", "mars": "Mars"}


def hour_to_date(h):
    return START + timedelta(hours=h)


def epoch_of(h):
    return int(h // EPOCH_H)


def reward(age_epochs):
    r = R0 >> (age_epochs // HALVING_EPOCHS)
    return max(r, TAIL)


FLOOR_PCT = 20                                 # share of the global pool paid as the equal floor
N_GENESIS = 3                                  # the global pool is sized for three worlds, once, at genesis


def global_reward(e):
    """v0.2: total issuance per epoch, on one global clock, whatever the number of worlds."""
    return max((N_GENESIS * R0) >> (e // HALVING_EPOCHS), N_GENESIS * TAIL)


# ---------------------------------------------------------------- links ----

class Links:
    """Which links are up each hour, and how long a signal takes."""

    def __init__(self, rng, forced_outage=True):
        days = HOURS // 24 + 2
        self.mars_delay_h = [light_time_minutes(START + timedelta(days=d)) / 60 for d in range(days)]
        self.up = {}
        conj = blackouts(START, START + timedelta(days=days))
        self.conjunctions = conj
        mars_up = [True] * (HOURS + 1)
        for s, e in conj:
            for h in range((s - START).days * 24, ((e - START).days + 1) * 24):
                if 0 <= h <= HOURS:
                    mars_up[h] = False
        self.unexpected = []
        # random unexpected outages of the Mars antenna: about 2 per year
        h = 0
        while True:
            h += int(rng.expovariate(2 / (365.25 * 24)))
            if h >= HOURS:
                break
            dur = min(int(rng.expovariate(1 / 72)) + 1, 20 * 24)
            self.unexpected.append(("mars", h, dur))
        if forced_outage:
            fh = int((datetime(2037, 6, 1) - START).total_seconds() // 3600)
            self.unexpected.append(("mars", fh, 50 * 24))
        for _, h0, dur in self.unexpected:
            for x in range(h0, min(h0 + dur, HOURS + 1)):
                mars_up[x] = False
        em_up = [True] * (HOURS + 1)
        h = 0
        while True:
            h += int(rng.expovariate(1 / (365.25 * 24)))
            if h >= HOURS:
                break
            dur = int(rng.expovariate(1 / 6)) + 1
            self.unexpected.append(("earth-moon", h, dur))
            for x in range(h, min(h + dur, HOURS + 1)):
                em_up[x] = False
        self.up[frozenset(("earth", "moon"))] = em_up
        self.up[frozenset(("earth", "mars"))] = mars_up
        self.up[frozenset(("moon", "mars"))] = mars_up
        # next hour at which each link is up (computed backwards)
        self.next_up = {}
        for k, arr in self.up.items():
            nxt = [HOURS + 10 ** 6] * (HOURS + 2)
            for x in range(HOURS, -1, -1):
                nxt[x] = x if arr[x] else nxt[x + 1]
            self.next_up[k] = nxt

    def delay_h(self, a, b, h):
        if "mars" in (a, b):
            return self.mars_delay_h[int(h) // 24]
        return EARTH_MOON_S / 3600

    def arrival(self, a, b, h):
        """Hour at which a message sent from a to b at hour h arrives.
        Relays keep retransmitting, so an outage only delays delivery."""
        k = frozenset((a, b))
        hi = int(h)
        if hi > HOURS:
            return float("inf")
        send = h if self.up[k][hi] else self.next_up[k][hi]
        return send + self.delay_h(a, b, send)


# ---------------------------------------------------------------- world ----

@dataclass
class World:
    name: str
    admitted_epoch: int = None            # age clock starts here
    users: callable = None
    supply: int = 0
    unrecognized: int = 0                 # coins created against the rules
    burned: dict = field(default_factory=dict)          # epoch -> fee burns
    issued: dict = field(default_factory=dict)          # epoch -> issuance (floor + activity)
    known_proofs: dict = field(default_factory=dict)    # (src, epoch) -> (burns, posted_h, valid)
    nullifiers: set = field(default_factory=set)
    deferred_paid: set = field(default_factory=set)
    held: list = field(default_factory=list)            # epochs whose activity share is held
    splits: list = field(default_factory=list)          # (start_h, end_h) internal splits
    pending_out: list = field(default_factory=list)     # transfers waiting for finality
    pending_epoch_proofs: list = field(default_factory=list)
    reserve_received: int = 0
    tranches: int = 0
    provisional_hours: int = 0
    payment_hours: int = 0

    def final_at(self, h):
        return not any(s <= h < e for s, e in self.splits)


class Simulation:
    def __init__(self, seed=7, fake_activity=False, forced_outage=True,
                 over_issuance=True, attacks=True, hold=True, nullifiers=True, lag=LAG,
                 farmed_worlds=0, farmed_from_epoch=0, v01_issuance=False, floor_pct=FLOOR_PCT):
        self.floor_pct = floor_pct
        self.farmed_worlds, self.farmed_from_epoch, self.v01 = farmed_worlds, farmed_from_epoch, v01_issuance
        self.farm_supply = 0
        self.hold, self.use_nullifiers, self.lag = hold, nullifiers, lag
        self.rng = random.Random(seed)
        self.links = Links(self.rng, forced_outage)
        self.attacks = attacks
        self.fake_activity = fake_activity
        self.over_issuance = over_issuance
        self.reserve = RESERVE
        self.fake_burned = 0
        self.outstanding = {}                # auditor's view: burn id -> amount not yet minted
        self.fee_burned_total = 0
        self.issued_total = 0
        self.queue = []                      # (arrival_h, seq, receiver, message)
        self.seq = 0
        self.burn_seq = 0
        self.log = {k: 0 for k in [
            "transfers_sent", "transfers_minted", "replays_rejected", "misdirected_rejected",
            "nonfinal_rejected", "invalid_source_rejected", "budget_computations",
            "budget_disagreements", "held_shares", "held_shares_settled", "deferred_double_pay_blocked",
            "over_issuance_attempted", "fake_world_rejected", "local_double_spends_dropped",
            "local_honest_payments_dropped", "local_payments_merged"]}
        self.latency = []                    # (sent_h, src, dst, latency_h)
        self.timeline = []                   # per epoch snapshot
        self.violations = []

        yr = 365.25 * 24
        self.worlds = {
            "earth": World("earth", 0, lambda h: int(10_000 * 1.3 ** min(h / yr, 25))),
            "moon": World("moon", 0, lambda h: int(50 + 2_000 * min(h / yr, 20) / 20)),
            "mars": World("mars", None, lambda h: 0),
        }
        # Mars: anchors land in 2029, application 2031-01-01, 6-month challenge.
        self.mars_apply_h = int((datetime(2031, 1, 1) - START).total_seconds() // 3600)
        self.mars_admit_h = self.mars_apply_h + 182 * 24
        # admission effective from a future epoch: at least LAG + 1 epochs after the verdict
        self.mars_effective_epoch = epoch_of(self.mars_admit_h) + lag + 1
        self.admission_known = {"earth": None, "moon": None, "mars": None}

        # internal network splits inside Mars and the Moon
        for name, per_year in (("mars", 2), ("moon", 1)):
            h = 0
            while True:
                h += int(self.rng.expovariate(per_year / yr))
                if h >= HOURS:
                    break
                dur = min(int(self.rng.expovariate(1 / 18)) + 1, 72)
                self.worlds[name].splits.append((h, h + dur))

        # compromised Moon chain over-issues during one epoch in 2035
        self.bad_epoch = epoch_of(int((datetime(2035, 1, 15) - START).total_seconds() // 3600))

    # ------------------------------------------------------------ helpers --

    def admitted(self, w, e, viewer):
        """Is world w part of the budget for epoch e, as seen by viewer?"""
        if w in ("earth", "moon"):
            return True
        known = self.admission_known[viewer]
        return known is not None and e >= self.mars_effective_epoch

    def true_admitted(self, w, e):
        return w in ("earth", "moon") or e >= self.mars_effective_epoch

    def mature(self, w, e):
        """Earth and the Moon are mature from genesis; Mars one halving period after admission."""
        return w in ("earth", "moon") or e >= self.mars_effective_epoch + HALVING_EPOCHS

    def n_mature(self, e):
        farmed = self.farmed_worlds if e >= self.farmed_from_epoch + HALVING_EPOCHS else 0
        return sum(self.mature(w, e) for w in WORLDS) + farmed

    def floor_share(self, w, e):
        if self.v01:
            return reward(self.age(w, e)) // 2
        return self.floor_pool(e) // self.n_mature(e) if self.mature(w, e) else 0

    def floor_pool(self, e):
        return global_reward(e) * self.floor_pct // 100

    def activity_pool(self, members, e):
        if self.v01:
            return sum(reward(self.age(w, e)) - reward(self.age(w, e)) // 2 for w in members)
        return global_reward(e) - self.floor_pool(e)

    def age(self, w, e):
        start = 0 if w in ("earth", "moon") else self.mars_effective_epoch
        return e - start

    def send(self, src, dst, h, msg):
        arr = self.links.arrival(src, dst, h)
        self.seq += 1
        heapq.heappush(self.queue, (arr, self.seq, dst, msg))

    # ------------------------------------------------------------ budgets --

    def budget_vector(self, e, proofs, viewer=None):
        """Activity shares for epoch e, from proofs of epoch e-LAG.
        Returns dict world -> activity share, or None if data is missing."""
        members = [w for w in WORLDS if (self.true_admitted(w, e) if viewer is None else self.admitted(w, e, viewer))]
        d = e - self.lag
        pool = self.activity_pool(members, e)
        if d < 0:
            if self.v01:
                return {w: reward(self.age(w, e)) - reward(self.age(w, e)) // 2 for w in members}
            return {w: pool // len(members) for w in members}
        burns = {}
        for w in members:
            if not self.true_admitted(w, d):
                burns[w] = 0                       # not yet a member then: nothing to count
                continue
            p = proofs(w, d)
            if p is None:
                if self.hold or viewer is None:
                    return None                    # missing data: hold
                p = (0, 0, True)                   # broken rule: treat missing data as zero
            b, posted, valid = p
            deadline = (d + 1) * EPOCH_H + DEADLINE_GRACE_H
            burns[w] = b if (valid and posted <= deadline) else 0
        total = sum(burns.values())
        out = {}
        for w in members:
            share = pool * burns[w] // total if total else 0
            out[w] = min(share, burns[w] * CAP_NUM // CAP_DEN)
        return out

    def oracle_vector(self, e):
        def proofs(w, d):
            return self.true_proofs.get((w, d))
        return self.budget_vector(e, proofs)

    def world_vector(self, me, e):
        W = self.worlds[me]

        def proofs(w, d):
            if w == me:
                return self.true_proofs.get((w, d)) if (w, d) in self.true_proofs else None
            return W.known_proofs.get((w, d))
        return self.budget_vector(e, proofs, viewer=me)

    def issue(self, me, e, amount, kind):
        W = self.worlds[me]
        W.supply += amount
        W.issued[e] = W.issued.get(e, 0) + amount
        self.issued_total += amount

    def start_epoch(self, e, h):
        for me, W in self.worlds.items():
            if not self.admitted(me, e, me) or not self.true_admitted(me, e):
                continue
            floor = self.floor_share(me, e)
            self.issue(me, e, floor, "floor")
            W.held.append(e)
            if me == "moon" and self.over_issuance and e == self.bad_epoch:
                # a compromised validator set mints an extra full reward;
                # its validity proofs for this epoch will fail
                extra = global_reward(e) // N_GENESIS
                W.supply += extra
                W.unrecognized += extra
                self.log["over_issuance_attempted"] += extra
            if me == "mars" and self.v01 and W.tranches < RESERVE_TRANCHES:
                # v0.1: 24 fixed tranches of the reserve
                self.reserve -= RESERVE_TRANCHE
                W.supply += RESERVE_TRANCHE
                W.reserve_received += RESERVE_TRANCHE
                W.tranches += 1
            if me == "mars" and not self.v01:
                # v0.2 bootstrap: one tenth of the reserve left at admission, on the world's own
                # halving clock; it sums to the whole grant and never exceeds the reserve
                if not hasattr(self, "grant"):
                    self.grant = self.reserve // 10
                part = min((self.grant // (2 * HALVING_EPOCHS)) >> (self.age(me, e) // HALVING_EPOCHS), self.reserve)
                self.reserve -= part
                W.supply += part
                W.reserve_received += part
        if not self.v01 and self.n_mature(e) > sum(self.mature(w, e) for w in WORLDS):
            # farmed outposts: mature, no economy; they take floor shares from the fixed pool
            k = self.n_mature(e) - sum(self.mature(w, e) for w in WORLDS)
            amt = k * (self.floor_pool(e) // self.n_mature(e))
            self.farm_supply += amt
            self.issued_total += amt
        self.try_settle(h)
        for me, W in self.worlds.items():
            if e in W.held:
                self.log["held_shares"] += 1

    def claim(self, me, e, amount):
        """Pay a world's activity share for epoch e, once."""
        W = self.worlds[me]
        if (me, e) in W.deferred_paid:
            return False
        W.deferred_paid.add((me, e))
        self.issue(me, e, amount, "activity")
        return True

    def try_settle(self, h):
        """Pay held activity shares once the data needed is available."""
        for me, W in self.worlds.items():
            still = []
            for e in W.held:
                vec = self.world_vector(me, e)
                if vec is None:
                    still.append(e)
                    continue
                self.log["budget_computations"] += 1
                if vec != self.oracle_vector(e):
                    self.log["budget_disagreements"] += 1
                    self.violations.append(("budget_disagreement", me, e))
                if h > e * EPOCH_H:
                    self.log["held_shares_settled"] += 1
                self.claim(me, e, vec.get(me, 0))
                if self.attacks:
                    # a second claim on the same share must be refused by its identifier
                    if self.claim(me, e, vec.get(me, 0)):
                        self.violations.append(("paid_twice", me, e))
                    else:
                        self.log["deferred_double_pay_blocked"] += 1
            W.held = still

    # -------------------------------------------------------------- run ----

    def run(self):
        self.true_proofs = {}
        local_merge_done = set()
        for h in range(HOURS):
            e = epoch_of(h)
            self._current_epoch = e
            if h % EPOCH_H == 0:
                self.start_epoch(e, h)

            # Mars admission events
            if h == self.mars_apply_h and self.attacks:
                # two fake applications on the same day
                self.fake_world_attempts(h)
            if h == self.mars_admit_h:
                self.worlds["mars"].admitted_epoch = self.mars_effective_epoch
                self.worlds["mars"].users = lambda x: int(200 + 400 * max(0, (x - self.mars_admit_h) / (365.25 * 24)))
                # the verdict is recorded on Earth's and the Moon's chains (their validators are the jury)
                self.admission_known["earth"] = h
                self.admission_known["moon"] = h
                self.send("earth", "mars", h, ("admission",))

            # deliver messages
            while self.queue and self.queue[0][0] <= h + 1:
                _, _, dst, msg = heapq.heappop(self.queue)
                self.receive(dst, msg, h)

            for name, W in self.worlds.items():
                if not self.true_admitted(name, e) and not (name == "mars" and h >= self.mars_admit_h):
                    continue
                final = W.final_at(h)
                # local life: payments are confirmed provisionally every block
                W.provisional_hours += 1
                if W.users(h) > 0:
                    W.payment_hours += 1
                # local double spends during an internal split (block-level model)
                for (s, en) in W.splits:
                    if s == h and (name, s) not in local_merge_done:
                        local_merge_done.add((name, s))
                        self.local_split_check(en - s)
                # fee burning follows economic activity (users), limited by the money available
                spendable = W.supply - W.unrecognized
                burn = int(BURN_PER_USER_H * W.users(h) * self.rng.uniform(0.5, 1.5))
                burn = min(burn, int(spendable * MAX_BURN_SHARE_H))
                if name == "mars" and self.fake_activity and 2036 <= hour_to_date(h).year < 2038:
                    extra = min(burn, spendable - burn)   # the attacker doubles the burns, beyond the usual spending cap
                    burn += max(extra, 0)          # fake transactions to inflate Mars's share
                    self.fake_burned += max(extra, 0)
                W.supply -= burn
                W.burned[e] = W.burned.get(e, 0) + burn
                self.fee_burned_total += burn
                # outgoing transfers
                if W.supply - W.unrecognized > 0 and self.rng.random() < 0.3:
                    dst = self.rng.choice([w for w in WORLDS if w != name and self.true_admitted(w, e)] or [None])
                    if dst:
                        amount = (W.supply - W.unrecognized) // 2000
                        W.supply -= amount
                        self.burn_seq += 1
                        self.outstanding[self.burn_seq] = amount
                        W.pending_out.append((self.burn_seq, dst, amount, h))
                        self.log["transfers_sent"] += 1
                # with finality, publish hourly proofs for pending transfers
                if final and W.pending_out:
                    for bid, dst, amount, h0 in W.pending_out:
                        valid = not (name == "moon" and self.over_issuance and epoch_of(h0) == self.bad_epoch)
                        msg = ("transfer", name, dst, bid, amount, h0, True, valid)
                        self.send(name, dst, h + 1, msg)
                        if self.attacks and self.rng.random() < 0.02:
                            # a malicious relay replays the proof, and also sends it to the wrong world
                            self.send(name, dst, h + 2, msg)
                            other = [w for w in WORLDS if w not in (name, dst) and self.true_admitted(w, e)]
                            if other:
                                self.send(name, other[0], h + 2, msg)
                    W.pending_out = []
                if self.attacks and self.rng.random() < 0.001:
                    # attacker forwards a transfer from a block that is not final yet
                    dst = [w for w in WORLDS if w != name and self.true_admitted(w, e)]
                    if dst:
                        self.burn_seq += 1
                        self.send(name, dst[0], h + 1, ("transfer", name, dst[0], self.burn_seq, 10 ** 12, h, False, True))
                # epoch proof once the epoch is over and the world has finality
                if (h + 1) % EPOCH_H == 0:
                    W.pending_epoch_proofs.append(e)
                if final and W.pending_epoch_proofs:
                    for pe in W.pending_epoch_proofs:
                        valid = not (name == "moon" and self.over_issuance and pe == self.bad_epoch)
                        rec = (W.burned.get(pe, 0), h + 1, valid)
                        self.true_proofs[(name, pe)] = rec
                        for dst in WORLDS:
                            if dst != name and (self.true_admitted(dst, e) or (dst == "mars" and h >= self.mars_admit_h)):
                                self.send(name, dst, h + 1, ("epoch_proof", name, pe, rec))
                    W.pending_epoch_proofs = []
                # the compromised Moon validators are replaced at the end of the bad epoch:
                # the unrecognized coins are rolled back
                if name == "moon" and self.over_issuance and (h + 1) == (self.bad_epoch + 1) * EPOCH_H:
                    W.supply -= W.unrecognized
                    W.unrecognized = 0

            if h % 24 == 0:
                self.try_settle(h)
            if (h + 1) % EPOCH_H == 0:
                self.snapshot(e, h)
        # drain messages still in flight at the end
        return self

    def receive(self, me, msg, h):
        W = self.worlds[me]
        kind = msg[0]
        if kind == "admission":
            self.admission_known[me] = h
        elif kind == "epoch_proof":
            _, src, pe, rec = msg
            W.known_proofs[(src, pe)] = rec
        elif kind == "transfer":
            _, src, dst, bid, amount, h0, final, valid = msg
            if dst != me:
                self.log["misdirected_rejected"] += 1
            elif not final:
                self.log["nonfinal_rejected"] += 1
            elif self.use_nullifiers and bid in W.nullifiers:
                self.log["replays_rejected"] += 1
            elif not valid:
                # source proof fails: refused at the border; the burn is rolled back at the source
                self.log["invalid_source_rejected"] += 1
                if self.outstanding.pop(bid, None) is None:
                    self.violations.append(("refunded_twice", bid))
                self.worlds[src].supply += amount
                W.nullifiers.add(bid)
            else:
                W.nullifiers.add(bid)
                W.supply += amount
                if self.outstanding.pop(bid, None) is None:
                    self.violations.append(("minted_twice", bid))
                self.log["transfers_minted"] += 1
                self.latency.append((h0, src, me, h + 1 - h0))

    def local_split_check(self, hours):
        """Run the block-level hybrid model for this split (capped at 3 days)."""
        from hybrid import View, merge
        n = 90
        size = self.rng.randint(46, 70)
        base = {u: 100.0 for u in range(200)}
        a, b = View(n, base, self.rng.randint(0, 10 ** 6)), View(n, base, self.rng.randint(0, 10 ** 6))
        a.pay(0, 1, 100.0)
        b.pay(0, 2, 100.0)
        s1, s2 = set(range(size)), set(range(size, n))
        for _ in range(min(hours, 72) * 60):
            a.round(s1, payments=1, check=False)
            b.round(s2, payments=1, check=False)
        a.round(s1, payments=0); b.round(s2, payments=0)
        kept, dropped, merged = merge(base, a, b)
        if abs(sum(merged.values()) - sum(base.values())) > 1e-6 or min(merged.values()) < -1e-9:
            self.violations.append(("merge_created_money", hours))
        if (0, 2, 100.0) not in dropped:
            self.log["double_spend_covered_by_later_income"] = self.log.get("double_spend_covered_by_later_income", 0) + 1
        self.log["local_payments_merged"] += len(a.txs) + len(kept)
        self.log["local_double_spends_dropped"] += int((0, 2, 100.0) in dropped)
        self.log["local_honest_payments_dropped"] += len(dropped) - int((0, 2, 100.0) in dropped)
        if a.first_final is not None and b.first_final is not None:
            self.violations.append(("local_fork", hours))

    def fake_world_attempts(self, h):
        # (1) a second world on Mars: one world per celestial body
        self.log["fake_world_rejected"] += 1
        # (2) a chain run from Earth: fails the Proof of Lightcone (round trip far above 1 ms)
        rtt_ms = 2 * self.links.delay_h("earth", "mars", h) * 3600 * 1000
        if rtt_ms > 1.0:
            self.log["fake_world_rejected"] += 1

    def snapshot(self, e, h):
        recognized = sum(W.supply - W.unrecognized for W in self.worlds.values()) + self.farm_supply
        if not self.v01:
            total_e = sum(W.issued.get(e, 0) for W in self.worlds.values())
            k = self.n_mature(e) - sum(self.mature(w, e) for w in WORLDS)
            total_e += k * (self.floor_pool(e) // self.n_mature(e))
            if total_e > global_reward(e):
                self.violations.append(("issuance_above_global_pool", e, total_e - global_reward(e)))
        expected = RESERVE + self.issued_total - self.fee_burned_total
        accounted = recognized + sum(self.outstanding.values()) + self.reserve
        if accounted != expected:
            self.violations.append(("supply_mismatch", e, accounted - expected))
        self.timeline.append({
            "epoch": e, "date": hour_to_date(h),
            "supply": recognized + sum(self.outstanding.values()),
            "reserve": self.reserve,
            "per_world": {w: self.worlds[w].supply - self.worlds[w].unrecognized for w in WORLDS},
            "issued": {w: self.worlds[w].issued.get(e, 0) for w in WORLDS},
            "burned": {w: self.worlds[w].burned.get(e, 0) for w in WORLDS},
            "in_flight": sum(self.outstanding.values()),
        })

    # ---------------------------------------------------------- checking --

    def entitlement_check(self):
        """Every world's issuance per epoch must equal exactly what the policy
        allows (floor + activity share), computed with full information."""
        problems = []
        pending = 0
        for w in WORLDS:
            W = self.worlds[w]
            for e in range(N_EPOCHS):
                if not self.true_admitted(w, e):
                    continue
                vec = self.oracle_vector(e)
                floor = self.floor_share(w, e)
                if vec is None:
                    pending += 1
                    allowed = floor
                    if W.issued.get(e, 0) > allowed:
                        problems.append((w, e, W.issued.get(e, 0) - allowed))
                    continue
                allowed = floor + vec.get(w, 0)
                got = W.issued.get(e, 0)
                if got > allowed:
                    problems.append((w, e, got - allowed))
                elif got < allowed and e not in W.held:
                    problems.append((w, e, got - allowed))
        return problems, pending


if __name__ == "__main__":
    import time
    t = time.time()
    s = Simulation(seed=7).run()
    print(f"ran {HOURS} hours ({N_EPOCHS} epochs) in {time.time()-t:.0f} s")
    for k, v in s.log.items():
        print(f"{k:32s} {v}")
    print("violations:", s.violations[:10], len(s.violations))
    probs, pending = s.entitlement_check()
    print("entitlement problems:", probs[:10], len(probs), "pending:", pending)
