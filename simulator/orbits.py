"""
Proxima simulator - step 1: time, orbits and light delays.

Computes where Earth and Mars are on any date using Kepler's laws,
then derives the one-way light time between them and the dates of
solar conjunction (when the Sun blocks communication).

Orbital elements: JPL "Approximate Positions of the Planets"
(Standish), valid 1800-2050, mean ecliptic and equinox of J2000.
"""

import math
from datetime import datetime, timedelta

AU_KM = 149_597_870.7          # one astronomical unit, in km
C_KM_S = 299_792.458           # speed of light, km/s
EARTH_MOON_LIGHT_S = 1.28      # average one-way light time Earth-Moon

# Keplerian elements at J2000 and their rates per century:
# a (AU), e, I (deg), L (deg), long. perihelion (deg), long. node (deg)
ELEMENTS = {
    "earth": ((1.00000261, 0.01671123, -0.00001531, 100.46457166, 102.93768193, 0.0),
              (0.00000562, -0.00004392, -0.01294668, 35999.37244981, 0.32327364, 0.0)),
    "mars":  ((1.52371034, 0.09339410, 1.84969142, -4.55343205, -23.94362959, 49.55953891),
              (0.00001847, 0.00007882, -0.00813131, 19140.30268499, 0.44441088, -0.29257343)),
}

J2000 = datetime(2000, 1, 1, 12, 0, 0)


def solve_kepler(M, e):
    """Solve Kepler's equation M = E - e*sin(E) for E (radians), by Newton's method."""
    E = M + e * math.sin(M)
    for _ in range(10):
        E -= (E - e * math.sin(E) - M) / (1 - e * math.cos(E))
    return E


def position(planet, when):
    """Heliocentric ecliptic position (x, y, z) in AU on a given date."""
    T = (when - J2000).total_seconds() / (86400 * 36525)   # centuries since J2000
    base, rate = ELEMENTS[planet]
    a, e, I, L, w_bar, node = (b + r * T for b, r in zip(base, rate))
    w = math.radians(w_bar - node)                          # argument of perihelion
    M = math.radians((L - w_bar + 180) % 360 - 180)         # mean anomaly
    E = solve_kepler(M, e)
    # position in the orbit's own plane
    xp = a * (math.cos(E) - e)
    yp = a * math.sqrt(1 - e * e) * math.sin(E)
    # rotate into the ecliptic frame
    I, node = math.radians(I), math.radians(node)
    cw, sw, cO, sO, cI, sI = math.cos(w), math.sin(w), math.cos(node), math.sin(node), math.cos(I), math.sin(I)
    x = (cw * cO - sw * sO * cI) * xp + (-sw * cO - cw * sO * cI) * yp
    y = (cw * sO + sw * cO * cI) * xp + (-sw * sO + cw * cO * cI) * yp
    z = (sw * sI) * xp + (cw * sI) * yp
    return x, y, z


def light_time_minutes(when):
    """One-way light time Earth-Mars in minutes."""
    ex, ey, ez = position("earth", when)
    mx, my, mz = position("mars", when)
    d_au = math.dist((ex, ey, ez), (mx, my, mz))
    return d_au * AU_KM / C_KM_S / 60


def sun_angle_deg(when):
    """Angle between the Sun and Mars as seen from Earth (degrees).
    Near zero, Mars is behind the Sun: solar conjunction."""
    ex, ey, ez = position("earth", when)
    mx, my, mz = position("mars", when)
    to_sun = (-ex, -ey, -ez)
    to_mars = (mx - ex, my - ey, mz - ez)
    dot = sum(a * b for a, b in zip(to_sun, to_mars))
    return math.degrees(math.acos(dot / (math.hypot(*to_sun) * math.hypot(*to_mars))))


def blackouts(start, end, threshold_deg=2.0):
    """Periods when Mars is within threshold_deg of the Sun as seen from Earth."""
    periods, inside, day = [], None, start
    while day <= end:
        close = sun_angle_deg(day) < threshold_deg
        if close and inside is None:
            inside = day
        if not close and inside is not None:
            periods.append((inside, day - timedelta(days=1)))
            inside = None
        day += timedelta(days=1)
    return periods


if __name__ == "__main__":
    start, end = datetime(2027, 1, 1), datetime(2047, 1, 1)
    days = [start + timedelta(days=i) for i in range((end - start).days)]
    lt = [light_time_minutes(d) for d in days]
    print(f"Earth-Mars light time, 2027-2046: min {min(lt):.1f} min, max {max(lt):.1f} min")
    print("Check against known past conjunctions:")
    for s, e in blackouts(datetime(2021, 1, 1), datetime(2026, 12, 31)):
        print(f"  {s:%Y-%m-%d} to {e:%Y-%m-%d} ({(e - s).days + 1} days)")
    print("Predicted blackouts, 2027-2046:")
    for s, e in blackouts(start, end):
        print(f"  {s:%Y-%m-%d} to {e:%Y-%m-%d} ({(e - s).days + 1} days)")
