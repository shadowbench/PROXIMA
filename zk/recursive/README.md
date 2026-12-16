# Proxima: recursive, zero-knowledge proofs of issuance

Built on [Plonky2](https://github.com/0xPolygonZero/plonky2) 1.1. Two programs:

- `src/bin/history.rs` is the main one. It proves **21 years of issuance (260 epochs, five halving periods) in one 144 KB proof**, using cyclic recursion. Data: `../history.csv`, exported by `simulator/export_zk_history.py`.
- `src/bin/period.rs` is the earlier one-period version, described further down. Data: `../worlds_rule.csv`.

Run: `./run.sh` for the history, or `RUSTC_BOOTSTRAP=1 cargo run --release --bin period`. Rust 1.97 works: Plonky2 uses nightly-only features, which `RUSTC_BOOTSTRAP=1` enables on stable. Outputs: `../../results/zk_history_proof.txt` and `../../results/zk_recursive_proof.txt`. The history run takes about 3.5 minutes on two CPU cores.

## History: one proof for the whole issuance record

There are three levels of proof.

1. **World proof (zero-knowledge).** There is one per world per period. In every epoch the world issued exactly floor + min(⌊pool · b / total⌋, ⌊b / 2⌋). In the two genesis epochs, the equal genesis share replaces the second term. Here b is the world's burn from two epochs earlier, as the rule counts it. Burns stay behind a salted Poseidon commitment.
2. **Period proof (zero-knowledge).** There is one per period. It verifies the three world proofs and checks:
   - all worlds used the same pools and totals, and each total equals the sum of the committed burns;
   - floors, pools and genesis shares follow from the period's global reward R, the period index k and Mars's admission epoch m;
   - Mars counts as a member from m, its burns count from m + 2, and it receives a floor from m + 52.
3. **History proof.** One circuit verifies its own previous proof and the next period proof. It enforces that:
   - periods follow one another from k = 0;
   - R starts at 3 × 50,000 PXA and halves each period, never going below the tail;
   - m never changes.

   It carries the cumulative issuance and a hash chain of every period's results. The last proof covers the whole history, and its size does not grow with the number of periods.

| Period | Epochs | R per epoch | Issued (proven = simulator) | Cumulative |
|---|---|---|---|---|
| 0 | 0-51 | 150,000 PXA | 1,959,392.93 PXA | 1,959,392.93 |
| 1 | 52-103 | 75,000 | 1,169,192.92 | 3,128,585.84 |
| 2 | 104-155 | 37,500 | 868,825.05 | 3,997,410.89 |
| 3 | 156-207 | 18,750 | 659,608.83 | 4,657,019.73 |
| 4 | 208-259 | 9,375 | 486,661.25 | 5,143,680.98 |

**Final proof: 144 KB, verified in 6 ms.** It publishes 8 numbers plus the circuit's own key: the last period, its R, Mars's admission epoch, the cumulative issuance and the hash chain. The hash chain matches one recomputed from the five published period results.

Proving cost per period: 13 s for three world proofs, 9.5 s for the period proof and 4 s for the history step. That is about 3 minutes in total for 21 years. Mars's admission (epoch 57), its immature years and the genesis epochs are all inside the proven history.

| Cheat | Result |
|---|---|
| 1. Mars issues one kepler more than the rule | constraints cannot be satisfied |
| 2. Mars takes a floor while still immature | **its own proof is valid**; the period proof cannot be made |
| 3. Mars counts burns from before its admission, with every total adjusted to match | the period proof cannot be made |
| 4. All worlds agree to prove period 3 with period 2's reward | the period proof cannot be made |
| 5. History skips a period | the history proof cannot be made |
| 6. History changes Mars's admission epoch midway | the history proof cannot be made |
| 7. History continues from a forged previous proof with an invented cumulative total | the history proof cannot be made |
| 8. Final proof with its cumulative issuance edited by one kepler | rejected by the verifier |

## One period, in detail (`period.rs`)

**Level 1: one proof per world.** Each world proves that in every epoch it issued exactly floor + min(⌊pool · b / total⌋, ⌊b / 2⌋), where b is what it burned two epochs earlier. Its burns stay hidden. The proof publishes the floors, pools and totals, which every world needs anyway, a salted Poseidon commitment to its burns, and its total issuance. Products reach 82 bits, above the 64-bit field, so the division is checked over the integers with 24-bit limbs and range-checked carries.

**Level 2: one proof for the system.** A single proof verifies the three world proofs inside its circuit. It then checks what no world can check alone:
- all three used the same pools and totals;
- each epoch's total equals the sum of all worlds' committed burns;
- the floors and pools follow from the period's global reward R (20% floor split equally, 80% activity pool);
- the grand total never exceeds 52 · R.

It publishes 9 numbers: R, a hash of the totals, each world's total issuance and the grand total.

## Results

| | Size | Prove | Verify |
|---|---|---|---|
| Each world proof (Earth, Moon, Mars) | 147 KB | 4.6 s | 6.5 ms |
| System proof (verifies all three) | 152 KB | 10.4 s | 6.8 ms |

Each proven total equals the simulator's to the kepler. The system proof is about the size of one world proof: checking it costs the same whether it covers one world or three.

| Cheat | Result |
|---|---|
| 1. Mars issues one kepler more than the rule, in one epoch | constraints cannot be satisfied |
| 2. Mars takes the larger of the two terms | constraints cannot be satisfied |
| 3. Mars claims 100 PXA of burns it never made (gain 50 PXA) | **its own proof is valid**; the system proof cannot be made |
| 4. Moon claims a floor one kepler larger | **its own proof is valid**; the system proof cannot be made |
| 5. Honest proofs, Mars's burns opened with one kepler changed | the system proof cannot be made |
| 6. Honest system proof, grand total edited by one kepler | rejected by the verifier |
| 7. Honest system proof, presented with a different R | rejected by the verifier |

Cheats 3 and 4 show why the second level matters: a world's proof can only show that it applied the rule to the inputs it was given. Only a proof that sees all worlds can show that those inputs were true.

"Cannot be satisfied" means Plonky2's prover found that the witness breaks a constraint and refused to make a proof. A prover that went around it could make a proof, but that proof would fail verification unless the proof system is broken.

## Limits (both programs)

- **The aggregator sees the burns.** It opens every world's commitment to sum them. Published proofs reveal no world's burns, but whoever builds the system proof does.
- **The totals are public.** The total of all worlds' burns in each epoch is public, because every world needs it to compute its own budget. With three worlds, a world's burns are hidden only among the other two.
- **Fixed set of worlds.** The history circuit is built for Earth, the Moon and one admitted world. Admitting a fourth world needs a new circuit, or a circuit with spare slots. Mars's bootstrap grant comes from the reserve, not from issuance, and is not proven.
- **Burns are not tied to blocks.** Each world's burn figures are its own claim, checked only against the totals that all worlds use. Proving them from block data, and linking one period's last burns to the next, are open.
- **Blocks are not covered.** The proofs do not show block validity or finality signatures.
- **Unaudited.** The code has not been audited, and the salts in the demo are fixed rather than random.

An incidental finding from the data: in this period the per-world cap of half the burns always binds before the pro-rata share of the pool, so about 40% of the activity pool goes unissued.
