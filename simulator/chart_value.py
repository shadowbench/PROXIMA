import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt, matplotlib.dates as mdates
from datetime import timedelta
from value_of_schedule import run, START, CONJ

obl, ages = run(timedelta(hours=1), timedelta(hours=1))
t0 = START + timedelta(days=60)
days = {}
for i, a in enumerate(ages):
    d = (t0 + timedelta(hours=i)).date()
    days.setdefault(d, []).append(a)
xs = sorted(days); ys = [max(days[d]) * 24 for d in xs]
fig, ax = plt.subplots(figsize=(11, 4.4), dpi=150)
for s in ax.spines.values(): s.set_visible(False)
ax.grid(axis="y", color="#e6e6e6", lw=0.8); ax.set_axisbelow(True); ax.tick_params(colors="#666666", length=0)
ax.axhline(obl * 24, color="#999999", lw=1.5, ls=(0, (4, 3)))
ax.text(xs[5], obl * 24 * 1.25, f"Without the schedule: {obl:.1f} days, every hour of every day", color="#444444", fontsize=9)
ax.plot(xs, ys, color="#257de0", lw=1.6)
ax.set_yscale("log"); ax.set_ylim(0.8, 1500)
ax.set_yticks([1, 6, 24, 24*7, 24*17]); ax.set_yticklabels(["1 h", "6 h", "1 day", "1 week", "17 days"])
ax.yaxis.set_minor_locator(matplotlib.ticker.NullLocator())
ax.xaxis.set_major_locator(mdates.YearLocator(2)); ax.xaxis.set_major_formatter(mdates.DateFormatter("%Y"))
ax.set_ylabel("Age of the data used (log scale)", color="#666666")
fig.text(0.012, 0.965, "Knowing the schedule makes Earth–Mars decisions 96 times fresher on average", color="#191919", fontsize=13, fontweight="bold", va="top")
fig.text(0.012, 0.895, "Hourly decisions, 2027–2049. Blue: oldest data used each day with the schedule-aware rule; it rises only around the ten solar conjunctions.", color="#666666", fontsize=9, va="top")
fig.tight_layout(rect=(0, 0, 1, 0.84)); fig.savefig("chart_value_of_schedule.png"); print("ok")
