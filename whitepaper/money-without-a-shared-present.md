# Money Without a Shared Present

*Proxima (PXA): a monetary system for a multiplanetary civilization. Working draft 0.10*

December 2026

## Abstract

Bitcoin assumes that every participant can learn about a new block within seconds, so the whole network shares one present. Between planets this assumption fails: a signal takes 3 to 22 minutes to travel between Earth and Mars, and the Sun blocks communication for weeks every two years. Existing proposals either keep Mars as a dependent branch of Earth's chain or give it a separate currency with exchange-rate risk. We propose Proxima (PXA), a single currency for a multiplanetary civilization, in which each world runs its own sovereign chain with local finality, all worlds share one issuance policy, and value moves between worlds through settlement rules derived from the speed of light and published orbital data. Each world can operate alone through a blackout, no world is subordinate to another, and the system is designed to be tested first between Earth and the Moon. The central idea is to separate what needs global coordination from what can run alone: local payments never wait for other worlds, while issuance is agreed in advance and settled late rather than wrongly. An open simulator that runs Earth, the Moon and Mars on real orbital data for 22 years, through outages, network splits and attacks, finds no violation of these rules, and its results can be reproduced from the published code. A companion paper proves that the budget rule is optimal and that knowing the schedule of silences makes Earth–Mars decisions up to 96 times fresher.

## The currency: Proxima (PXA)

| Property | Definition |
| --- | --- |
| Name | Proxima, after Proxima Centauri, the nearest star to the Sun and the first destination beyond our solar system |
| Ticker | PXA |
| Smallest unit | The kepler: 1 PXA = 100,000,000 keplers. Named after Johannes Kepler, whose laws of planetary motion underlie the orbital data the protocol embeds |
| Unit across worlds | One unit on every world, with no local sub-units |
| Issuance | One policy shared by all worlds (section 5) |

Every world uses the same unit. Separate units for each world were considered and rejected, because they would bring back the exchange-rate risk this design exists to remove. Prices still differ between worlds (section 10), but they are always quoted in PXA.

## 1. The physics problem

A single proof-of-work chain cannot span planets, because no protocol can make information travel faster than light.

