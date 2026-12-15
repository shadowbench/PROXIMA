import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import matplotlib.dates as mdates
from datetime import datetime, timedelta
from orbits import light_time_minutes, blackouts

start, end = datetime(2027, 1, 1), datetime(2047, 1, 1)
days = [start + timedelta(days=i) for i in range((end - start).days)]
lt = [light_time_minutes(d) for d in days]

fig, ax = plt.subplots(figsize=(11, 4.2), dpi=150)
for s in ax.spines.values(): s.set_visible(False)
ax.grid(axis="y", color="#e6e6e6", lw=0.8); ax.set_axisbelow(True)
for i, (s, e) in enumerate(blackouts(start, end)):
    ax.axvspan(s, e + timedelta(days=1), color="#191919", alpha=0.30, lw=0)
ax.plot(days, lt, color="#257de0", lw=2)
ax.set_ylim(0, 24); ax.set_xlim(start, end)
ax.set_ylabel("One-way light time (minutes)", color="#666666")
ax.tick_params(colors="#666666", length=0)
ax.xaxis.set_major_locator(mdates.YearLocator(2)); ax.xaxis.set_major_formatter(mdates.DateFormatter("%Y"))
fig.text(0.012, 0.955, "Earth–Mars light delay, 2027–2046", color="#191919", fontsize=13, fontweight="bold", va="top")
fig.text(0.012, 0.885, "Grey bands: solar conjunction blackouts (Mars within 2° of the Sun as seen from Earth)",
        color="#666666", fontsize=9, va="top")
fig.tight_layout(rect=(0,0,1,0.84))
fig.savefig("light_delay_2027_2046.png")
