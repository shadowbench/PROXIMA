# Proxima testnet v0

A real network with no monetary value. Three worlds (Earth, the Moon, Mars) each run their own BFT chain of four validator processes, talking over TCP. An untrusted relay carries finalized epoch reports between the worlds. A load generator sends signed transfers, including cross-world transfers. Every key comes from a public seed.

Run: `cargo build --release && python3 run.py /tmp/proxima-testnet` (Rust 1.97, Python 3). It runs 42 epochs of 4 seconds, injects the faults below, and writes `results.json`. The run behind `../results/testnet_v0_results.json` took about 3 minutes on two CPU cores.

## What runs

- **Consensus** (`src/node.rs`). Tendermint-style rounds of propose, prevote and precommit, with locking, round changes on timeout, and skipping ahead on f + 1 later-round messages. With four validators per world, three signatures (more than two thirds) commit a block. Every validator re-executes each proposed block and checks its state hash. A restarted validator fetches and replays the whole chain from its peers.
- **Ledger** (`src/app.rs`), the whitepaper's rules applied block by block:
  - signed transfers, with a fee that is burned;
  - epochs on a global clock;
  - at each epoch close, a report of the world's fee burns and outgoing transfers, committed in the block header and so signed by the quorum;
  - issuance: the 20% floor is paid at the start of the epoch, and the activity share is min(pool · b / total, b / 2), computed from every world's report two epochs earlier;
  - **the hold rule**: if a report is missing, the activity share waits;
  - **the deadline**: a report whose closing block came after the epoch ended plus a grace period counts as zero burns;
  - halving with a tail.
- **Light clients.** A report from another world is accepted only if it carries a header signed by more than two thirds of that world's validators, and the reports match the hash in the header. Burn-and-mint transfers are minted once per transfer id; the id works as a nullifier.
- **Relay** (`src/relay.rs`). It follows each world's committed blocks and delivers reports after a delay. A control file can black out links, which holds the reports and resends them after, or make the relay attack.

Time is compressed: one epoch is 4 seconds instead of 30 days, and halving comes every 8 epochs. The reward is set small on purpose (120 PXA per epoch) so that the pro-rata share of the pool, not only the cap, decides issuance; it did in 112 world-epochs.

## Results of the scripted run

| Epoch | Event | What happened |
|---|---|---|
| 8 | One Moon validator crashes (1 of 4) | The Moon kept finalizing; 73 rounds needed a second try when the dead validator's turn came. Its longest gap between blocks was 1.1 s. |
| 12-16 | Mars blackout: no link either way | All three worlds held the activity shares for epochs 13 and 14 and paid them 1-2 epochs late, once the reports arrived. Floors were paid on time. |
| 20 | Forged Mars report (4 unknown keys, burns ×1000), and a tampered one (real header, altered burns plus an invented 1,000,000 PXA transfer) | Earth and the Moon each rejected both. Nothing was recorded and nothing was minted. |
| 22 | Relay replays all 66 reports that carried transfers | 44 duplicates ignored per world; no transfer minted twice. |
| 26-32 | Two Earth validators crash: Earth has no quorum | Earth halted for 27.5 s and **finalized nothing conflicting**. The Moon and Mars kept running and held the activity shares for epochs 28-31. When the two validators restarted from nothing, they resynced 400+ blocks. Earth's reports for epochs 26-31 closed late and counted zero, and every held share was then settled. |

End-of-run checks:

| Check | Result |
|---|---|
| Safety: heights where two validators of one world finalized different blocks | **0** of 1,467 heights |
| Every activity share recomputed from the reports each world recorded | **0** mismatches in 126 world-epochs; nothing still held at the end |
| Reports seen by different worlds with different values | 0 of 123 |
| Cross-world transfers | 850 sent, 850 minted, 0 minted twice, 0 minted without a burn |
| Supply: balances + in flight = genesis + issued − fees burned | **exact**, to the kepler |

## Limits

- **Own consensus, not CometBFT.** The Go module proxy is not reachable from this environment, so consensus is our own Tendermint-style implementation of about 400 lines. It is not production code: no evidence or slashing, a fixed validator set, a naive mempool, and a set of seen transactions that only grows.
- **Crash faults only.** Validators crash but do not equivocate, and Byzantine validators are not yet simulated. The relay is the only active attacker.
- **Not the real solar system.** Light delays are not to scale. Every process runs on one machine, sharing one clock.
- **Not yet linked to the ZK proofs.** The next step is a world's ZK proof that takes, as its inputs, the reports its light client verified. That would tie the proven burns to signed blocks.


## Centaura on the testnet

Each world also runs Centaura, the stable money of "Centaura: A Peer-to-Peer Stable Money System":
`src/centaura/` is an exact Rust port of the Python reference (v0.7). A differential test
(`ballast/tests/difftest.py` with `target/release/centaura_replay`) replayed 100 random worlds of
300 epochs through both: all 30,000 epoch closes were identical, to the micro-unit.

On the network, Centaura transactions ride in ordinary blocks and Centaura closes an epoch with every
Proxima epoch. The anchor reads one market per chain and dollar issuer (5 chains x 3 issuers);
on the testnet a market's proof is a signature by that market's key, standing in for a
light-client or storage proof. One market is compromised and reports half the price, and an
impostor posts readings for a market it does not control.

In the run (`run.py`, results in `results/testnet_centaura_results.json`), alongside every
Proxima fault and attack:

- a bank run at epoch 23 (a fifth of users exit 80% of their B at once) filled about
  81,000 B per world in one epoch within the 2% daily S cap; exit queues ended empty;
- Earth's halt (epochs 26 to 32) closed in safe mode, and minting stayed off for two more
  epochs until the auction traded again; epochs after the load stopped also closed in safe mode;
- the compromised market and the impostor never moved the anchor;
- B and S supplies matched their audit exactly on every world, and no two validators at the
  same height held different Centaura states.
