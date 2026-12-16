# Proxima: recursive, zero-knowledge proofs of issuance

Built on [Plonky2](https://github.com/0xPolygonZero/plonky2) 1.1 with `zero_knowledge = true`. Data: Earth, Moon and Mars, epochs 156 to 207 (one halving period), simulator v0.2, seed 7, exported by `simulator/export_zk.py` to `../worlds_rule.csv`.

Run: `./run.sh` (Rust 1.97; Plonky2 uses nightly-only features, which `RUSTC_BOOTSTRAP=1` enables on stable). Output: `../../results/zk_recursive_proof.txt`. The full run takes about 40 seconds on two CPU cores.

## Two levels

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

## Limits

- **The aggregator sees the burns.** It opens every world's commitment to sum them. Published proofs reveal no world's burns, but whoever builds the system proof does.
- **The totals are public.** The total of all worlds' burns in each epoch is public, because every world needs it to compute its own budget. With three worlds, a world's burns are hidden only among the other two.
- **One halving period, all worlds mature.** The circuit assumes three mature worlds with equal floors. Immature worlds, bootstrap grants, admissions and chaining one period's proof into the next are not yet covered.
- **Blocks are not covered.** The proofs do not show block validity or finality signatures.
- **Unaudited.** The code has not been audited, and the salts in the demo are fixed rather than random.

An incidental finding from the data: in this period the per-world cap of half the burns always binds before the pro-rata share of the pool, so about 40% of the activity pool goes unissued.
