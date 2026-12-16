# Proxima: a real STARK proof of issuance

`src/main.rs` proves, with the [Winterfell](https://github.com/facebook/winterfell) STARK prover, that one world followed Proxima's anti-fraud issuance rule over one halving period:

1. In every epoch, issuance was at most the world's floor share plus half of what it burned two epochs earlier.
2. Every amount issued or burned was a whole number of keplers between 0 and 2^48, so no negative or wrapped-around value can hide new coins.
3. The public totals of coins issued and burned are exact.

The verifier sees only the floor, the two burns before the period and the two totals, never the per-epoch figures. The data in `mars_epochs.csv` is Mars's issuance and burns for epochs 156 to 207 from simulator v0.2, seed 7.

Run: `cargo run --release` (Rust 1.97). Output: `../results/zk_issuance_proof.txt`.

| Case | Result |
|---|---|
| Honest Mars history, 52 epochs | accepted: 111 KB proof, 127-bit conjectured security, 11 ms to prove, under 1 ms to verify |
| One kepler above the cap in one epoch | rejected |
| Honest history, false total claimed | rejected |
| A negative burn hidden as a field element | rejected |
| 255 / 4,095 / 65,535 epochs | accepted: 124 / 152 / 185 KB, proved in 0.03 / 0.7 / 13 s, verified in 1-2 ms |

**What this does not yet prove.** The world's floor share and its share of the global activity pool, which depend on other worlds' burns; that blocks were valid and signed by a two-thirds quorum; and recursion, which would fold a world's whole history into one constant-size proof. Security is Winterfell's conjectured security for these parameters, not a proven bound, and the code has not been audited.
