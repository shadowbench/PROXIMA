"""The value of knowing when you will be silent: data age with and without the
schedule, Earth-Mars 2027-2049. Daily and hourly decisions, several sealing delays g."""
from datetime import datetime, timedelta
from orbits import blackouts, light_time_minutes
import bisect, statistics

START, END = datetime(2027, 1, 1), datetime(2049, 1, 1)
CONJ = blackouts(START, END)
STARTS = [a for a, b in CONJ]
days = (END - START).days + 2
LIGHT = [light_time_minutes(START + timedelta(days=d)) for d in range(days)]   # minutes, per day

def deadline(t):
    """Latest guaranteed arrival (Earth<->Mars) of a message sent at t."""
    i = bisect.bisect_right(STARTS, t) - 1
    if i >= 0:
        a, b = CONJ[i]
        if t <= b + timedelta(days=1):
            t = b + timedelta(days=1)
    return t + timedelta(minutes=LIGHT[(t - START).days])

def run(step, g, warmup=timedelta(days=60)):
    P = max((b - a).days + 1 for a, b in CONJ)
    oblivious = g + timedelta(minutes=max(LIGHT)) + timedelta(days=P)
    ages, t = [], START + warmup
    theta = t - oblivious
    while t < END:
        theta = max(theta, t - oblivious)          # never older than the oblivious cutoff
        while deadline(theta + step + g) <= t:      # advance to the freshest guaranteed cutoff
            theta += step
        ages.append((t - theta).total_seconds() / 86400)
        t += step
    return oblivious.total_seconds() / 86400, ages

if __name__ == "__main__":
    for label, step, g in (("daily decisions, g = 7 days", timedelta(days=1), timedelta(days=7)),
                           ("daily decisions, g = 1 day", timedelta(days=1), timedelta(days=1)),
                           ("hourly decisions, g = 1 hour", timedelta(hours=1), timedelta(hours=1))):
        obl, ages = run(step, g)
        avg = statistics.mean(ages)
        print(f"{label:30s}: oblivious {obl:5.1f} d always | schedule-aware average {avg:5.2f} d, "
              f"median {statistics.median(ages):5.2f} d, max {max(ages):5.1f} d | value of the schedule {obl/avg:5.1f}x")
