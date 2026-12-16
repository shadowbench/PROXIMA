# The Value of Knowing When You Will Be Silent

*Coordination without a shared present. Working draft 0.1*

December 2026

## Abstract

Distributed systems theory treats network partitions as unpredictable: a link may fail at any moment, for any length of time. Between planets this is not true. The longest silences, solar conjunctions, are fixed by orbital mechanics and known decades in advance. This paper asks what that knowledge is worth.

We define *timely exact coordination*: at fixed decision times, every node must output a value that depends on the data of every node, without waiting and without error. All our lower bounds follow from one *silence lemma*: no node may count data that was still open when a silence it cannot rule out began. From it we prove five theorems. First, a protocol that knows only bounds on delays and partitions must base every decision on data at least as old as the worst partition plus the worst delay, at every moment, even when the network is healthy, and even if partitions are known to be rare. Second, a protocol that knows the contact plan can use the freshest data the plan guarantees has arrived; no clock-driven protocol does better at any decision, and wherever the plan silences a cut, as between Earth and Mars or among Earth, the Moon and Mars, no protocol of any kind does. Third, when reality breaks the plan, a hold rule keeps every output exact and gives up only the timeliness of the data-dependent part. Fourth, for two nodes we characterize exactly when watching the network helps: never when a silence cuts both directions, and by a precise amount when one direction is guaranteed. Knowing when, or having one channel that cannot fail, are the only two ways out of the first theorem. Fifth, for any number of nodes in discrete time, a single core rule is optimal; it builds on the broom structure of Ben-Zvi and Moses and is confirmed by exhaustive search over 1.9 million executions.

We call the ratio of the two staleness figures the *value of knowing when you will be silent*, and give it a closed form: for a silence of length P every period T it tends to 2T/P as data moves faster. For hourly coordination between Earth and Mars from 2027 to 2049, knowing the schedule lowers the average age of the data used from 17 days to about 4 hours, a factor of 96, with exactly the same guarantees; for Venus, Jupiter and Saturn the factor is between 47 and 80, and for Earth systems with planned maintenance windows it can exceed 300. These factors compare protocols that are never late; a protocol willing to be late on about 2% of decisions, by up to 17 days, can use fresh data without the schedule, and we map that trade-off too. Small instances of the protocol are checked exhaustively with the TLA+ model checker.

## 1. Introduction

The CAP theorem says that during a network partition a system must give up either consistency or availability. Its proof, like most impossibility results in distributed computing, rests on an adversary that may split the network at any time, for any length of time. On Earth that is a fair model of failure. Between planets it is not: a signal between Earth and Mars takes 3 to 22 minutes, and about every 26 months the Sun blocks the link for roughly two weeks, on dates fixed by orbital mechanics and published decades in advance.

The question this paper asks is simple: **how much is it worth to know, in advance, when you will be silent?**

We study it through a problem that any shared resource faces, such as a currency issued by several planets, a power budget shared by satellites or a bandwidth quota shared by data centres. At fixed times, every node must decide a value that depends on what every node did: for example its share of a pool, divided in proportion to activity. The decision must be *exact*, identical to what full information would give, and *timely*, made on schedule without waiting for anyone. The only freedom a protocol has is which data to use, and the age of that data, its *staleness*, is the price it pays.

**Contributions.**

1. A model of networks whose partitions follow a known *contact plan*, and a definition of timely exact coordination (sections 2 and 3).
2. **The silence lemma:** a single indistinguishability argument from which every lower bound follows (section 4).
3. **Theorem 1:** a protocol that knows only bounds on delays and partitions must use data at least as old as the worst partition plus the worst delay, at every decision, even when the network is healthy and even when partitions are rare (section 4).
4. **Theorem 2:** a protocol that knows the contact plan can use the freshest data the plan guarantees has arrived. No clock-driven protocol does better at any decision; and wherever the plan silences a cut, which covers two worlds and the Earth–Moon–Mars system, no protocol of any kind does (section 5).
5. **Theorem 3:** when an unscheduled outage breaks the plan, a hold rule keeps every output exact and delays only the data-dependent part, and nothing exact can be faster (section 6). Theorem 4: for two nodes, a complete answer to when watching the network helps: never across a silence that cuts both directions, and by an exact amount when one direction is guaranteed (section 5.1). Theorem 5: for any number of nodes in discrete time, the optimal rule, proved and confirmed by exhaustive search (section 5.2).
6. **The 2T/P law:** a closed form for the value of the schedule, measured on real orbits for Mars (96 times fresher for hourly decisions), Venus, Jupiter and Saturn, and applied to Earth systems with planned outages (section 7); and exhaustive model checking of small instances with TLA+ (section 8).