| Link | One-way light time | Effect on a shared chain |
| --- | --- | --- |
| Earth–Moon | About 1.3 seconds | Negligible: a lunar node behaves like a distant node on Earth |
| Earth–Mars | 3 to 22 minutes, depending on orbital positions ([Puente & Puente](https://arxiv.org/pdf/2508.20591)) | Fatal: Bitcoin targets one block every 10 minutes, so a Martian miner always works on stale blocks and its blocks are orphaned ([Marscoin](https://martianrepublic.org/academy/marscoin-story)) |
| Earth–Mars during solar conjunction | No reliable link | NASA stops sending commands to its Mars fleet for about two weeks, roughly every two years ([NASA](https://www.nasa.gov/solar-system/planets/mars/nasas-mars-fleet-will-still-conduct-science-while-lying-low)) |

The deeper issue is conceptual. Nakamoto consensus orders all transactions into one history that everyone agrees on in near real time. Across planets there is no shared "now": by the time Mars learns of an Earth block, Earth has moved on. A multiplanetary currency must therefore work without a single global order of events.

## 2. Prior work

Two serious approaches exist. Both solve part of the problem, and both leave Mars either dependent or isolated.

| Approach | How it works | What it leaves unsolved |
| --- | --- | --- |
| [Marscoin](https://martianrepublic.org/academy/marscoin-story) (since 2014) | A separate proof-of-work chain with 123-second blocks and its own miners, plus an on-chain governance layer with one vote per citizen | A different currency from Earth's, so every interplanetary payment carries exchange-rate risk and a separate monetary policy |
| [Bitcoin as an Interplanetary Monetary Standard](https://arxiv.org/pdf/2508.20591) (Puente & Puente, 2025) | Bitcoin stays the monetary base on Earth; Mars runs a pegged sidechain or a federation with 1:1 pegged assets; relays sign tamper-evident transit receipts; Lightning timelocks are widened by the round-trip light time plus a jitter allowance | Mars depends on Earth's chain and on a federation; the authors accept split fee markets and FX-like spreads, and do not solve fairness across planets |

This paper keeps what works in both, a local chain for local speed and light-time-aware timelocks, and adds what neither offers: one currency with one supply, held by worlds that are equals.

## 3. Design principles

Six principles follow from the physics. Every later section must satisfy all six.

1. **No shared present.** The system never requires all worlds to agree on one order of events in real time.
2. **Local finality.** A payment between two people on the same world confirms at that world's speed, regardless of distance to any other world.
3. **Global scarcity.** There is one currency with one total supply, and no world can create more than its share.
4. **Equal sovereignty.** No world's chain depends on another's to function; Earth is a peer, not a parent.
5. **Physics-aware settlement.** Rules for moving value between worlds are computed from light time and published orbital data, not chosen arbitrarily.
6. **Autonomy under blackout.** Each world keeps operating normally when it cannot reach the others, for as long as the blackout lasts.

## 4. Architecture: sovereign chains for each world

The system is a federation of home chains, one per world, joined by a settlement layer that needs no trusted intermediary.

- **Home chains.** Earth, the Moon and Mars each run their own chain with their own validators and a block time suited to local use. Each home chain has its own history; there is no single global ledger.
- **Mutual light clients.** Every home chain tracks the block headers of every other home chain, relayed across space. A Martian node can therefore verify, by itself, that a transaction is final on Earth's chain, signed by more than two thirds of Earth's validators, without trusting a federation. Each header travels with a zero-knowledge proof that the chain behind it followed the rules (section 5).
- **Burn-and-mint transfers.** To move value from Earth to Mars, coins are destroyed on Earth's chain. Once Earth's headers and proofs reach Mars and show the burn final, the same amount is created on Mars's chain. Total supply never changes. Every burn carries a unique identifier, and the receiving chain records each identifier once it has minted against it, so the same burn can never be claimed twice. In cryptography such a record is called a nullifier.
- **Relay network.** Any party can relay headers and proofs between worlds; relays cannot forge anything, only delay it. Transit receipts of the kind proposed by Puente & Puente can be used as evidence of delay.

The result: speed is local, trust is cryptographic and distance only adds waiting time, never risk.

## 5. Monetary policy: one currency, one issuance schedule

All worlds share one currency and one issuance rule written into the protocol. New coins pay for each world's security, scarcity comes from halvings and fee burning, and no world can create more than the rule allows. Because issuance never stops entirely, the protocol guarantees an issuance policy, not a maximum supply: the most coins that can exist at any future date is known in advance, but there is no final cap.

- **One global clock, bootstrap by world age.** Total issuance follows one global clock that halves every 52 epochs of 30 days, about 4.27 years, whatever the number of worlds. Each new world also receives a bootstrap grant from the reserve on a clock of its own, which starts on the day it is admitted and halves at the same interval. The interval is the same for every world, so no colony is favoured by its orbit; it also equals two Earth–Mars synodic periods, so every Martian halving falls at the same point in the cycle of launch windows and conjunctions. A colony founded in 2060 therefore receives its largest support in its first years, when it is most fragile, instead of being born into a system that has already halved many times.
- **Tail emission.** Halvings stop at a minimum reward that continues forever, so validators and provers are always paid. Because this minimum is a fixed amount while the total supply grows, the inflation rate falls steadily towards zero. The minimum is one sixteenth of the initial reward, reached after four halvings. Tail emission follows Monero, which adopted a permanent minimum reward in 2022.
- **Fee burning.** Part of every transaction fee is destroyed. When the coins burned exceed the tail emission, total supply shrinks, so the currency becomes scarcer the more it is used, while security stays funded even if activity falls. In the long run supply settles where the coins issued equal the coins burned, so the more the currency is used, the scarcer it becomes. Fee burning follows Ethereum, which has destroyed part of every transaction fee since 2021.
- **Issuance split: 20% floor, 80% activity.** In each period, a fifth of all new issuance is shared equally among mature worlds (section 14), a security floor that lets even a colony of a few hundred people pay for strong security. The rest is shared in proportion to the fees each world has burned, rewarding real economic activity. This part is a maximum, not a promise: no world receives more than the fixed ratio of issuance per burned coin set by the anti-fraud rule below, and any part of the activity share that this cap leaves unpaid is never created.
- **Budgets fixed one epoch ahead.** During a blackout a world cannot know its current share of global activity, so the activity share of issuance is never computed live. Time is divided into epochs, and each world's budget for an epoch is calculated from burns proven in an earlier epoch, which every world has already received. Because conjunction dates are known decades in advance, epoch boundaries are placed so that every budget is fixed before a blackout begins. Each world therefore enters a blackout knowing exactly how many coins it may issue, and every other world knows the same figure.
- **Every world computes the same budget.** Three rules ensure that all worlds reach the same figure. First, a world's burns count only if their proof was posted on its own chain by a deadline block height written inside the proof, never by the time the proof arrives, so every world counts the same proofs. Second, budgets are computed from burns older than the longest scheduled blackout plus the maximum light time, about one month, so every counted proof has physically reached every world; this delay is kept as short as physics allows, so that issuance follows a growing economy closely, and no exact rule can use fresher data (section 15). Third, if an unscheduled outage still leaves a proof missing, a world issues only its equal floor share and holds back its activity share until the missing data arrives and shows its true share. Coins may be issued late, but never twice, and a world that pretends not to have received a proof only delays its own issuance. Each deferred activity share carries a unique identifier that is recorded when it is paid, so it can be settled only once. The list of admitted worlds is fixed in the same way: a newly admitted world enters the budget calculation only from an epoch set at its admission, at least one budget delay later, so every world calculates with the same list.
- **Anti-fraud rules.** Each coin burned in fees earns its world at most half a coin of activity-based issuance: to gain 100 coins of issuance, a cheater would have to burn 200 coins in fake transactions, so faking activity always loses money. And only one world may be admitted per celestial body (section 9), so a body cannot be split into several worlds to collect several floor shares.
- **Reserve for future worlds.** A fixed portion of supply set aside at genesis funds each new world's bootstrap grant. Each new world receives one tenth of what remains in the reserve, so the reserve can never be exhausted and the earliest worlds, which carry the most risk, receive the most.
- **New worlds cannot print money, but they can capture the floor.** Any payment a world receives merely for existing invites the founding of empty worlds to collect it. Under an earlier rule, in which every world minted on its own clock, an outpost with no economy would have created 2.4 million PXA in 17 years, 60% of the entire simulated supply, and twenty such outposts would have left existing holders with 7% of their share. Three rules close this. Total issuance is fixed by the global clock and does not grow with the number of worlds. Bootstrap grants come only from the finite reserve. And the equal floor goes only to mature worlds, which have kept a full pool of validators present for a halving period and burned fees throughout. In simulation these rules hold: with 5, 20 or 100 empty outposts, issuance never exceeded the global pool in any epoch. They do not remove the incentive. The floor is split equally among mature worlds, so outposts take floor shares from real ones. With a floor of half the pool, 20 outposts captured 33% of all new coins; shrinking the floor helps less than expected, because the cap on activity issuance leaves much of the activity share uncreated, so even a 5% floor let them capture 19%. The floor is set at 20%: against 50%, it cuts the outposts' capture to 28% while leaving a genuine colony's worst month almost unchanged (in simulation, 3,364 PXA for Mars against 3,448), and it makes the currency scarcer. Going lower mainly weakens young colonies, which rely instead on the bootstrap grant. An outpost that keeps a full pool of people present for years is not distinguishable from a small colony, because it is one. The equal floor is therefore a subsidy for founding colonies, and with free entry, colonies will be founded for it until the floor share is worth no more than the cost of keeping an outpost alive. Three things cannot hold together: an equal floor per world, free founding of worlds, and a floor large enough to protect the genuine small colonies it was designed for. Proxima keeps the first two and limits the third: the floor is deliberately modest, and the part of it that founders of new outposts collect is accepted as a subsidy for colonization.
- **Issuance is proven, not trusted.** Headers alone cannot show how many coins a chain has created, so each home chain publishes with its headers a zero-knowledge validity proof: a short mathematical proof that every block followed the rules, including issuance and burning. Other worlds check the proof in milliseconds without replaying the chain, and refuse any coins from a chain whose proofs are missing or invalid.
- **One unit, different prices.** The coin is the same everywhere, but goods will cost different amounts on different worlds, because moving physical goods between planets is extremely expensive. That is the price of distance, made visible.

How a new world is recognized before it receives any issuance is addressed in section 9.

## 6. Interplanetary settlement: payments that respect the speed of light

Every rule for moving value between worlds is derived from the distance between them on that day, which the protocol knows in advance from public orbital data.

- **Ephemeris in the protocol.** Planetary positions are predictable decades ahead. Each home chain embeds the same published ephemeris, so every node computes the same one-way light time for any date without trusting anyone.
- **Finality before transfer.** A burn on the sending world is accepted on the receiving world only once a proof shows it final on the sending chain. Because finality by vote is absolute rather than probabilistic, the wait does not grow with distance: light time only delays delivery, and gives an attacker no extra time to build a competing history.
- **Light-aware payment channels.** For frequent payments, two parties open a channel and settle on-chain only at the end. Timelocks follow the rule proposed by Puente & Puente: round-trip light time plus a jitter allowance, converted into blocks; with a 22-minute one-way delay and 60 minutes of jitter they add 11 Bitcoin blocks of margin ([Puente & Puente](https://arxiv.org/pdf/2508.20591)). In this design the same rule is computed per pair of worlds from the embedded ephemeris.
- **Waiting, not trusting.** A payment from Earth to Mars always takes at least the light time plus the time to reach finality and the next proof. The design accepts that delay rather than hiding it behind a trusted federation.

**Validity proofs: automatic, hourly, with an express option.** The proofs that let worlds trust each other's issuance are produced and checked entirely by software.

- **Provers and verifiers are machines.** Any machine may generate proofs, and the first valid proof earns a fee, so proving is open to anyone and spends energy on useful work rather than on puzzles. Every node on every other world checks incoming proofs automatically.
- **Recursive STARK proofs.** Each proof certifies the previous proof and the new blocks, so a single proof of constant size, on the order of a hundred kilobytes, covers a chain's entire history. The first implemented proof, of the issuance rule, measures 111 to 185 KB and is checked in one to two milliseconds (section 13). STARKs need no trusted setup ceremony, which would be hard to coordinate across worlds, and are believed to resist quantum computers.
- **Proofs of finality, not only validity.** A proof that blocks followed the rules is not enough, because two conflicting histories could each follow the rules. Each proof therefore also shows that every block it covers was signed by more than two thirds of that world's registered validators, for example 61 of 90. A conflicting history would need at least 32 validators to sign twice, which is provable from their own signatures and costs each of them their entire bond (section 8).
- **One proof per hour by default.** Local payments never wait for proofs, because they become final through validator votes. Proofs are needed only when value leaves a world, and an interplanetary transfer already waits minutes for light, so an hourly schedule saves most of the energy at little cost.
- **Express proofs.** A sender who needs a transfer to leave sooner can pay a higher fee to trigger a proof immediately. The fee covers the energy, so the market, not the protocol, decides how much energy is spent on speed.
- **Blackouts.** After a conjunction, one recursive proof covers every block produced during the silence.

Proving, verifying, settlement, issuance and blackout handling require no human decision. Human institutions remain essential elsewhere: registering validators in person (section 8), building and launching anchors and judging admission challenges (section 9), and voting on rule changes (section 14). The design does not remove trust in people; it confines it to these points and makes each of them public.

## 7. Blackouts and autonomy

Solar conjunction cuts Earth–Mars communication for about two weeks roughly every two years, and its dates are known years in advance. The protocol treats it as a scheduled season, not an emergency.

- **Local life continues.** Each home chain keeps producing blocks and confirming local payments. Nothing on Mars waits for Earth.
- **Interplanetary transfers queue.** Burns made during a blackout are simply held until headers can cross again; no coins are lost and none are created twice.
- **Channels outlive the blackout.** Because the protocol knows the conjunction dates, timelocks on interplanetary channels automatically extend past the end of any blackout that falls inside them, so no one can be cheated by a counterparty who exploits the silence.
- **Issuance is unaffected.** Each world keeps issuing exactly the budget that was fixed for it before the blackout began (section 5), so global supply stays correct when contact resumes.

## 8. Security of each world: finality by vote

A young colony can never match Earth's computing power, so its chain is protected not by work but by votes from validators who are physically present on that world. Distance itself keeps Earth-based attackers out.

**Why work alone fails.** If a small world's chain were secured only by proof-of-work, miners on Earth could overpower it with a 51% attack and rewrite its history.

**Finality by vote.** A block becomes final when more than two thirds of the whole validator pool sign it. If the colony's network splits in two, at most one side can gather that many signatures, so two conflicting histories can never both become final; the smaller side simply waits until the network heals.

**Who can be a validator on a colony.** Each member of the validator pool must meet three requirements:

1. **A unique person.** Registration takes place in person and is vouched for by existing members, which is practical in a colony of a few hundred people.
2. **Physically present.** Other local nodes send timed challenges, and a validator must answer within milliseconds. Light needs minutes to travel from Earth, so only someone on the same world can respond in time. Physics cannot prove that something is far away, but it can prove that something is close. This test is the Proof of Lightcone, defined in section 9.
3. **A minimum bond.** Every validator locks a minimum deposit, set high enough that bribing any single validator is expensive. Cheating or failing to vote costs part of the bond.

**Every validator votes on every block.** All members of the pool, for example 90, vote on every block; with 90 validators, a block is final at 61 signatures. A verifiable random function, seeded by the previous block, privately selects which validator proposes each new block, so no one knows the next proposer in advance and the draw cannot be manipulated. Random sampling of smaller committees was considered and rejected: it only pays off with thousands of validators, and with a pool of 90 it made the chain less safe (see How safe is it?).

**Voluntary extra bond.** A validator may lock more than the minimum. This gives no extra voting weight and no better chance of proposing blocks, but it earns a proportionally larger share of the fees from the blocks they help finalize. Those who risk more earn more, without gaining more power.

**Penalties.** Signing two conflicting blocks at the same height is provable from the signatures themselves and costs the validator their entire bond. A validator who fails to vote loses a small part of their bond each time, and if a block is not signed within about three minutes a new proposer is drawn.

**Usable now, final later.** The network inside a world can itself split, for example when the link between two habitats fails, and a node cannot tell a validator that has crashed from one that is simply on the other side of the split. Removing validators that stop voting keeps the chain running after a crash, but during a split each side removes the other and both finalize conflicting histories; the simulator reproduces this within an hour (section 13). Never removing them is safe, but a crash of a third of the pool would stop the chain. The design therefore separates what people need at once from what must never be wrong:

- **Provisional blocks.** Blocks keep being produced every minute by whichever validators are reachable, so everyday payments are confirmed provisionally and never stop.
- **Finality.** A block becomes final only when validators holding more than two thirds of the total voting weight sign it. During a split neither side reaches that, so no conflicting history can become final. Large payments and every transfer to another world wait for finality.
- **Merge.** When a split heals, the provisional histories are combined: every payment that still fits is kept, and conflicting payments, which can only be double spends, are dropped.
- **Inactivity leak.** A validator that stops voting loses voting weight gradually, reaching zero after 28 days of continuous absence. After a real crash the remaining validators regain more than two thirds of the weight and finality resumes by itself: in simulation, six days after losing 35 of 90 validators.

**Notaries on other worlds.** The leak alone is not enough. If a split lasts long enough, each side loses the other's weight and both could finalize, and detecting the conflict afterwards would not recover funds that had already moved. Finality is therefore of two kinds. Strong finality, signed by more than two thirds of the whole pool, needs nothing else. Finality reached only because the leak has reduced the weight of absent validators counts only once more than half of the other worlds have recorded it on their chains. Each world records at most one such checkpoint per world and height, the first request to arrive, and its validity proofs check that it never records two. Any two majorities of the other worlds share at least one world, so however long a split lasts, two conflicting checkpoints can never both be recorded by a majority. If the requests arrive in an order that leaves neither side with a majority, both sides wait, and payments continue provisionally until the split heals.

**Strong and leak-based finality never contradict.** Notaries alone do not prevent one conflict: if a split leaves 61 validators on one side and 29 on the other, the 61 reach strong finality at once, while the 29, after enough leak, could reach leak-based finality and obtain stamps from notaries that have not yet heard of the 61's history. Two rules close this gap:

- **A majority of the full pool.** Leak-based finality also requires signatures from at least 46 of 90 validators, a majority of the full, unleaked pool. Any group of 61 and any group of 46 share at least 17 validators, so the two kinds of finality can contradict each other only if 17 validators sign both histories and lose their entire bonds. A colony still recovers by itself after losing up to 44 of 90 validators for good.
- **Notary memory.** Every notary receives each world's hourly proofs. A notary refuses to stamp a leak-based checkpoint if, during the leak period, it has received a final proof from that world on which the checkpoint does not build. Memory alone is not enough: dishonest validators can withhold their last signatures on one block until the notaries have stamped the other, then complete it, so that no strong proof exists while the notaries decide.
- **Late finality is notarized too.** Strong finality normally takes minutes. A block whose strong finality is completed only after the inactivity leak has run for its height counts across worlds only once a majority of notaries has stamped it, exactly like a leak-based checkpoint. Withholding signatures then gains nothing: the late block competes for the same stamps as its rival, and each notary stamps only one.

A contradiction would therefore require at least 17 validators willing to lose everything and, at the same time, an honest majority cut off from every other world for weeks while the dishonest minority keeps its link. In that one situation the safety threshold is 17 of 90, below one third, and this is a real limit of the design, not a detail. It follows from arithmetic that no voting rule escapes: with N validators, strong finality at Q signatures and a minimum of M for leak-based finality, the two can contradict only with Q + M − N double-signers, while recovery works after losing up to N − M validators. Raising one lowers the other. With M = 60 the threshold returns to 31, a full third, but a colony can then recover from the loss of only 30 validators. The minimum M is a local rule (section 14): each world chooses between surviving larger disasters and resisting larger conspiracies, and the default of 46 favours survival.

**Machine-checked.** These rules are specified in TLA+ (`Finality.tla`) and checked with the TLC model checker on a pool of 18 validators, scaled from 90: a block is strongly final at 13 signatures, leak-based finality needs at least 10, and three notary worlds stamp. The checker explores every order in which validators sign, notaries stamp and proofs arrive, with dishonest validators free to sign both blocks whenever it helps them most.

| Rules | Dishonest validators | Two final histories? |
| --- | --- | --- |
| Leak with no minimum | 0 | yes: the 61 / 29 case |
| Minimum of a majority, any single notary enough | 4 | yes |
| Minimum of a majority, majority of notaries | 4 / 5 | no / yes |
| Plus notary memory, honest majority reaching the notaries | 4 / 5 | no / yes, by withheld signatures |
| Plus late finality notarized, honest majority reaching the notaries | 7 / 8 | no / yes |
| Plus late finality notarized, honest majority cut off from every world | 4 / 5 | no / yes |

Scaled to 90 validators, the full rules are safe against up to 31 dishonest validators while the honest majority can reach any majority of notaries, which is the limit of any voting protocol with this quorum, and against up to 16 when the honest majority is cut off from every other world. Notary memory alone, which an earlier version of this design relied on, did not raise the threshold at all; the checker found the withheld-signature attack that a scenario-based simulation had missed.

In block-level simulation, splits of up to 60 days produced no conflicting finality with up to 30 of 90 validators dishonest and voting on both sides, in the scenarios simulated; without the notary, the same splits forked within 7 to 30 days. The exhaustive check above found an attack those scenarios did not include, and the rule that closes it. With two to five notary worlds and every possible order of arrival, the majority rule never let both sides finalize, while accepting a stamp from any single notary forked in most orders. From 31 dishonest validators, one side can reach strong finality alone, the general limit of any voting protocol in which a third of the validators cheat. After a crash of 35 validators, finality returned in six days plus a 40-minute round trip to the notary. In the 61 / 29 split, leak-based finality on the smaller side was reached after 21 days without the majority rule, and never with it. A world that is split internally and cut off from every other world at the same time finalizes nothing until contact returns, while payments continue provisionally.

**How safe is it?** With 90 validators and 61 signatures needed, any two sets of 61 validators share at least 32 members. Two conflicting blocks can therefore both become final only if at least 32 validators sign both, which no honest validator does. Strong finality stays safe as long as fewer than a third of the pool is dishonest, and this guarantee does not depend on the luck of any draw. The one exception, when recovery after a long isolation is in play, is stated above. If 30 or more validators stop voting, payments continue provisionally and finality returns once the inactivity leak described above has reduced their weight.

**Built on proven consensus.** The voting rules above follow the structure of established Byzantine fault-tolerant protocols such as Tendermint and HotStuff, which already handle proposer rotation, conflicting proposals and changes to the validator set. Each world runs a protocol from this family rather than a new one. The contribution of this design lies around local consensus: sovereign chains, interplanetary settlement, the Proof of Lightcone and a shared monetary policy.

**Why not smaller committees?** Drawing committees of 30 from the pool of 90, with 20 signatures needed, would be unsafe. Only 10 colluders in a committee could sign two conflicting blocks and show each to a different half of the honest members, making both final. With 30 dishonest validators in the pool, about 59% of committees would be exposed. Whole-pool voting removes this weakness.

**The role of AI.** An AI may audit the chain and flag anomalies, but it never votes: an AI validator is controlled by whoever runs it, which would reintroduce the trusted intermediary this design exists to remove.

**Earth: the same finality, a different filter.** Earth also finalizes by validator vote rather than proof of work. Every world must give the others the same kind of evidence, a certificate signed by more than two thirds of its validators, so that one rule checks them all; proof of work offers only probabilistic finality, and a young proof-of-work chain can be attacked with rented computing power. But Earth cannot use the colonies' filter: everyone is on Earth, so physical presence excludes no one, and registering billions of people in person is impractical. Earth's validators are therefore filtered by capital instead:

- **Seats of equal weight.** Anyone may register a seat by locking a fixed bond. Each seat has one vote, so locking more money gives more seats only at the full price of each one, and no seat counts more than another.
- **Every seat votes.** As on the colonies, all seats vote on every block, with signatures aggregated so that a certificate stays small. The chain is safe as long as attackers hold fewer than a third of all seats, which means putting a third of all bonds at risk of being lost. The bond per seat rises automatically if the number of seats grows beyond what the network can handle.
- **No random sampling.** Drawing a smaller pool each epoch was considered and rejected, for the same reason as on the colonies. Even with a pool of 1,000 drawn from all seats, an attacker holding 30% of the seats would control enough of the pool to finalize two conflicting blocks in about one epoch in a hundred.
- **Long memory.** A bond stays locked for six months after its seat is given up, and Earth's checkpoints are recorded by the other worlds as notaries. A new node starts from the latest checkpoint recorded by a majority of other worlds, so old validator keys bought cheaply cannot be used to rewrite history.

The trade-off is real: on Earth, security rests on money rather than on people and presence. Earth is also the world with the most value at stake, which is what makes large bonds possible.

## 9. Proof of world: the Proof of Lightcone and optimistic admission

A new world receives its share of the reserve only after its validators prove, with physics, that they are close to hardware already known to be on that world, and after a challenge period in which anyone can present evidence of fraud.

**What physics can and cannot prove.** A slow answer proves nothing, because anyone can wait before replying. A fast answer proves a great deal: no signal travels faster than light, so a reply that returns within a given time must come from within a known distance. Timing alone cannot prove that something is far away, but it can prove that something is near. Both facts are established in the literature on distance bounding, which began with Brands and Chaum in 1993; Zheng, Safavi-Naini and Ahmadi proved in 2014 that a lower bound on distance cannot be secured without physical assumptions.

**The Proof of Lightcone.** In physics, the light cone of an event is the region of space and time that its signals can reach. A validator proves it is inside an anchor's light cone by answering the anchor's random challenges within a tight window: a round trip under 1 millisecond places the validator within about 150 kilometres of the anchor. The same test is used for the presence requirement in section 8. The Proof of Lightcone is a distance-bounding protocol in which the verifier is a trusted device at the place to be proven. That is why it escapes the impossibility result of Chandran, Goyal, Moriarty and Ostrovsky, who showed that verifiers placed elsewhere cannot verify a position against provers who collude.

**Anchors.** Anchors are small sealed devices whose keys are generated and locked inside a secure chip before launch, and which travel to the new world on publicly observed launches. Anchors do not vote and hold no funds; they only answer challenges. Several anchors from different manufacturers, carried on different missions, are used, and a new world must prove proximity to a majority of them.

**Auditing anchors from Earth by geometry.** The weakest point of an anchor is its key: if the key were copied before launch, a device on Earth could answer in the anchor's name. Timing cannot expose this, because a nearby impostor can always add delay. Geometry can. Each anchor regularly broadcasts a signed radio beacon, and any group of radio observatories on Earth can measure where it comes from by interferometry, the technique space agencies use to navigate deep-space probes, which locates a transmitter in the sky to about a billionth of a radian: tens to hundreds of metres at the distance of Mars. With three or more stations the curvature of the arriving wavefront also gives the distance without any timing from the transmitter: for stations 10,000 km apart, a wave from Mars departs from a flat one by roughly 100 to 900 metres, against a measurement precision of the order of a centimetre. A copied key transmitting from Earth or from Earth orbit would arrive from the wrong direction with the wrong curvature.

This audit raises the cost of forging an anchor; it does not make forgery impossible. An attacker who could place a separate transmitter in the beam of every observing station, each sending a suitably delayed copy, would pass, which is the collusion attack of the impossibility result in physical form. The defence is practical: many independent observatories, chosen unpredictably, in addition to the secure chips, the public launches and the challenge period.

**Gradual release.** The new world's share of the reserve is released month by month, and only while its validators keep passing the Proof of Lightcone. A fraud would have to be sustained for years, not minutes.

**Optimistic admission.** A new world is admitted by evidence, not by vote:

1. Its validators pass the Proof of Lightcone near the anchors.
2. A six-month challenge period begins, during which the reserve is untouched.
3. Anyone may file a challenge, but only with evidence, for example that an anchor's key was extracted before launch.
4. Challenges are judged by a jury drawn at random from the validators of every existing world, with the same number of jurors from each world.
5. If no challenge succeeds, admission is automatic and the gradual release begins. Applications for a celestial body that already has a world are rejected, so no body can be split into several worlds.

**Why not automatic admission or a vote.** Automatic admission leaves no second line of defence if the anchors are fooled. A vote of existing worlds would let the largest world, at first Earth, veto newcomers to keep the reserve for itself. Optimistic admission keeps a second line of defence while making a political veto impossible: blocking a new world requires proof of fraud, judged by a jury in which every world has an equal voice.

**Where a device is, not who owns it.** The Proof of Lightcone shows where a device is, not who controls it. An Earth company may own hardware on Mars, just as foreign investors own assets in any country, and the design does not forbid that. What it prevents is attacking a world's chain from another world: validators must be people registered in person on that world who answer presence challenges themselves, so holding a validator seat requires people who are actually there.

## 10. What gives the currency value on each world

The currency is scarce everywhere, but what people trade for it differs by world, and those differences shape each local economy.

| World | What the local economy is likely to trade | Monetary consequence |
| --- | --- | --- |
| Earth | Capital, launch services, high-technology goods | Deepest liquidity; the main source of demand at the start |
| Moon | Water ice from the poles, rocket propellant made locally, manufacturing in low gravity | Propellant is the natural price anchor: it is needed by every mission that passes through |
| Mars | Life support, habitat space, locally made propellant and materials | A young, isolated economy that must keep working through blackouts, which makes local finality essential |

Energy shapes the design too. On the Moon and Mars every kilowatt is precious, which is one reason every world finalizes by vote rather than by proof of work, and computing power is spent only on useful validity proofs (sections 6 and 8).

**Prices across worlds.** The coin always moves between worlds at exactly one to one, because a burn on one world mints the same amount on another. Its purchasing power need not match. During a blackout no value can cross, so prices on Mars and on Earth can drift apart, much as the euro buys different amounts in different member states. When contact returns, transfers and arbitrage pull prices back towards each other, within the limit set by the cost of shipping goods. The two-week money blackout is unlikely to be what moves prices most. Money crosses in minutes outside conjunctions, but goods cross only in launch windows about 26 months apart and take months in transit. Standard storage theory then predicts that the price of imported goods on Mars rises steadily between arrivals, at the cost of holding stock, and falls when ships land: a sawtooth with the period of the launch window. How large that cycle is, and how it interacts with issuance, is an open question (section 16).

## 11. Rollout: Moon, then Mars, then beyond

The system is built in four phases, each of which must pass a test before the next begins.

1. **Simulation.** A simulator of Earth, Moon and Mars chains running on real orbital data, including conjunctions and attacks. *Gate: supply stays exact and no double-spend succeeds across ten simulated synodic cycles. Passed by simulator v0.1 (section 13).*
2. **Earth–Moon.** With a light time of about 1.3 seconds, the Moon is the safe place to prove the architecture: a sovereign lunar chain, burn-and-mint transfers with Earth and autonomous operation when the link is cut on purpose. *Gate: a full year of operation with deliberate outages and no loss of funds.*
3. **Earth–Mars.** The same system faces the real challenge: minutes of delay and two-week conjunctions. *Gate: a Martian chain that operates through a conjunction without losing local finality.*
4. **Beyond.** Asteroid belt, the moons of Jupiter and any future settlement, each joining as an equal home chain under the same issuance policy.

## 12. Attacks and failure modes

| Attack | How it works | Defence in this design |
| --- | --- | --- |
| Cross-world double-spend | Burn coins on Earth, get them minted on Mars, then rewrite Earth's history to un-burn them | A burn counts only once proven final by more than two thirds of the sending world's validators; undoing it would need a third of them to sign twice and lose their whole bond (sections 6 and 8) |
| Attack on a small world's chain | Earth has far more computing power than a young colony and could overpower Mars's chain | Finality by votes of validators physically present on that world; Earth-based validators cannot answer presence challenges in time (section 8) |
| Fake world | Someone on Earth launches a chain that claims to be "Mars" to capture the reserve for future worlds | Proof of Lightcone near anchors delivered on public launches, plus optimistic admission with a six-month challenge period judged by an equal jury (section 9) |
| Over-issuance | A home chain mints more than its share | Every world checks a zero-knowledge validity proof of each other chain's issuance; coins from a chain without valid proofs are refused at the border (section 5) |
| Blackout exploitation | Cheat a channel counterparty while they cannot respond | Timelocks extend automatically past every scheduled conjunction |
| Relay censorship | Relays drop or delay messages between worlds | Anyone can relay; relays can delay but never forge |
| Conflicting valid histories | A world presents two different histories, each of which follows the rules | Proofs must show finality by more than two thirds of validators; a second history needs at least 32 double-signers, who lose their entire bond (sections 6 and 8) |
| Replayed burn | The same burn is presented twice to mint coins twice | Every burn has a unique identifier that the receiving chain records when it mints (section 4) |

Two further attacks are handled by the monetary rules in section 5: faking economic activity, which always loses money because each burned coin earns at most half a coin of issuance, and splitting one celestial body into several worlds, which admission forbids.

## 13. Simulation results

An open simulator, version 0.2, tests the design on real orbital data over 22 years, from 2027 to 2049, about ten synodic cycles. It runs Earth, the Moon and Mars hour by hour, each with its own chain, and checks every rule below after each step.

**What the run includes.**

- Earth–Mars light delay computed from Kepler orbits: 3.2 to 22.2 minutes. The model reproduces the solar conjunctions of 2021, 2023 and 2026 to within days.
- Ten scheduled conjunctions of 10 to 17 days, about 80 random unexpected outages, and a forced 50-day outage of Mars in 2037.
- 46 internal network splits on the Moon and on Mars.
- Mars admitted in 2031 after a six-month challenge period.
- About 161,000 transfers between worlds.
- Attacks: replayed transfers, transfers sent to the wrong world, transfers from blocks that are not final, a Moon chain that over-issues for one epoch, fake activity on Mars and two fake world applications.

The monetary rules are those of section 5: halving every 52 epochs, a tail of one sixteenth of the first reward, 0.5 PXA of issuance per burned PXA and budgets from data two epochs old. Two amounts are placeholders: a global pool of 150,000 PXA per 30-day epoch at genesis, of which 20% is the equal floor, and a reserve of 5 million PXA, of which each new world receives one tenth of what remains, on its own halving clock.

| Test | Result |
| --- | --- |
| 1. No issuance outside the rules | Every world's issuance in every epoch equals exactly what the policy allows, recomputed with full information. Total supply matches issuance minus burns to the last kepler at the end of every epoch. The Moon's extra 25,000 PXA never reached another world: all 208 transfers from the faulty epoch were refused at the border. |
| 2. Local payments during blackouts | Provisional blocks were produced in every hour of the run on every world, through all conjunctions, outages and splits. |
| 3. No duplicates accepted | All 3,263 replayed transfers, 2,771 misdirected transfers and 563 transfers from non-final blocks were refused. All 46 local double spends made during splits were dropped at the merge. All 744 second claims on an activity share were refused. |
| 4. Settlement after reconnection | Each of 161,182 transfers was minted exactly once or refused at the border; one was still in flight when the run ended. Median Earth–Mars transfer time: 2 hours, set by the hourly proof schedule. Median during conjunctions: 7.7 days. Longest: 50 days, during the forced outage. |
| 5. Unexpected outage | The 50-day outage left three activity shares without data. Each world issued only its floor share, held the rest and settled it once when the data arrived. |
| 6. New worlds | Mars received its activity share from its first budget epoch, 469,000 PXA of bootstrap grant by 2049, and the equal floor from 2036, once mature. Total issuance never exceeded the global pool. A second application for Mars and a chain run from Earth were both rejected. |
| 7. Same budget everywhere | All 744 budget calculations made by the three worlds matched the full-information result: no disagreements. |

![New PXA issued per epoch by world: one global pool halves every 4.27 years; Mars earns its activity share from 2031 and joins the equal floor in 2036 once mature](figures/chart_issuance.png)

![Total PXA in circulation: supply grows to about 2.3 million by 2040, then shrinks as fee burning exceeds the falling issuance](figures/chart_supply.png)

![Earth–Mars transfer times: about 2 hours normally, up to 17 days during conjunctions and 50 days during the forced outage](figures/chart_latency.png)

**Fake activity loses money.** Doubling Mars's fee burns for two years with fake transactions cost the attacker 144,304 PXA and raised Mars's issuance by 63,011 PXA: a net loss of 81,293 PXA. With burn ratios of 0.25, 0.75 and 0.9, the same attack also lost money every time.

**The tests can fail.** To check that the simulator would catch a broken rule, rules were removed on purpose. Without nullifiers, 3,257 transfers were minted twice and the supply check failed in every epoch. With budgets computed from data one epoch old and no hold rule, the worlds disagreed on 743 budgets, 14,270 PXA were issued beyond the policy, and issuance exceeded the global pool in 37 epochs. With the one-epoch delay but the hold rule kept, nothing was issued wrongly, but almost every activity share had to wait, which is why the design uses two epochs.

**Robustness.** The same run with ten other random seeds produced no violation in any test.

**A first real proof.** One rule has been proven with real cryptography rather than modelled. Using the Winterfell STARK prover, a world proves that in every epoch of a halving period it issued at most its floor share plus half of what it burned two epochs earlier, that every amount was a whole number of keplers between 0 and 2^48, and that its public totals of coins issued and burned are exact. On Mars's simulated history for one halving period, 52 epochs, the proof is 111 KB at 127 bits of conjectured security, takes 11 milliseconds to produce and under one millisecond to check. A proof claiming one kepler above the cap in a single epoch, a false total, or a negative burn hidden as a field element was rejected. Over 65,535 epochs, more than five thousand years of monthly epochs, the proof grows only to 185 KB and is still checked in under two milliseconds. A second proof covers the full rule, including the division of the global pool among worlds: in every epoch, issuance equals the floor share plus the smaller of the world's pro-rata share of the activity pool and half its burns, exactly, with the division and the minimum proven by range-checked quotients and remainders. On the same 52 epochs it is 174 KB, produced in 16 milliseconds and checked in under one millisecond, and its proven total matches the simulator's to the kepler. Proofs claiming one kepler more, one kepler less, the larger term instead of the smaller, or a smaller total of burns than the public one were all rejected. These two proofs give integrity, not privacy: the prover used is not zero-knowledge. A third construction, built with the Plonky2 proof system, adds both privacy and recursion. Each world proves the full rule in zero knowledge, publishing a salted commitment to its burns and its total issuance but no per-epoch burn or issuance (147 KB, 4.6 seconds to prove). One system proof then verifies the three world proofs inside its own circuit and checks what no world can check alone: that all used the same pools and totals, that each epoch's total equals the sum of all worlds' committed burns, and that floors and pools follow from the period's global reward. It is 152 KB, takes 10 seconds to prove and 7 milliseconds to check, and publishes nine numbers. A world that claimed 100 PXA of burns it never made, or a floor one kepler larger, produced a valid proof of its own, and the system proof could not be made with it. That is the case for the second level: a world's proof shows only that it applied the rule to its inputs, and only a proof over all worlds shows those inputs were true. A third level chains the periods by cyclic recursion: one circuit verifies its own previous proof and the next period proof, and enforces that periods follow one another from the start, that the global reward halves on schedule, and that Mars's admission epoch never changes. The simulation's five periods, 260 epochs or about 21 years including Mars's admission and its immature years, fold into one 144 KB proof that is checked in 6 milliseconds and whose cumulative issuance matches the simulator's to the kepler. Skipping a period, changing the admission epoch midway, and continuing from a forged proof all failed. Whoever builds the system proof sees the burns; the per-epoch totals stay public because every world needs them; the circuits are built for a fixed set of three worlds; burns are not yet tied to block data; block validity and finality signatures are not covered; and the code has not been audited.

**A running network.** Testnet v0 runs the protocol as real processes. Earth, the Moon and Mars each run a BFT chain of four validators over TCP, using a Tendermint-style consensus written for the project, and an untrusted relay carries finalized epoch reports between them. The ledger applies section 5 block by block: fee burning, reports committed in signed headers, light clients that require more than two thirds of a world's signatures, issuance with the hold rule and the deadline, and burn-and-mint transfers with nullifiers. In a scripted run of 42 compressed epochs, one Moon validator crashed, Mars was cut off for four epochs, the relay forged, tampered with and replayed reports, and Earth lost two of four validators and halted for 27 seconds before its validators resynced. No world ever finalized two blocks at one height. The forged and tampered reports were rejected, and none of 850 cross-world transfers was minted twice. Shares were held during the blackout and the halt and settled afterwards, with Earth's late reports counted as zero. Every activity share matched the rule recomputed from the recorded reports, and the supply balanced to the kepler. The faults were crashes, not equivocation; time was compressed; all processes shared one machine; and the reports are not yet the inputs of the ZK proofs.

**Limits.** The simulator tests the logic of the design, not an implementation. Apart from the issuance proofs above, zero-knowledge proofs are modelled as valid or invalid rather than computed, chains are simulated hour by hour with block-level behaviour tested separately, the economy is a simple model of fees and population, and the starting reward and reserve are placeholders. All figures in this section are from simulator v0.2, which implements the global pool of section 5. The results show that the rules hold together under realistic physics and the attacks tried; they do not prove the protocol secure. Formal proofs and independent review are the next steps.

## 14. Governance

The worlds check each other's proofs, so some rules must stay identical everywhere, yet no world can be forced, real-time voting across planets is impossible, and populations will differ by orders of magnitude for a century or more. Bitcoin changes its rules only when almost everyone chooses to run new software, which makes change deliberately hard. Proxima keeps that spirit and makes it explicit by separating rules into four levels.

| Level | What it covers | Who decides |
| --- | --- | --- |
| Local | Block time, local fees, bond sizes and anything else that affects only one world's chain | That world alone |
| Shared | Proof formats, settlement rules and new features that every world must verify | More than two thirds of mature worlds, with each vote open for at least one Earth–Mars synodic period |
| Constitutional | The monetary policy of section 5: halvings, tail emission, fee burning, the issuance split | Every mature world, unanimously; a change activates two halving periods, about 8.5 years, after approval |
| Entrenched | Three limits below | No vote, not even a unanimous one |

**One world, one vote.** Each mature world has exactly one vote, whatever its population: Earth is a peer, not a parent. The protocol counts only each world's signed answer; how a world forms it, by referendum of residents, by its validators or by an assembly, is a local rule. A vote stays open for at least one Earth–Mars synodic period, about 26 months, so that no world can be outvoted during a conjunction.

**Mature worlds.** Admission by evidence (section 9) gives a world its economic rights from the first day, but it cannot stop a group from founding many small outposts, one per asteroid, to gather votes. Voting rights therefore wait until a world is mature, which requires three things at once:

1. **People.** A full validator pool of distinct persons registered in person, continuously proven present by the Proof of Lightcone.
2. **Time.** At least 52 epochs, one halving period, since admission.
3. **Activity.** Fees burned in every epoch of that period above a minimum set low enough for a small, genuine colony to meet. Burned coins are destroyed, so this activity cannot be faked without losing money.

Buying votes by multiplying worlds would mean keeping a full pool of people on each outpost for years and burning fees on each every month. A group that does all of that is, in practice, a real colony.

**Entrenched limits.** Unanimity alone does not protect holders, because every world could agree to pay itself. No change, however approved, may:

1. **Issue without limit.** The tail can never be raised above twice its original value: one eighth of the initial reward per world per epoch. This leaves room to correct a tail that proves too low, but never to flood the currency, and total issuance stays bounded by a fixed amount per epoch forever. Admitting a world never increases it.
2. **Treat worlds differently.** Every monetary rule applies equally to every world; no rule may name a world to favour it.
3. **Touch existing coins.** No change alters any balance or applies retroactively.

These limits are part of the verification that each world runs on the others' proofs: a chain that issued beyond the ceiling would be refused at the border, like the over-issuing chain in section 13. No software rule is unchangeable in an absolute sense, and Bitcoin's supply cap is in the end protected the same way: removing these limits would require a hard fork that every holder can see and refuse.

## 15. The general result: the value of a known schedule

The budget rules of section 5 are an instance of a general result, developed in a companion paper, *The Value of Knowing When You Will Be Silent* (in the `theory/` folder of the repository). It does not depend on money or on space.

**The problem.** Several independent nodes must each decide, at fixed times, a value that depends on everyone's data, exactly and without waiting. The only choice is how old the data used may be.

**Three theorems.**

1. *Not knowing the schedule is expensive.* A protocol that knows only how long a silence may last, but not when, must always use data older than the longest silence plus the longest delay, even while every link is healthy and even if silences are rare.
2. *Knowing it is optimal.* A protocol that knows the schedule can use the freshest data the schedule guarantees has arrived. Between Earth and Mars, and among Earth, the Moon and Mars, no protocol of any kind can use fresher data at any decision.
3. *Surprises cost time, never correctness.* When an unscheduled outage breaks the plan, holding the data-dependent part keeps every output exact, and nothing exact can be faster.

The budget rule of section 5 is the second theorem at monthly granularity, and the hold rule is the third. A TLA+ model of the rules, checked exhaustively on small instances, is published with the simulator.

**The 2T/P law.** For a link that is silent for a time P once every period T, knowing the schedule makes decisions fresher by a factor that tends to 2T/P as data moves faster. Measured on real orbits from 2027 to 2049:

| Link | Silences | Decisions fresher by, with data sealed hourly |
| --- | --- | --- |
| Earth–Mars | 10, of 10 to 17 days | 96× measured on the exact plan (100× by the closed form) |
| Earth–Venus | 17, of 1 to 16 days | 80× |
| Earth–Jupiter | 20, of 4 to 6 days | 60× |
| Earth–Saturn | 13, of 1 to 5 days | 47× |

**What it means for Proxima.** With monthly epochs the gain is small, because sealing and the epoch length dominate. With daily budgets, issuance would follow each world's real economy with data about a week old instead of 24 days old, and with hourly budgets about four hours old instead of 17 days, at no cost in safety. Shorter epochs with schedule-aware cutoffs are the natural next version of the monetary rules.

**Beyond space.** The same result applies to any system with planned silences: database replicas with maintenance windows, satellites with scheduled ground contacts, vessels and remote stations with daily contact hours. It is strongest where silences are rare and long: for a four-hour maintenance window once a month, the closed form gives a factor above 300.

## 16. Open questions

Most questions raised in earlier drafts are now answered in the sections above. What remains open is listed here.

1. **Proof of world.** Largely addressed in section 9. A copied anchor key can be exposed by interferometric audits from Earth. Still open: how many anchors a world needs, how many independent observatories an audit needs, and the fact that any proof of presence shows where a key is, not who controls it.
2. **Small-world security.** Largely addressed in section 8. Still open: the size of the minimum bond, and how presence challenges work when the colony has very few nodes.
3. **Consensus per world.** Addressed in section 8: every world finalizes by vote with an established Byzantine fault-tolerant protocol of the Tendermint or HotStuff family; colonies filter validators by person, presence and bond, Earth by bonded seats of equal weight. Still open: the bond per seat and the maximum number of seats.
4. **Issuance shares.** Addressed in section 5: halving every 52 epochs for every world, a tail of one sixteenth of the initial reward, and half a coin of issuance per burned coin. Still open: the size of the initial reward and of the reserve.
5. **Governance.** Addressed in section 14. Still open: the minimum activity for a mature world, and how a world that refuses a shared change continues to settle with the others.
6. **Units.** Addressed: one unit, the PXA, on every world, divisible into 100,000,000 keplers (see The currency).
7. **Purchasing power across worlds.** How large is the price cycle that the launch-window calendar imposes on a colony, and how do prices on different worlds diverge and converge (section 10)? And how much colonization does the equal floor buy, and at what cost to holders, in an economy richer than the simulator's (section 5)?

## Sources

- [Bitcoin: A Peer-to-Peer Electronic Cash System](https://bitcoin.org/bitcoin.pdf), Satoshi Nakamoto (2008).
- [Bitcoin as an Interplanetary Monetary Standard with Proof-of-Transit Timestamping](https://arxiv.org/pdf/2508.20591), Jose E. Puente and Carlos Puente, arXiv (2025).
- [Marscoin: Twelve Years Building a Currency for Another World](https://martianrepublic.org/academy/marscoin-story), The Martian Republic (self-published).
- [NASA's Mars Fleet Will Still Conduct Science While Lying Low](https://www.nasa.gov/solar-system/planets/mars/nasas-mars-fleet-will-still-conduct-science-while-lying-low), NASA.
- [The latest gossip on BFT consensus](https://arxiv.org/abs/1807.04938), Ethan Buchman, Jae Kwon and Zarko Milosevic, arXiv (2018). The Tendermint protocol.
- [HotStuff: BFT Consensus in the Lens of Blockchain](https://arxiv.org/abs/1803.05069), Maofan Yin and others, arXiv (2018).
- [EIP-1559: Fee market change for ETH 1.0 chain](https://eips.ethereum.org/EIPS/eip-1559), Ethereum Improvement Proposals.
- [Tail emission](https://getmonero.org/resources/moneropedia/tail-emission.html), Moneropedia, the Monero Project.
- [Proxima simulator v0.1: code and data](https://github.com/shadowbench/PROXIMA), the Proxima authors.
- [Position Based Cryptography](https://eprint.iacr.org/2009/364), Nishanth Chandran, Vipul Goyal, Ryan Moriarty and Rafail Ostrovsky, CRYPTO 2009.
- [Distance Lower Bounding](https://eprint.iacr.org/2014/888), Xifan Zheng, Reihaneh Safavi-Naini and Hadi Ahmadi (2014).
- [Delta-Differential One-way Ranging](https://deepspace.jpl.nasa.gov/dsndocs/810-005/210/210E.pdf), NASA Deep Space Network, module 210 (2023).
