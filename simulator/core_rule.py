"""Exhaustive test of the core rule (Theorem 5) for three nodes, both directions:
that it is exact and timely, and that NO protocol can use a fresher cutoff.

Discrete time 0..TAU. Every node sends its full state to every other node at every step
(full information). The adversary picks, for each (sender, receiver, send step), a delay
between 1 and the deadline D[a][b][v] of the plan. Node i's data for cutoff th is sealed at
step th (g = 0); a node 'holds' it at TAU if (i, th) is in its causal past.

Optimum by brute force: two executions are linked if some node has the same view at TAU in
both. Every node of an exact protocol outputs the same cutoff, so the cutoff is constant on
each connected component, and it must be valid in every execution of the component. The best
possible cutoff in an execution is therefore the minimum, over its component, of the freshest
valid cutoff. We compare that with the core rule in every execution."""
import itertools, random, sys

def run(n, TAU, D):
    nodes = range(n)
    triples = [(a, b, v) for a in nodes for b in nodes if a != b for v in range(TAU)]
    opts = [range(1, D[a][b][v] + 1) for a, b, v in triples]
    # guaranteed reach under deadline delivery -> core times u*_a
    def reach_deadline(a, u):
        t = {x: None for x in nodes}; t[a] = u
        for _ in range(n * TAU + 2):
            for (p, q, v) in triples:
                if t[p] is not None and v >= t[p]:
                    arr = v + D[p][q][v]
                    if t[q] is None or arr < t[q]: t[q] = arr
        return t
    ustar = {}
    for a in nodes:
        ustar[a] = -1
        for u in range(TAU):
            r = reach_deadline(a, u)
            if all(r[x] is not None and r[x] <= TAU for x in nodes): ustar[a] = u
    P = lambda i, t: i * (TAU + 1) + t                      # bit index of point (i, t)
    parent, best, core_of, intern, first = [], [], [], {}, {}
    def find(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]; x = parent[x]
        return x
    for e, delays in enumerate(itertools.product(*opts)):
        inbox = {}
        for (a, b, v), d in zip(triples, delays):
            if v + d <= TAU: inbox.setdefault((b, v + d), []).append((a, v))
        past = [[0] * (TAU + 1) for _ in nodes]; sid = [[0] * (TAU + 1) for _ in nodes]
        for t in range(TAU + 1):
            for y in nodes:
                m = (1 << P(y, t)) | (past[y][t - 1] if t else 0)
                got = sorted(inbox.get((y, t), []))
                for a, v in got: m |= past[a][v]
                past[y][t] = m
                key = (y, sid[y][t - 1] if t else -1, tuple((a, v, sid[a][v]) for a, v in got))
                sid[y][t] = intern.setdefault(key, len(intern))
        valid = -1
        for th in range(TAU):
            if all(past[y][TAU] >> P(i, th) & 1 for y in nodes for i in nodes): valid = th
            else: break
        core = -1
        for th in range(TAU):
            if all(any(ustar[a] + MUT >= 0 and past[a][min(ustar[a] + MUT, TAU)] >> P(i, th) & 1 for a in nodes) for i in nodes): core = th
            else: break
        parent.append(e); best.append(valid); core_of.append(core)
        for y in nodes:
            k = sid[y][TAU]
            if k in first:
                ra, rb = find(first[k]), find(e)
                if ra != rb: parent[rb] = ra
            else: first[k] = e
    opt = {}
    for e in range(len(parent)):
        r = find(e); opt[r] = min(opt.get(r, 99), best[e])
    N = len(parent)
    same = sum(core_of[e] == opt[find(e)] for e in range(N))
    unsafe = sum(core_of[e] > best[e] for e in range(N))
    guaranteed = min(best)                                   # what the plan alone guarantees
    fresher = sum(core_of[e] > guaranteed for e in range(N))
    return N, same, unsafe, fresher, ustar

random.seed(int(sys.argv[1]) if len(sys.argv) > 1 else 1)
n, TAU = 3, int(sys.argv[2]) if len(sys.argv) > 2 else 3
MUT = int(sys.argv[3]) if len(sys.argv) > 3 else 0        # 1: test a deliberately too-fresh rule
plans = []
for k in range(12):
    D = [[[0] * TAU for _ in range(n)] for _ in range(n)]
    for a in range(n):
        for b in range(n):
            if a != b:
                base = random.choice((1, 1, 2, 3) if TAU <= 3 else (1, 1, 1, 2))
                for v in range(TAU): D[a][b][v] = base
                if random.random() < 0.3:                    # a scheduled silence on this link
                    v0 = random.randrange(TAU)
                    for v in range(v0, TAU): D[a][b][v] = max(D[a][b][v], random.choice((2, 3)))
                for v in range(TAU - 2, -1, -1):             # deadlines never decrease
                    D[a][b][v] = min(D[a][b][v], D[a][b][v + 1] + 1)
    size = 1
    for a in range(n):
        for b in range(n):
            if a != b:
                for v in range(TAU): size *= D[a][b][v]
    if size <= 600000: plans.append(D)
tot = agree = bad = 0
for k, D in enumerate(plans):
    N, same, unsafe, fresher, ustar = run(n, TAU, D)
    tot += N; agree += same; bad += unsafe
    print(f"plan {k:2d}: {N:7d} executions | core rule = best possible in {same:7d} | unsafe {unsafe} | fresher than the schedule alone in {fresher:7d} | core times {list(ustar.values())}")
print(f"TOTAL: {tot} executions over {len(plans)} plans; core rule equals the brute-force optimum in {agree}; unsafe in {bad}")
