# Proxima (PXA)

**Money without a shared present: a single currency for a multiplanetary civilization.**

Bitcoin assumes every participant learns about a new block within seconds. Between planets that fails: a signal takes 3 to 22 minutes between Earth and Mars, and the Sun blocks communication for about two weeks every two years. Proxima gives each world its own sovereign chain with local finality, one shared issuance policy, and settlement rules derived from the speed of light and published orbital data.

The central idea: separate what needs global coordination from what can run alone. Local payments never wait for other worlds; issuance is agreed in advance and settled late rather than wrongly.

- **Whitepaper:** [PDF](whitepaper/money-without-a-shared-present.pdf) or [Markdown](whitepaper/money-without-a-shared-present.md) (working draft 0.10)
- **Simulator:** [simulator/](simulator/) (v0.2, Python)
- **Results:** [results/](results/) (the exact output of every experiment)
- **Theory:** [theory/](theory/) (companion paper: the value of a known schedule, with proofs)
- **Zero-knowledge proofs:** [zk/](zk/) (STARK proofs of the issuance rule, plus [zk/recursive/](zk/recursive/): zero-knowledge world proofs folded into one 144 KB proof of 21 years of issuance, in Rust)
- **Testnet v0:** [testnet/](testnet/) (three BFT chains of four validators, light clients, the hold rule and burn-and-mint transfers, run under scripted crashes, a blackout and relay attacks)
- **Formal models:** [formal/](formal/) (TLA+ specifications of the budget rules and the finality and notary rules, checked with TLC)

## Simulator v0.2: what it shows

Earth, the Moon and Mars simulated hour by hour from 2027 to 2049 (about ten synodic cycles) on real orbital data, with scheduled conjunctions, random outages, a forced 50-day outage, internal network splits, the admission of Mars in 2031, about 161,000 interplanetary transfers and a set of attacks.

| Test | Result |
|---|---|
| No issuance outside the rules | Issuance matched the policy exactly in every epoch; supply matched to the last kepler |
| Local payments during blackouts | Never stopped |
| No duplicates accepted | 3,263 replays, 2,771 misdirected and 563 non-final transfers refused; all local double spends dropped |
| Settlement after reconnection | Every transfer minted exactly once or refused at the border |
| Unexpected 50-day outage | Activity shares held, then settled once |
| New world admission | Mars admitted correctly; two fake applications rejected |
| Same budget everywhere | 0 disagreements in 744 calculations |

Removing rules on purpose makes the tests fail (for example, without nullifiers 3,257 transfers are minted twice), and ten further random seeds give the same result. See section 13 of the whitepaper for details and limits: the simulator tests the logic of the design, not an implementation, and zero-knowledge proofs are modelled as valid or invalid rather than computed.

## Reproduce

Requires Python 3 and matplotlib (`pip install -r requirements.txt`).

```
cd simulator
python3 orbits.py                 # light delay and conjunction dates
python3 step2_experiments.py      # one world: voting, payments, crashes, splits
python3 step2b_experiments.py     # provisional blocks, merge, inactivity leak
python3 step2c_dishonest_split.py # splits with double-voting validators
python3 step2d_notary.py          # long splits with and without the notary rule
python3 step2e_multi_notary.py     # several notary worlds: any-notary vs majority rule
python3 step2f_strong_vs_leak.py   # strong vs leak-based finality: the majority rule and notary memory
python3 earth_pool.py             # why Earth does not sample a smaller pool
python3 value_of_schedule.py       # the value of knowing the schedule: data age with and without it
python3 solar_system.py            # the 2T/P law and the value of the schedule for Venus, Mars, Jupiter, Saturn
python3 frontier.py                # freshness against lateness without the schedule
python3 hub_rule.py                # exhaustive check of the hub rule (Theorem 4)
python3 core_rule.py 1 3           # brute-force optimality test of the core rule (Theorem 5), three nodes
python3 results.py                # the complete 22-year run, plus ten more seeds
python3 world_farming.py           # what an empty new world would receive under the v0.1 issuance rule
python3 farming_test.py            # the same attack against the v0.2 global pool
python3 mutation_tests.py         # rules removed on purpose
python3 charts.py                 # figures used in the whitepaper
```

Every run is deterministic: the same seed gives the same numbers as the files in `results/`.

## Status

Research draft. Not a token, not for sale, not deployed anywhere. Criticism, issues and independent reproductions are welcome.

## License

Code: MIT (see [LICENSE](LICENSE)). Whitepaper and figures: [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
