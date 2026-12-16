"""Step 2f: strong finality on one side, leak-based finality on the other.

The reviewer's case: Mars splits 61 / 29. The 61 reach strong finality at once.
The 29, isolated, wait for the inactivity leak, reach leak-based finality and
ask the notaries, who may not yet know the 61's history.

Candidate rule: leak-based finality also needs signatures from at least M of
the FULL pool (unleaked). A strong quorum (61) and a leak quorum (M) then
share at least 61 + M - 90 validators, so a conflict needs that many
double-signers, and with honest validators it is impossible."""
from hybrid import View, DAY

N = 90
base = {u: 100.0 for u in range(10)}

def leak_final_day(voters, m, days=60):
    v = View(N, base, 1)
    while v.time < days * DAY:
        v.round(voters, payments=0)
        if v.first_leaked is not None:
            break
    if v.first_leaked is None:
        return None
    if m is not None and len(voters) < m:
        return None                      # rule: not enough of the full pool
    return v.first_leaked / DAY

print("Reviewer's case: 61 / 29 split, strong finality on the 61 side.")
for m in (None, 46, 55, 60):
    d = leak_final_day(set(range(29)), m)
    label = "no minimum (v0.3)" if m is None else f"minimum {m} of 90"
    print(f"  {label:20s}: 29-side leak finality -> {'after %.1f days: CONFLICT with the 61 side' % d if d else 'never: no conflict'}")

print("\nCrash recovery (validators lost for good) under each minimum:")
for m in (None, 46, 55, 60):
    row = []
    for lost in (30, 35, 40, 44, 45):
        d = leak_final_day(set(range(lost, N)), m)
        row.append(f"lose {lost}: " + (f"{d:.1f} d" if d else "never"))
    label = "no minimum" if m is None else f"minimum {m}"
    print(f"  {label:12s} | " + " | ".join(row))

print("\nDouble-signers needed for strong and leak finality to conflict (61 + M - 90):")
for m in (46, 55, 60):
    print(f"  minimum {m}: {61 + m - N} validators would have to sign both, and lose their whole bond")


# ---------------------------------------------------------------------------
# Final rule adopted in draft 0.4: minimum 46 of 90 (a majority of the full
# pool) for leak-based finality, plus "notary memory": a notary refuses to
# stamp a leak-based checkpoint if, during the leak period, it has received a
# final proof from that world which the checkpoint does not build on.

def conflict(honest_big, honest_small, bad, big_side_reaches_notaries, m=46):
    """Big side: honest_big + bad sign at once. Small side: honest_small + bad,
    waiting for the leak. Dishonest validators sign on both sides."""
    strong = honest_big + bad > 2 * N / 3
    small_signers = honest_small + bad
    leak_ok = small_signers >= m and leak_final_day(set(range(small_signers)), None) is not None
    notary_refuses = strong and big_side_reaches_notaries
    return strong and leak_ok and not notary_refuses

print("\nFinal rule (minimum 46 + notary memory): can the two sides both be final?")
print(f"{'dishonest, signing both sides':>30} | majority side reaches notaries | majority side cut off from all worlds")
for bad in (0, 10, 16, 17, 20, 29):
    honest = N - bad
    big, small = 61 - bad if bad <= 61 else 0, None
    small = honest - big
    a = conflict(big, small, bad, True)
    b = conflict(big, small, bad, False)
    print(f"{bad:>30} | {'CONFLICT' if a else 'safe':>30} | {'CONFLICT' if b else 'safe':>37}")
