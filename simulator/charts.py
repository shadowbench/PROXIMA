import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
import matplotlib.dates as mdates
import matplotlib.ticker
from datetime import timedelta
from sim import Simulation, hour_to_date, EPOCH_H

s = Simulation(seed=7).run()
C = {"earth": "#257de0", "moon": "#f47230", "mars": "#00b894"}
LABEL = {"earth": "Earth", "moon": "Moon", "mars": "Mars"}
TXT, SUB, GRID = "#191919", "#666666", "#e6e6e6"

def frame(title, subtitle, h=4.2):
    fig, ax = plt.subplots(figsize=(11, h), dpi=150)
    for sp in ax.spines.values(): sp.set_visible(False)
    ax.grid(axis="y", color=GRID, lw=0.8); ax.set_axisbelow(True)
    ax.tick_params(colors=SUB, length=0)
    fig.text(0.012, 0.965, title, color=TXT, fontsize=13, fontweight="bold", va="top")
    fig.text(0.012, 0.895, subtitle, color=SUB, fontsize=9, va="top")
    ax.xaxis.set_major_locator(mdates.YearLocator(2)); ax.xaxis.set_major_formatter(mdates.DateFormatter("%Y"))
    return fig, ax

dates = [t["date"] for t in s.timeline]

# 1. issuance per epoch by world
fig, ax = frame("New PXA issued per 30-day epoch, by world",
                "One global pool halves every 4.27 years. Mars, admitted in 2031, earns its activity share at once and joins the equal floor in 2036, once mature. Its bootstrap grant from the reserve is not shown.")
for w in ("earth", "moon", "mars"):
    ys = [t["issued"][w] / 1e8 / 1000 if (w != "mars" or t["epoch"] >= s.mars_effective_epoch) else None for t in s.timeline]
    ax.plot(dates, [float("nan") if y is None else y for y in ys], color=C[w], lw=2, label=LABEL[w])
ax.set_ylabel("Thousand PXA per epoch", color=SUB); ax.set_ylim(0, 55)
ax.legend(frameon=False, loc="upper right", labelcolor=TXT)
fig.tight_layout(rect=(0, 0, 0.97, 0.84)); fig.savefig("chart_issuance.png")

# 2. total supply
fig, ax = frame("Total PXA in circulation",
                "Recognized supply on all worlds plus transfers in flight. Grows fast early, then shrinks from about 2040 as fee burning exceeds the falling issuance.")
ax.plot(dates, [t["supply"] / 1e8 / 1e6 for t in s.timeline], color=C["earth"], lw=2)
md = hour_to_date(s.mars_effective_epoch * EPOCH_H)
ax.axvline(md, color=SUB, lw=1, ls=(0, (3, 3)))
ax.text(md, ax.get_ylim()[1] * 0.97, "  Mars admitted", color=SUB, fontsize=9, va="top")
ax.set_ylabel("Million PXA", color=SUB)
fig.tight_layout(rect=(0, 0, 1, 0.84)); fig.savefig("chart_supply.png")

# 3. Earth-Mars transfer latency
fig, ax = frame("How long an Earth–Mars transfer takes, 2031–2049",
                "Each dot is one transfer (1 in 5 shown). Grey bands: scheduled solar conjunctions. Red band: forced 50-day unexpected outage in 2037.", h=4.6)
for a, b in s.links.conjunctions:
    ax.axvspan(a, b + timedelta(days=1), color="#191919", alpha=0.18, lw=0)
for who, h0, dur in s.links.unexpected:
    if dur >= 50 * 24:
        ax.axvspan(hour_to_date(h0), hour_to_date(h0 + dur), color="#ec4647", alpha=0.18, lw=0)
pts = [(hour_to_date(h0), L / 24) for i, (h0, src, dst, L) in enumerate(s.latency) if {src, dst} == {"earth", "mars"} and i % 5 == 0]
ax.scatter([p[0] for p in pts], [p[1] for p in pts], s=4, color=C["mars"], alpha=0.5, lw=0)
ax.set_yscale("log"); ax.set_ylabel("Days until minted (log scale)", color=SUB)
ax.set_xlim(hour_to_date(s.mars_effective_epoch * EPOCH_H - EPOCH_H), dates[-1])
ax.set_ylim(1 / 24, 80)
ax.set_yticks([1 / 24, 2 / 24, 6 / 24, 1, 10, 50]); ax.set_yticklabels(["1 h", "2 h", "6 h", "1 day", "10 days", "50 days"])
ax.yaxis.set_minor_locator(matplotlib.ticker.NullLocator())
fig.tight_layout(rect=(0, 0, 1, 0.82)); fig.savefig("chart_latency.png")
print("ok")