The results come from designing a currency for a multiplanetary civilization ([Money Without a Shared Present](https://github.com/shadowbench/PROXIMA)), but they do not depend on money or on space. Any system with predictable silences can use them: satellites in orbit, submarines, polar stations, aircraft, or data centres with planned maintenance windows.

## 2. Model

**Nodes and time.** There are n ≥ 2 nodes, for example worlds. Time is real and global: every node reads the same clock, as a protocol can arrange with a shared ephemeris and timestamps. Nodes do not crash and do not lie; Byzantine behaviour is handled by the surrounding protocol, such as validity proofs and finality certificates, and is outside this model.

**Data.** Each node i produces a stream of local data, such as the fees burned on its chain. For a cutoff time θ, x\_i(θ) denotes all of node i's data up to θ. Node i *seals* that data, signing it in a form other nodes can verify, by time θ + g, where g ≥ 0 is a fixed sealing delay. Until then, records stamped up to θ may still reach node i, so x\_i(θ) is not determined before θ + g. Data sealed later than θ + g does not count for cutoff θ, and every node can check this from timestamps written inside the data.

**Contact plans.** A message sent from node i to node j at time s arrives at some time after s and no later than a deadline A\_ij(s). The deadline functions, one per ordered pair of nodes, form the *contact plan* A. Each A\_ij is non-decreasing: a later message is never guaranteed to arrive earlier than an earlier one. The light delay of a healthy link is part of the plan, and so is a scheduled blackout: a message sent into a conjunction has a deadline after the conjunction ends.

Within the deadlines, delivery times are chosen by an adversary; every message takes some strictly positive time, and a protocol sends only finitely many messages in any finite interval. Nodes may relay messages, so information can travel along a chain of nodes. G\_ij(s) denotes the latest time at which information leaving node i at time s is guaranteed to reach node j through the best chain of relays, when every hop is delivered at its deadline. For two nodes, G\_ij = A\_ij. Two models differ only in what the nodes know about the plan.

- **Scheduled model.** The plan A is fixed and known to every node in advance. Ephemerides give exactly this for planetary links.
- **Oblivious model.** Nodes know only that the plan belongs to a family F of possible plans. We use the family F(Δ, P) of plans whose deadlines never exceed the healthy delay Δ plus one partition of length at most P, where that partition may begin at any time:

```latex
F(\Delta, P) = \{ A : A_{ij}(s) \le s + \Delta + P \ \text{for all } i, j, s \}
```

The oblivious model is the standard one: it is what a designer who knows only how long an outage may last, but not when, can assume. Every plan in the scheduled model with the same worst case belongs to F(Δ, P), so the scheduled model gives nodes strictly more knowledge and never less.

## 3. The problem: timely exact coordination

At decision times τ\_1 < τ\_2 < …, known to all, every node j must output a value y\_j(k). The values are defined by a fixed rule F, applied to a snapshot of everyone's data up to a cutoff θ\_k that the protocol chooses:

```latex
y_j(k) = F_j\big(x_1(\theta_k), x_2(\theta_k), \ldots, x_n(\theta_k)\big)
```

A protocol solves timely exact coordination if, in every execution allowed by the model:

- **Exact.** Every node outputs exactly F\_j of the true data up to θ\_k, with the same cutoff θ\_k at every node. Each node also outputs the cutoff it used, so agreement on the cutoff is explicit, as in the currency, where every budget names the epoch whose data it uses. In a currency this means every world issues precisely its share, and all worlds agree on every world's share.
- **Timely.** Every node outputs y\_j(k) at time τ\_k, without waiting for any message.

The cutoff is the protocol's only freedom. Its cost is the **staleness** of decision k:

```latex
s_k = \tau_k - \theta_k
```

The shorter the staleness, the more closely decisions follow reality: a colony whose economy grows tenfold is rewarded weeks sooner.

**Sensitive data.** The lower bounds need the output to depend on other nodes' latest data, and this is a property of the data at hand, not only of the rule F. We say the data of an execution is *sensitive at cutoff θ across a cut* if there are nodes i and j on opposite sides of the cut such that, for every ε > 0, the correct output F\_j at cutoff θ can be changed by changing only records of node i that are stamped before θ and reach node i during the last ε of its sealing window, between θ + g − ε and θ + g. Late records may be of any size.

For a share divided in proportion to activity, with or without a cap proportional to a node's own activity, data is sensitive at every cutoff and across every cut as soon as any node has recorded any activity: take a node j whose activity is positive and any node i on the other side; a large enough late record of node i lowers node j's share. The only data that is not sensitive is the empty history, in which every share is zero whatever cutoff is used. A rule F whose outputs ignore other nodes' data is never sensitive, and for it the problem is trivial. All lower bounds below are stated for sensitive data.

**The guaranteed cutoff.** For a contact plan A and a decision time τ, the freshest cutoff whose data the plan guarantees has reached every node by τ, directly or through relays, is:

```latex
\theta^*_A(\tau) = \sup \{ \theta : G_{ij}(\theta + g) \le \tau \ \text{for every pair } i \ne j \}
```

The three theorems below compare protocols through this quantity.

## 4. The silence lemma and the cost of not knowing

Every lower bound in this paper follows from one lemma about silence.

**Silent cuts.** A *cut* is a split of the nodes into two non-empty groups S and T. Fix a decision time τ and a time t₁ < τ. The cut is *silent from t₁ to τ* if the model allows every message sent across the cut at or after t₁, in either direction, to be delivered after τ. In the scheduled model this means A\_ab(t₁) > τ for every pair a, b on opposite sides; because deadlines never decrease, it then holds for every later sending time too.

> **Lemma 1 (silence lemma).** Let a deterministic protocol decide at time τ with cutoff θ in some execution E. If some cut is silent from t₁ to τ for a time t₁ < θ + g, and the data of E is sensitive at θ across that cut, the protocol is not exact: in some execution, some node outputs a wrong value.

In words: no node may count data that was still open when a silence it cannot rule out began, however healthy the network looks afterwards.

**Proof.** Let (S, T) be the silent cut and write t₀ = θ + g, so t₁ < t₀. Call a message *crossing* if its sender and receiver are on opposite sides, and *late* if it is crossing and sent at or after t₁.

*A delivery rule.* Let c₁ ≤ c₂ ≤ … ≤ c\_m be the times at which late messages are delivered in E before τ; there are finitely many. For q = 0, 1, …, m, let R\_q be the execution with the same inputs as E and the following deliveries. A late message is delivered as in E if its delivery is one of the first q in the list, and otherwise at its deadline, which is after τ because the cut is silent. Any other message, sent from a to b at time u, is delivered with the delay E gives to a message from a to b at time u if there is one, and otherwise at its deadline. Every R\_q is an execution the model allows.

*Step 1: the cutoff survives the removal of every late delivery.* R\_m is E up to τ. For q ≥ 1, R\_q and R\_{q−1} are identical up to time c\_q and differ there in one delivery, to a node r. Say r is in S; the other case is symmetric. We claim that every node in T has the same view at τ in both executions. By induction over the finitely many events between c\_q and τ: nodes in T receive crossing messages sent before t₁, which were sent before c\_q and are the same in both; they receive no late message after c\_q, because the only late deliveries kept are at or before c\_q, and all others arrive after τ; and they receive messages from other nodes in T, which by induction were sent at the same times with the same contents, and so are delivered at the same times. Take any node k in T. It has the same view at τ, so it outputs the same cutoff in both executions, and since all nodes of an exact protocol output the same cutoff, the cutoff of R\_{q−1} equals that of R\_q. Going down from q = m to q = 1, the nodes of R₀ decide at τ with cutoff θ.

*Step 2: the silent execution cannot be exact.* In R₀ no late message arrives by τ. Let i and j be the nodes on opposite sides that sensitivity provides, say i in S and j in T, and pick ε with t₀ − ε > t₁. R₀ has the same data as E, so by sensitivity there is a second history that differs from that of R₀ only in records reaching node i between t₀ − ε and t₀ and that changes F\_j at cutoff θ. Run the same delivery rule on it. Node i, and later other nodes of S, may behave differently from time t₀ − ε > t₁ on, but every crossing message they send from then on is late and arrives after τ. By the same induction as in Step 1, every node in T has the same view at τ in both executions. So node j outputs the same value and the same cutoff θ in both, although the correct values differ. In one of them it is wrong. ∎

> **Theorem 1 (the cost of not knowing).** In the oblivious model with family F(Δ, P), every deterministic protocol that solves timely exact coordination has staleness at least g + Δ + P at every decision, in every execution whose data is sensitive, including executions in which no partition ever occurs.

**Proof.** Suppose some execution decides at τ with θ + g > τ − Δ − P, and pick t₁ with τ − Δ − P < t₁ < θ + g. The family allows any message sent at u ≥ t₁ to be delivered at u + Δ + P > τ, so every cut is silent from t₁ to τ, including one across which the data is sensitive, and Lemma 1 applies. ∎

The surprising part is the last clause of the theorem. A protocol could watch the network, see that every link is healthy and try to use fresher data. It cannot do so safely: all nodes must decide at the same moment with the same cutoff, and what one node has just observed cannot reach the others before a silence that might start now.

**Remark: one possible silence is enough.** The proof delays only messages sent after t₁, by at most Δ + P. That is a single partition beginning at t₁. Theorem 1 therefore holds, in every execution with no partition already under way, for any family that merely cannot rule out a partition of length P starting now, even if partitions are known to be rare. Rarity does not help; only knowing *when* does.

Taken alone, Theorem 1 is close in spirit to classical results: it is the indistinguishability argument behind the coordinated attack problem and Halpern and Moses's analysis of common knowledge, applied to cutoffs. Its role here is to fix the baseline against which the schedule is measured.

## 5. Theorem 2: the schedule-aware rule is optimal

In the scheduled model the plan A is known to every node in advance, so it is common knowledge from the start. That changes what can be agreed without communication.

**The schedule-aware rule.** At decision time τ\_k, every node uses the cutoff

```latex
\theta_k = \theta^*_A(\tau_k)
```

the freshest cutoff whose data the plan guarantees has reached every node by τ\_k, and outputs F\_j of that data. The cutoff is computed from the plan and the clock alone, so every node computes the same number without exchanging any message about it.

We assume the supremum defining θ\*\_A is attained, as it is whenever cutoffs lie on a grid such as epoch boundaries.

> **Theorem 2 (the schedule-aware rule is optimal).** In the scheduled model with plan A:
>
> (a) the schedule-aware rule, with every node relaying what it receives, solves timely exact coordination;
>
> (b) no exact, timely protocol whose cutoffs depend only on the clock and the plan uses a fresher cutoff than θ\*\_A(τ\_k) at any decision, provided some data is sensitive across every cut;
>
> (c) if, for every θ′ > θ\*\_A(τ\_k), the plan makes some cut silent from θ′ + g to τ\_k, then on data sensitive across that cut no exact, timely protocol of any kind, even one that watches the network, uses a fresher cutoff than θ\*\_A(τ\_k) at decision k, in any execution.

**Proof.**

(a) Every node seals x\_i(θ\_k) by θ\_k + g and sends it at once; every node relays what it receives. By definition of G and θ\*\_A, every node holds every sealed snapshot by τ\_k, so it computes F\_j of the same data without waiting. Whether a record counts is decided by the timestamp inside it, never by arrival time, so all nodes count the same records, and they agree on the cutoff because each computes it from the same plan and clock.

(b) Let θ > θ\*\_A(τ\_k) be the cutoff such a protocol uses at decision k, and pick θ′ between them. For some pair i, j, G\_ij(θ′ + g) > τ\_k. In the execution where every message is delivered exactly at its deadline, nothing node i sends from θ′ + g on reaches node j by τ\_k, through any chain of relays. Change node i's records arriving between θ′ + g and θ + g, as sensitivity allows. Node j's view at τ\_k is unchanged, and so is its cutoff, which depends only on the clock and the plan. Node j outputs the same value for two different correct values, so the protocol is not exact.

(c) Suppose some execution uses a cutoff θ > θ\*\_A(τ\_k). Pick θ′ between them and let t₁ = θ′ + g < θ + g. By assumption some cut is silent from t₁ to τ\_k, and Lemma 1 shows that the protocol is not exact. ∎

**Corollary 1 (two worlds).** For two nodes joined by a link whose deadlines are the same in both directions, such as Earth and Mars, the condition of part (c) always holds: θ′ > θ\*\_A(τ) means exactly that A(θ′ + g) > τ, which makes the only cut silent. The schedule-aware rule is optimal among all protocols, at every decision.

**Corollary 2 (Earth, Moon and Mars).** Suppose Earth and the Moon reach Mars through the same deadline function A\_M, the same in both directions, that Earth and the Moon are joined by a link with deadline A\_L, also the same in both directions, and that the Mars link is never faster: A\_M(s) ≥ A\_L(s). Then relaying through a third world never beats the direct link to Mars, θ\*\_A(τ) is set by A\_M alone, and for every θ′ > θ\*\_A(τ) the cut that separates Mars from Earth and the Moon is silent from θ′ + g to τ. The schedule-aware rule is again optimal among all protocols, at every decision.

In both corollaries no amount of watching the network helps, and in the three-world case the fast Earth–Moon link does not help either: the slowest world sets the pace for all three. For general networks in which no silent cut exists, part (b) still holds, and whether an adaptive protocol can do better is open (section 10).

**Proposition 2 (imperfect clocks).** Suppose every node's clock is within ε of true time. Let each node seal when its own clock reads θ + g and decide when its own clock reads τ, with the cutoff

```latex
\theta^{\varepsilon}_A(\tau) = \sup \{ \theta : G_{ij}(\theta + g + \varepsilon) \le \tau - \varepsilon \ \text{for every pair } i \ne j \}
```

Then the schedule-aware rule remains exact and timely, and on a healthy link its staleness grows by at most 2ε.

**Proof.** A node seals at a true time no later than θ + g + ε, so its snapshot reaches every node by G(θ + g + ε) ≤ τ − ε. A node decides at a true time no earlier than τ − ε, so it holds every snapshot. Records are still counted by the timestamp written inside them, so all nodes count the same ones. On a healthy link G(s) = s + Δ, which gives staleness g + Δ + 2ε. ∎

Whether 2ε is also a lower bound is open.

**Why this is more than a constant.** The oblivious bound is the same at every moment: g + Δ + P. The schedule-aware staleness τ\_k − θ\*\_A(τ\_k) moves with the plan. When the link is healthy it is only g plus the current light delay; it rises to the full blackout only for decisions whose data would otherwise be caught in a scheduled conjunction. Theorem 1 and Theorem 2 together say exactly what knowledge of the schedule buys: the difference, at each decision, between g + Δ + P and τ\_k − θ\*\_A(τ\_k).

### 5.1 When watching the network helps: one guaranteed direction

Corollaries 1 and 2 say that watching the network is useless when a silence cuts both directions at once. The opposite case is just as sharp: if one direction is guaranteed, watching helps, and we can say exactly how much. This settles the two-node case completely.

Take two nodes a and b and a decision time τ. Let u\* be the latest time at which a message sent by a is still guaranteed to reach b by τ:

```latex
u^* = \max \{ u : A_{ab}(u) \le \tau \}
```

and name the nodes so that a is the one with the later such time. We call a the *hub*.

**The hub rule.** At time u\*, the hub looks at what it has actually received. Let θ̂ be the freshest cutoff with θ̂ + g ≤ u\* for which the hub holds b's sealed snapshot. The hub sends b the pair (θ̂, its own snapshot at θ̂). At τ both nodes use the fresher of θ̂ and the guaranteed cutoff θ\*\_A(τ).

> **Theorem 4 (when watching helps).** For two nodes in the scheduled model:
>
> (a) the hub rule solves timely exact coordination, and its cutoff is never older than θ\*\_A(τ);
>
> (b) it is optimal among all protocols: on sensitive data, if any exact, timely protocol uses a cutoff θ fresher than θ\*\_A(τ) in some execution, then in that execution a message that b sent during the last moments of its sealing window for θ reached the hub by u\*.

In words: fresher data than the schedule guarantees can be used exactly when it happens to arrive early enough for the receiver to confirm it through a channel that cannot fail. A guaranteed way back turns one node's luck into something both can act on.

**Proof.** (a) The hub's message leaves at u\* and so reaches b by τ. If θ̂ is the fresher cutoff, the hub holds both snapshots at u\*, and b holds its own and receives the hub's; both learn θ̂ from the same message. If θ\*\_A(τ) is fresher, both hold both snapshots by τ by definition of θ\*\_A, and both know θ̂, so both make the same choice.

(b) Let E use θ > θ\*\_A(τ), write t₀ = θ + g, and pick any t₁ with θ\*\_A(τ) + g < t₁ < t₀. One of the two deadlines at t₁ exceeds τ. If both do, the cut is silent and Lemma 1 gives a contradiction. Otherwise, by the choice of names, A\_ab(t₁) ≤ τ < A\_ba(t₁), and so t₁ ≤ u\*. Suppose, for contradiction, that no message sent by b at or after t₁ reaches a by u\*. Call *late* every message from b sent at or after t₁, and every message from a sent after u\*; the plan allows each of them to be delivered after τ. Remove their deliveries before τ one at a time, from the latest to the earliest, as in Lemma 1. When a delivery to a at time c is removed, c > u\*, so everything a sends afterwards is late and b's view at τ is unchanged. When a delivery to b at time c is removed, the message was sent after u\* ≥ t₁, so everything b sends afterwards is late and a's view at τ is unchanged. In each step one node keeps its view, hence its cutoff, and by agreement so does the other. In the final execution a receives nothing that b sent from t₁ on. Changing b's records in the last moments before t₀, after t₁, changes the correct output of a on sensitive data but not a's view: a is wrong in one of the two executions. Since t₁ can be taken as close to t₀ as we like, the claim follows. ∎

**Two exits from Theorem 1.** Theorem 1 prices ignorance of the schedule at the full length of the worst silence. There are exactly two ways out. One is to know *when* the silence comes (Theorem 2). The other is to have one direction that cannot fall silent (Theorem 4): then the staleness of a healthy execution is g, plus the *actual* delay from b to the hub, plus the guaranteed delay back, with no knowledge of when the other direction may fail. If neither is available, Lemma 1 leaves no third way.

### 5.2 Any number of nodes: the core rule

The hub rule and the schedule-aware rule are two cases of one rule that is optimal for any number of nodes. In this subsection time is discrete: nodes act at steps 0, 1, 2, …, a message sent at step v arrives at a step after v and no later than its deadline, and we consider *full-information* protocols, in which every node sends everything it knows to every other node at every step. Any protocol can be simulated by a full-information one, so nothing is lost for lower bounds.

**Core times.** For a decision at τ, the *core time* of node a is the latest step at which what a knows is still guaranteed to reach every node by τ:

```latex
u^*_a = \max \{ u : G_{ab}(u) \le \tau \ \text{for every } b \ne a \}
```

The *core* of an execution is what each node a knows at its core time. By construction, every node holds the whole core at τ, and every node knows that every node does: the core is common knowledge at τ.

**The core rule.** Use the freshest cutoff θ for which every node's sealed snapshot at θ is in the core, that is, is known to some node at that node's core time.

With the schedule alone, a snapshot is in the core when its own node sealed it by its own core time: that is the schedule-aware rule. With two nodes and one guaranteed direction, it is the hub rule. With several nodes, different snapshots may be confirmed by different nodes.

> **Theorem 5 (the core rule is optimal).** In the scheduled model with discrete time and any number of nodes:
>
> (a) the core rule solves timely exact coordination;
>
> (b) no exact, timely protocol uses a fresher cutoff in any execution whose data is sensitive for every pair of nodes.

**Proof.** (a) The cutoff is a function of the core, which every node holds at τ, so all nodes choose the same one; and every snapshot at that cutoff is in the core, so every node holds it.

(b) Let an exact protocol use cutoff θ in execution E, and suppose the snapshot of some node i, sealed at step t₀ = θ + g, is not in the core. Call a point (b, v), node b at step v, *tainted* if a chain of messages leads from (i, t₀) to it. The assumption says that every tainted point lies after its node's core time: v > u\*\_b. Call a message tainted if it is sent from a tainted point.

Take the tainted messages in order of their delivery step in E, latest first, and move each delivery to its deadline, one at a time. Consider one step, moving the delivery to node r from step c to the deadline. Every message sent from r at step c or later, and every message sent from a point reached through such messages delivered at their deadlines, is tainted in E and is delivered in E later than c, so it has already been moved to its deadline. The change at (r, c) can therefore reach, by τ, only nodes y with G\_ry(c) ≤ τ. Since (r, c) is tainted, c > u\*\_r, so some node is not among them: its view at τ is the same before and after the step, hence its cutoff, and by agreement everyone's. At the end all tainted messages arrive at their deadlines, and the nodes still use θ. Now what i learned at t₀ reaches by τ only nodes x with G\_ix(t₀) ≤ τ, and since t₀ > u\*\_i some node x is left out. Changing the last records in node i's snapshot changes the correct output of x, by sensitivity, but not its view. ∎

**Exhaustive confirmation.** Because Theorem 5 claims that nothing can do better, we tested both halves by brute force for three nodes (`core_rule.py`). For a given plan we enumerate every execution, link two executions whenever some node has the same view in both, and compute the best cutoff any protocol could use: the cutoff must be constant on each linked group and valid in all of its executions. In all 1,865,254 executions of 47 random plans, with scheduled silences and uneven links, the core rule equals this optimum exactly. A deliberately wrong rule that reads one step past the core times is unsafe in 41% of the executions of the first batch of plans, so the test can fail.

**What is and is not new here.** The structure behind Theorem 5 is known. Ben-Zvi and Moses showed that when message delays have known bounds, common knowledge of an event arises through a pattern they call a *broom*: a chain of messages from the event to a pivot, and guaranteed-delivery paths from the pivot to everyone. A snapshot that is in the core is exactly a snapshot with a broom whose pivot is a node at its core time. Theorem 5 applies that insight to contact plans whose bounds change over time, and turns it into a rule that maximizes the freshness of an exact decision. The questions of what a known schedule of silences is worth, and the 2T/P law, are to our knowledge not in that line of work.

## 6. Theorem 3: when reality breaks the plan

A plan can be wrong. A solar storm, a broken relay or a failed antenna can hold messages past their scheduled deadlines. No protocol can then be both exact and timely: the missing data might be anything. The question is what to give up.

Suppose each output splits into a part that does not depend on data and a part that does, y\_j(k) = a\_j(k) + b\_j(k). In a currency, a\_j is a world's equal floor share of new issuance and b\_j its activity share.

**The hold rule.** At τ\_k, a node that holds all the data for θ\*\_A(τ\_k) outputs y\_j(k) in full. A node that lacks some of it outputs a\_j(k) at once and holds b\_j(k). It outputs b\_j(k) exactly once, as soon as the missing data arrives. The cutoff is still θ\*\_A(τ\_k): the plan decides which data counts, and the outage decides only when it arrives.

> **Theorem 3 (graceful degradation).** In every execution, whether or not deliveries respect the plan:
>
> (a) the hold rule never outputs a wrong value and never outputs any part twice;
>
> (b) the data-independent part is always timely;
>
> (c) the data-dependent part is timely whenever deliveries respect the plan, and otherwise is delayed exactly until the missing data arrives;
>
> (d) no exact protocol with the same cutoffs outputs the data-dependent part earlier at any node.

**Proof.** (a) The cutoff θ\*\_A(τ\_k) is computed from the plan and the clock, so it is the same at every node in every execution. A node outputs b\_j(k) only once it holds every sealed snapshot for that cutoff, so the value is F\_j of the true data. Each held part is recorded under the identifier (j, k) when it is paid, and a second payment under the same identifier is refused. (b) a\_j(k) needs no data. (c) If deliveries respect the plan, Theorem 2(a) shows that every node holds the data at τ\_k and nothing is held; otherwise the node pays at the moment the last missing snapshot arrives. (d) Suppose a protocol outputs b\_j(k) at a time when the sealed snapshot of some node i has not reached node j, directly or through relays. Changing node i's last records, as in Step 2 of Lemma 1, changes the correct value but not node j's view, so the output is wrong in one of the two executions. ∎

The alternative of counting missing data as zero keeps every output on time but is not exact: a node that misses another's activity overrates its own share. Section 8 shows the model checker finding exactly this counterexample. In a currency, the hold rule means that coins may be issued late, but never twice and never wrongly.

## 7. The value of knowing when you will be silent

We define the **value of the schedule** V as the ratio of average staleness without and with knowledge of the plan, both at the optimum Theorems 1 and 2 establish:

```latex
V = \frac{g + \Delta + P}{\operatorname{mean}_k \big(\tau_k - \theta^*_A(\tau_k)\big)}
```

V = 1 means the schedule is worthless; a large V means most of the oblivious protocol's staleness was paid for silences that were never going to happen at that moment.

We measured V on the real Earth–Mars contact plan from 2027 to 2049: light delay from Kepler orbits with JPL elements, and the ten solar conjunctions of the period, each a blackout of 10 to 17 days. Three settings:

| Decisions | Sealing delay g | Oblivious staleness | Schedule-aware staleness: average / median / worst | Value of the schedule |
| --- | --- | --- | --- | --- |
| Daily | 7 days | 24.0 days | 7.1 / 7.0 / 24.0 days | 3.4× |
| Daily | 1 day | 18.0 days | 1.1 / 1.0 / 18.0 days | 15.8× |
| Hourly | 1 hour | 17.1 days | 4.3 hours / 1.4 hours / 17.1 days | 96× |

![Age of the data used for hourly Earth–Mars decisions, 2027–2049: about an hour most of the time with the schedule-aware rule, rising to 17 days only around the ten solar conjunctions, against a constant 17.1 days without the schedule](figures/chart_value_of_schedule.png)

The faster a system decides, the more the schedule is worth. An oblivious protocol pays the full 17-day blackout on every decision, every hour. The schedule-aware rule pays it only in the days around each conjunction; the rest of the time its data is about an hour old.

The worst case is the same for both, as Theorem 2 requires: no protocol can beat the plan during a conjunction. The whole gain comes from not paying for a silence when the plan says there is none. Code: `value_of_schedule.py` in the [repository](https://github.com/shadowbench/PROXIMA).

### 7.1 A closed form: the 2T/P law

> **Proposition 1.** Consider a link with healthy delay Δ that falls silent for a time P once every period T, with decisions taken continuously. The schedule-aware staleness averages g + Δ + P²/(2T), so

```latex
V = \frac{g + \Delta + P}{g + \Delta + \dfrac{P^2}{2T}} \qquad\text{and}\qquad V \to \frac{2T}{P} \ \text{ as } g + \Delta \to 0
```

**Proof.** Let the silence last from B to B + P, so a message sent during it has deadline B + P + Δ, and any other message sent at s has deadline s + Δ. For a decision at τ outside the interval from B + Δ to B + P + Δ, the freshest sealed data guaranteed to have arrived was sealed at τ − Δ: staleness g + Δ. For τ inside it, the freshest was sealed just before B: staleness g + (τ − B), which grows linearly from g + Δ to g + Δ + P. Averaging over one period adds the area of that triangle, P²/2, divided by T. The oblivious staleness is g + Δ + P by Theorem 1. ∎

The law says when a schedule is worth knowing. If silences are rare and long, T much larger than P, the schedule is worth a great deal: an oblivious protocol pays for the whole silence all the time, a schedule-aware one only while it lasts. If a system is silent most of the time, P close to T, the value falls to 2: knowing the schedule then only saves, on average, half the wait. And the faster a system seals and delivers its data, the closer it comes to the limit 2T/P.

For Earth and Mars, T is about 780 days and P between 10 and 17 days. With silences of different lengths the triangle term becomes the sum of P²/2 over the plan divided by its span, which gives V = 100 for g of one hour, against 96 measured on the exact plan with hourly decisions.

### 7.2 Across the solar system

The same computation for other planets as seen from Earth, 2027 to 2049, with Kepler orbits from JPL elements and a blackout whenever the planet is within 2° of the Sun in Earth's sky. The model reproduces the solar conjunctions of Venus in June 2024 and January 2026, Jupiter in May 2024 and June 2025, and Saturn in February 2024 and March 2025.

| Link | Silences | Length of each | One-way light time | V for g = 1 hour | V for g = 1 day | Limit as g → 0 |
| --- | --- | --- | --- | --- | --- | --- |
| Earth–Venus | 17 | 1 to 16 days | 2 to 14 minutes | 80× | 15× | 104× |
| Earth–Mars | 10 | 10 to 17 days | 3 to 22 minutes | 100× | 16× | 143× |
| Earth–Jupiter | 20 | 4 to 6 days | 33 to 54 minutes | 60× | 6.6× | 207× |
| Earth–Saturn | 13 | 1 to 5 days | 67 to 92 minutes | 47× | 5.7× | 459× |

The farther the planet, the shorter its conjunctions, because it moves more slowly behind the Sun, so the limit grows; but the longer light time takes back part of the gain at short sealing delays. The 2° threshold is an assumption: the real width of a blackout depends on antennas, frequencies and solar activity, and a planet that passes above or below the Sun at a given conjunction, as Saturn does in 2026, is not counted. Code: `solar_system.py`.

### 7.3 On Earth

Nothing in the theorems is about planets. The table applies Proposition 1 to four illustrative patterns of scheduled silence; the parameters are examples, not measurements of any real system.

| System | Silence P | Period T | g + Δ | Oblivious staleness | Schedule-aware average | V |
| --- | --- | --- | --- | --- | --- | --- |
| Database replicas with a planned maintenance window | 4 hours | 30 days | 1 second | 4 hours | 41 seconds | 351× |
| Sites with a weekly one-hour network change window | 1 hour | 7 days | 1 second | 1 hour | 12 seconds | 308× |
| Satellite that reaches its ground station once per orbit | 85 minutes | 95 minutes | 1 minute | 86 minutes | 39 minutes | 2.2× |
| Vessel or remote station with one contact hour a day | 23 hours | 24 hours | 1 minute | 23 hours | 11 hours | 2.1× |

The first two rows are where the result matters most outside space. A system that must stay exact and on time through a planned outage, but treats that outage as if it could start at any moment, pays for it permanently. Knowing the window confines the cost to the window.

### 7.4 The fair comparison: freshness against lateness

The factor V compares protocols that are never late. A protocol that does not know the schedule has a cheaper option, which Theorem 3 makes safe: use fresh data, and hold the data-dependent part whenever the data has not arrived. It gives up timeliness instead of freshness. An honest account of what the schedule is worth must include this option.

For hourly Earth–Mars decisions from 2027 to 2049 with g of one hour, an oblivious protocol that uses a fixed safety margin m and holds when data is missing gets:

| Protocol | Age of the data used | Decisions that are late | How late |
| --- | --- | --- | --- |
| Oblivious, no margin | 1.4 hours, always | 1.7% | 7 days on average, 17 at most |
| Oblivious, margin of 3 days | 3.1 days, always | 1.3% | 5.6 days on average, 14 at most |
| Oblivious, margin of 7 days | 7.1 days, always | 0.8% | 3.8 days on average, 10 at most |
| Oblivious, margin of 17 days | 17.1 days, always | none |  |
| Schedule-aware | 4.3 hours on average | none |  |

Without the schedule there is a frontier: every hour of margin buys fewer late decisions at the price of permanently older data, and only the full 17 days removes lateness. The schedule-aware rule sits off that frontier: never late, with data almost as fresh as the no-margin protocol. Since a schedule-aware protocol can also imitate any oblivious one, knowledge of the schedule dominates.

So the value of the schedule depends on what lateness costs:

- **Where a decision cannot be late**, the full factor V applies. Examples are admission and rate limits that must answer now, auctions and settlements that clear at a fixed time, dispatch of power or bandwidth for the next interval, and coordinated manoeuvres. For these, a held decision is a missed one.
- **Where a late decision is acceptable**, the schedule is worth the removal of lateness: for Earth and Mars, 1.7% of decisions, each late by a week on average, in bursts of up to 17 days. It is also worth knowing *in advance* which decisions would be late, so that anything depending on them can be planned.

Proxima's issuance is of the second kind for its activity share and of the first kind for its floor share, which is why the design pays the floor on time and lets the schedule keep the activity share on time as well. Code: `frontier.py`.

## 8. Machine-checked evidence

Beyond the proofs, we checked small instances exhaustively. The TLA+ specification `Budget.tla` models two worlds over six epochs, each burning 0 or 1 units of fees per epoch, with a pool shared in proportion to burns and capped at each world's burns. A blackout delays the proofs of epoch 1 by up to two epochs. The TLC model checker explored every choice of burns and every order and timing of message delivery that each configuration allows.

| Configuration | Exact | Never held | What it shows |
| --- | --- | --- | --- |
| Plan known, schedule-aware cutoff, hold rule | holds | holds | Theorem 2: both properties together (30,496 distinct states) |
| Plan known, fixed worst-case cutoff, hold rule | holds | holds | Also correct, but with the oblivious staleness |
| Unscheduled outages, hold rule | holds | violated | Theorem 3: exactness kept, timeliness given up |
| Unscheduled outages, missing data counted as zero | violated | holds | Giving up exactness instead: counterexample found |
| Wrong plan (blackout not planned), hold rule | holds | violated | A plan that misses a blackout costs timeliness, not exactness |
| Wrong plan, missing data counted as zero | violated | holds | Same, without the hold rule: counterexample found |

Each violated property comes with a counterexample trace, published with the specification in the `formal/` folder of the [repository](https://github.com/shadowbench/PROXIMA). The hub rule of Theorem 4 was checked separately by enumeration (hub\_rule.py): in all 2,985,984 executions of a six-step model with delays of up to three steps, both nodes were exact and on time, and the data used was fresher than the schedule-aware rule's in two thirds of them. The checks cover only these small instances: they confirm the positive results where they can be enumerated, and they do not replace general proofs or test the lower bounds.

## 9. Related work

**Partitions and impossibility.** [Gilbert and Lynch](https://www.comp.nus.edu.sg/~gilbert/pubs/BrewersConjecture-SigAct.pdf) proved the CAP conjecture in the asynchronous model and discussed the partially synchronous one. Our oblivious model is a synchronous model with a bounded partition, and our scheduled model adds knowledge of when partitions occur. Closest to our lower bounds is the work of Ben-Zvi and Moses on coordination under known time bounds (Beyond Lamport's happened-before, Journal of the ACM, 2014), whose broom structure underlies Theorem 5. To our knowledge, the effect of that knowledge on how fresh coordinated decisions can be has not been quantified before.

**Knowledge and simultaneous action.** [Halpern and Moses](https://arxiv.org/abs/cs/0006009) showed that simultaneous coordinated action requires common knowledge, and that common knowledge cannot be attained when communication is not guaranteed. Theorem 1 applies their insight to a specific question: what does common knowledge of a *schedule* buy? A known contact plan is common knowledge from the start, so it fixes cutoffs that no amount of watching the network can fix. [Fagin, Halpern, Moses and Vardi](https://www.cs.cornell.edu/home/halpern/papers/ck_revisited.pdf) discuss how temporal imprecision affects common knowledge; our model assumes perfect clocks (section 10).

**Dynamic networks and message adversaries.** A line of work asks for which patterns of message loss consensus is solvable, for example the characterization of oblivious message adversaries by Coulouma, Godard and Peters (2015), and blockchains in [dynamic networks](https://arxiv.org/abs/2208.03355). We ask a different question: not *whether* agreement is possible, but *how fresh* a timely, exact agreement can be, and how much a known plan improves it.

**Delay-tolerant and space networking.** Space networks already route data along [scheduled or predictable contacts](https://en.wikipedia.org/wiki/Routing_in_delay-tolerant_networking), for example with [Contact Graph Routing](https://cris.unibo.it/bitstream/11585/474769/3/contact_graph_routing_am.pdf), and [François and Leduc](https://arxiv.org/abs/cs/0612034) studied delivery guarantees when contacts follow known distributions. Those works use the plan to deliver messages; we use it to agree, without communication, on which data every node already holds.

**Shared numeric limits.** The [demarcation protocol](https://www.vldb.org/journal/VLDBJ3/P325.pdf) of Barbará and Garcia-Molina and O'Neil's escrow method keep a global numeric constraint by giving each site a local limit, so sites can act without coordinating. Our budgets follow the same idea, with limits that change every epoch with activity and are computed identically everywhere from the plan.

**Interplanetary money.** [Puente and Puente](https://arxiv.org/abs/2508.20591) adapt Bitcoin and Lightning timelocks to interplanetary light delays, using contact-plan bounds for timelock margins. [Money Without a Shared Present](https://github.com/shadowbench/PROXIMA) is the currency design from which the present results come.

## 10. Limits and open problems

The proofs in this draft have not yet been checked by independent readers, and the model is deliberately simple. What remains open:

1. **Continuous time and prior theory.** Theorem 5 settles the optimal rule for any number of nodes in discrete time. Its extension to continuous time, where full-information protocols do not exist, is open, as is a full comparison with the model of Ben-Zvi and Moses, on whose broom structure it rests.
2. **Randomized protocols.** The lower bounds are proved for deterministic protocols. Randomization breaks some impossibility results in distributed computing; whether it helps here, for example by accepting a small probability of disagreement, is open.
3. **Imperfect clocks.** Proposition 2 shows the rule survives clock error ε at a cost of at most 2ε. A matching lower bound is open.
4. **Byzantine nodes.** Faulty or dishonest nodes are excluded from the model and handled in the currency by validity proofs and finality certificates. A combined model, where some nodes lie about their data or their seals, is future work.
5. **Plans that are almost right.** Real plans have uncertainty: a conjunction's edges depend on antenna power and solar activity. A probabilistic plan would give a staleness that depends on the risk accepted; Theorem 3 covers only the case where the plan is either respected or broken.
6. **General verification.** The TLA+ checks cover two worlds and six epochs. Larger instances, and a proof in a theorem prover such as TLAPS or Coq, would make the results unconditional.

## References

- Seth Gilbert and Nancy Lynch. [Brewer's conjecture and the feasibility of consistent, available, partition-tolerant web services](https://www.comp.nus.edu.sg/~gilbert/pubs/BrewersConjecture-SigAct.pdf). SIGACT News 33(2), 2002.
- Joseph Y. Halpern and Yoram Moses. [Knowledge and common knowledge in a distributed environment](https://arxiv.org/abs/cs/0006009). Journal of the ACM 37(3), 1990.
- Ronald Fagin, Joseph Y. Halpern, Yoram Moses and Moshe Y. Vardi. [Common knowledge revisited](https://www.cs.cornell.edu/home/halpern/papers/ck_revisited.pdf).
- Étienne Coulouma, Emmanuel Godard and Joseph Peters. A characterization of oblivious message adversaries for which consensus is solvable. Theoretical Computer Science 584, 2015.
- [Blockchain in dynamic networks](https://arxiv.org/abs/2208.03355). arXiv, 2022.
- Jean-Marc François and Guy Leduc. [Predictable disruption tolerant networks and delivery guarantees](https://arxiv.org/abs/cs/0612034). arXiv, 2006.
- Giuseppe Araniti and others. [Contact graph routing in DTN space networks: overview, enhancements and performance](https://cris.unibo.it/bitstream/11585/474769/3/contact_graph_routing_am.pdf). IEEE Communications Magazine 53(3), 2015.
- [Routing in delay-tolerant networking](https://en.wikipedia.org/wiki/Routing_in_delay-tolerant_networking). Wikipedia.
- Daniel Barbará and Hector Garcia-Molina. [The demarcation protocol: a technique for maintaining constraints in distributed database systems](https://www.vldb.org/journal/VLDBJ3/P325.pdf). VLDB Journal 3(3), 1994.
- Patrick O'Neil. The escrow transactional method. ACM Transactions on Database Systems 11(4), 1986.
- Jose E. Puente and Carlos Puente. [Bitcoin as an interplanetary monetary standard with proof-of-transit timestamping](https://arxiv.org/abs/2508.20591). arXiv, 2025.
- The Proxima authors. [Money Without a Shared Present: whitepaper, simulator and TLA+ model](https://github.com/shadowbench/PROXIMA). 2026.
- Ido Ben-Zvi and Yoram Moses. [Beyond Lamport's happened-before: on time bounds and the ordering of events in distributed systems](https://doi.org/10.1145/2542181). Journal of the ACM 61(2), 2014.
