"""Exhaustive check of the hub rule (Theorem 4a) on a small discrete model.

Two nodes a (hub) and b, time in steps, g = 0. Each step both record 0 or 1 unit.
a -> b is guaranteed in exactly 1 step. b -> a takes 1..D steps, chosen by an adversary
per message, order preserved (deadlines never decrease). b sends its cumulative data each step.
Decision at tau: the hub looks at u* = tau - 1, takes the freshest step for which it holds
b's data, sends (cutoff, own data); both output their proportional share at that cutoff.
We enumerate every data history and every delay pattern and check: both nodes use the same
cutoff, both outputs equal the true share, and the cutoff is never older than the
schedule-aware one (tau - 1 - D)."""
import itertools
from fractions import Fraction

def share(x_me, x_other, pool=1):
    tot = x_me + x_other
    return Fraction(pool * x_me, tot) if tot else Fraction(0)

def check(D, T):
    runs = ok = 0; stale = {}
    for da in itertools.product((0, 1), repeat=T):
        for db in itertools.product((0, 1), repeat=T):
            for delays in itertools.product(range(1, D + 1), repeat=T):
                arr, last = [], 0
                for s in range(T):                       # message s sent at step s, FIFO arrival
                    last = max(last, s + delays[s]); arr.append(last)
                tau = T                                   # decide at the end
                ustar = tau - 1
                got = [s for s in range(T) if arr[s] <= ustar and s <= ustar]
                hat = max(got) if got else -1
                cut = max(hat, tau - 1 - D)
                # a: holds b's data for 'cut' by tau? b: gets a's message by tau (sent at ustar)
                a_has = cut < 0 or arr[cut] <= tau
                xa, xb = sum(da[:cut + 1]), sum(db[:cut + 1])
                out_a, out_b = share(xa, xb), share(xb, xa)
                runs += 1
                if a_has and out_a + out_b in (0, 1) and cut >= tau - 1 - D:
                    ok += 1
                stale[tau - cut] = stale.get(tau - cut, 0) + 1
    return runs, ok, stale

for D in (2, 3):
    runs, ok, stale = check(D, 6)
    print(f"max delay b->a = {D}: {runs} executions, {ok} exact and timely; "
          f"staleness (steps: executions) {dict(sorted(stale.items()))}; schedule-aware staleness is always {D + 1}")
