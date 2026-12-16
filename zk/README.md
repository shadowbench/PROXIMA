# Proxima: real STARK proofs of issuance

**See also `recursive/`:** zero-knowledge proofs per world, folded into one proof for the whole system (Plonky2).

Two provers built on the [Winterfell](https://github.com/facebook/winterfell) STARK library (0.13.1). Both use data from Mars, epochs 156 to 207 (one halving period) of simulator v0.2, seed 7.

Run: `cargo run --release --bin cap` and `cargo run --release --bin rule` (Rust 1.97). Outputs are in `../results/zk_issuance_proof.txt` and `../results/zk_rule_proof.txt`.

## 1. `cap`: issuance never exceeded the cap

`src/bin/cap.rs` proves that in every epoch, issuance was at most the world's floor share plus half of what it burned two epochs earlier. It also proves that every amount was a whole number of keplers between 0 and 2^48, and that the public totals of coins issued and burned are exact. Data: `mars_epochs.csv`.

| Case | Result |
|---|---|
| Honest Mars history, 52 epochs | accepted: 111 KB proof, 127-bit conjectured security, 11 ms to prove, under 1 ms to verify |
| One kepler above the cap in one epoch | rejected |
| Honest history, false total claimed | rejected |
| A negative burn hidden as a field element | rejected |
| 255 / 4,095 / 65,535 epochs | accepted: 124 / 152 / 185 KB, proved in 0.03 / 0.7 / 13 s, verified in 1-2 ms |

## 2. `rule`: issuance equalled the full rule, exactly

`src/bin/rule.rs` proves, for every epoch t, that

    issued_t = floor_t + min( floor(pool_t * b_{t-2} / total_t), floor(b_{t-2} / 2) )

where floor_t is the world's equal floor share, pool_t the activity part of the global pool, total_t the burns of all worlds two epochs earlier, and b the world's own burns. This includes the division of the pool among worlds, the part that depends on other worlds' data. Division and the minimum are proven with range-checked quotients, remainders and slacks (48-bit decompositions). The largest intermediate product is 80 bits, well inside the 128-bit field. Data: `mars_rule.csv`.

| Case | Result |
|---|---|
| Honest Mars history, 52 epochs | accepted: 174 KB proof, 127-bit conjectured security, 16 ms to prove, 0.8 ms to verify; proven total equals the simulator's (21,945,190,268,704 keplers) |
| One kepler more than the rule allows, in one epoch | rejected |
| One kepler less than the rule allows, in one epoch | rejected (the rule is an equality, not a cap) |
| Takes the larger of the two terms instead of the smaller | rejected |
| Divides by a smaller total of burns than the public one | rejected |

## What these proofs do not do

- **They are not private.** Winterfell 0.13 proofs are not zero-knowledge, and in `rule` all inputs are public anyway: anyone could recompute the issuance. What the proofs add is integrity and a short certificate. They are the building block for private burns and for aggregation.
- **No recursion yet.** Folding every world's history into one constant-size proof would need a recursive STARK system.
- **Block validity is not covered.** The proofs do not show that blocks were valid or signed by a two-thirds quorum.
- **Security is conjectured.** It is Winterfell's conjectured security for these parameters, not a proven bound. The code has not been audited.
