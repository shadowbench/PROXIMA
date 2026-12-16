"""Freshness against lateness: what an oblivious protocol can do if it may hold.

An 'optimistic' oblivious protocol uses a fixed margin m: cutoff = tau - g - Delta_max - m,
and holds the data-dependent part whenever the data has not arrived. Earth-Mars, 2027-2049,
hourly decisions, g = 1 hour. For each m: staleness (constant), share of decisions that are
late, and how late. The schedule-aware rule is never late."""
from datetime import timedelta
import statistics
from value_of_schedule import START, END, CONJ, LIGHT, deadline, run

g = step = timedelta(hours=1)
dmax = timedelta(minutes=max(LIGHT))
obl, aware = run(step, g)
print(f"schedule-aware rule : staleness average {statistics.mean(aware)*24:6.1f} h, late decisions 0.00%")
for m_days in (0, 1, 3, 7, 12, 17.0):
    m = timedelta(days=m_days)
    t, late, n, waits = START + timedelta(days=60), 0, 0, []
    while t < END:
        arrive = deadline(t - dmax - m)          # data sealed at t - dmax - m, worst-case arrival
        n += 1
        if arrive > t:
            late += 1; waits.append((arrive - t).total_seconds() / 86400)
        t += step
    stale = (g + dmax + m).total_seconds() / 3600
    print(f"oblivious, margin {m_days:4.0f} d: staleness always  {stale:6.1f} h, late decisions {late/n*100:4.2f}%"
          + (f", late by {statistics.mean(waits):.1f} days on average, {max(waits):.1f} at most" if waits else ""))
