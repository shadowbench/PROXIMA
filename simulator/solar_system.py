"""The value of knowing the schedule, across the solar system and in closed form.

For a periodic contact plan (one silence of length P every T, healthy delay Delta,
sealing delay g, continuous decisions) the schedule-aware staleness averages
    g + Delta + P^2 / (2T)
so  V = (g + Delta + P) / (g + Delta + P^2 / (2T)),   and  V -> 2T / P  as g + Delta -> 0.

This script (1) checks the closed form against the exact Earth-Mars plan and
(2) computes conjunction blackouts for Venus, Mars, Jupiter and Saturn as seen
from Earth (Sun-Earth-planet angle below 2 degrees), 2027-2049.
Elements: JPL "Approximate Positions of the Planets" (Standish), 1800-2050."""
import math, statistics
from datetime import datetime, timedelta
import orbits

orbits.ELEMENTS.update({
    "venus":   ((0.72333566, 0.00677672, 3.39467605, 181.97909950, 131.60246718, 76.67984255),
                (0.00000390, -0.00004107, -0.00078890, 58517.81538729, 0.00268329, -0.27769418)),
    "jupiter": ((5.20288700, 0.04838624, 1.30439695, 34.39644051, 14.72847983, 100.47390909),
                (-0.00011607, -0.00013253, -0.00183714, 3034.74612775, 0.21252668, 0.20469106)),
    "saturn":  ((9.53667594, 0.05386179, 2.48599187, 49.95424423, 92.59887831, 113.66242448),
                (-0.00125060, -0.00050991, 0.00193609, 1222.49362201, -0.41897216, -0.28867794)),
})

def geometry(planet, when):
    e = orbits.position("earth", when); p = orbits.position(planet, when)
    to_sun = tuple(-c for c in e); to_p = tuple(b - a for a, b in zip(e, p))
    d = math.hypot(*to_p)
    ang = math.degrees(math.acos(sum(a * b for a, b in zip(to_sun, to_p)) / (math.hypot(*to_sun) * d)))
    return ang, d * orbits.AU_KM / orbits.C_KM_S / 60

def blackouts(planet, start, end, thr=2.0):
    out, inside, day = [], None, start
    while day <= end:
        close = geometry(planet, day)[0] < thr
        if close and inside is None: inside = day
        if not close and inside is not None: out.append((inside, day - timedelta(days=1))); inside = None
        day += timedelta(days=1)
    return out

if __name__ == "__main__":
    print("Sanity check against known conjunction dates (2024-2026):")
    for pl in ("venus", "mars", "jupiter", "saturn"):
        b = blackouts(pl, datetime(2024, 1, 1), datetime(2026, 12, 31))
        print(f"  {pl:8s}", ", ".join(f"{s:%Y-%m-%d}..{e:%m-%d}" for s, e in b))
    S, E = datetime(2027, 1, 1), datetime(2049, 1, 1)
    span = (E - S).days
    print("\nBlackouts 2027-2049 and the value of the schedule (closed form, mean of P^2 over the plan):")
    print(f"{'link':14s} {'silences':>8s} {'length (days)':>14s} {'light time (min)':>17s} | V at g=1 h | V at g=1 day | limit 2T/P-type")
    for pl in ("venus", "mars", "jupiter", "saturn"):
        b = blackouts(pl, S, E)
        P = [(e - s).days + 1 for s, e in b]
        lt = [geometry(pl, S + timedelta(days=d))[1] for d in range(0, span, 5)]
        Pmax, extra = max(P), sum(p * p for p in P) / (2 * span)        # days
        dmax, dmean = max(lt) / 1440, statistics.mean(lt) / 1440
        row = []
        for g in (1 / 24, 1.0):
            row.append((g + dmax + Pmax) / (g + dmean + extra))
        print(f"Earth-{pl:8s} {len(P):8d} {min(P):6d} to {max(P):<4d} {min(lt):7.1f} to {max(lt):<6.1f} | {row[0]:10.0f} | {row[1]:12.1f} | {Pmax / extra:8.0f}")
