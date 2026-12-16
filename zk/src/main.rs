//! Proxima: a real STARK proof that a world followed the anti-fraud issuance rule.
//!
//! Statement proven, for one world over one halving period (one row per epoch):
//!   1. In every epoch t, issuance I_t is at most F + floor(B_{t-2} / 2):
//!      the world's floor share plus half of what it burned two epochs earlier.
//!   2. Every I_t and B_t is a whole number of keplers between 0 and 2^48,
//!      so nothing negative or wrapped around the field can hide new coins.
//!   3. The public totals are exact: total issued = sum of I_t, total burned = sum of B_t.
//! The verifier sees only F, the two burns before the period, and the two totals.
//! It never sees the per-epoch numbers.
//!
//! Built on Winterfell (https://github.com/facebook/winterfell), a STARK prover and verifier.

use std::time::Instant;
use winterfell::{
    crypto::{hashers::Blake3_256, DefaultRandomCoin, MerkleTree},
    math::{fields::f128::BaseElement, FieldElement, StarkField, ToElements},
    matrix::ColMatrix,
    AcceptableOptions, Air, AirContext, Assertion, AuxRandElements, BatchingMethod,
    CompositionPoly, CompositionPolyTrace, ConstraintCompositionCoefficients,
    DefaultConstraintCommitment, DefaultConstraintEvaluator, DefaultTraceLde, EvaluationFrame,
    FieldExtension, PartitionOptions, ProofOptions, Prover, StarkDomain, Trace, TraceInfo,
    TracePolyTable, TraceTable, TransitionConstraintDegree,
};

type E128 = BaseElement;
const BITS: usize = 48;

// column layout
const M: usize = 0; // cumulative issued
const BC: usize = 1; // cumulative burned
const I: usize = 2; // issued this epoch
const B: usize = 3; // burned this epoch
const B1: usize = 4; // burned one epoch earlier
const B2: usize = 5; // burned two epochs earlier
const H: usize = 6; // floor(B2 / 2)
const R: usize = 7; // B2 mod 2
const IBITS: usize = 8;
const BBITS: usize = IBITS + BITS;
const DBITS: usize = BBITS + BITS; // bits of the slack D = F + H - I
const WIDTH: usize = DBITS + BITS;

#[derive(Clone, Debug)]
pub struct PublicInputs {
    floor: E128,
    prev1: E128,
    prev2: E128,
    total_issued: E128,
    total_burned: E128,
}

impl ToElements<E128> for PublicInputs {
    fn to_elements(&self) -> Vec<E128> {
        vec![self.floor, self.prev1, self.prev2, self.total_issued, self.total_burned]
    }
}

pub struct IssuanceAir {
    context: AirContext<E128>,
    pub_inputs: PublicInputs,
}

fn pow2(k: usize) -> u128 {
    1u128 << k
}

impl Air for IssuanceAir {
    type BaseField = E128;
    type PublicInputs = PublicInputs;

    fn new(trace_info: TraceInfo, pub_inputs: PublicInputs, options: ProofOptions) -> Self {
        assert_eq!(WIDTH, trace_info.width());
        let mut degrees = vec![TransitionConstraintDegree::new(1); 5]; // M, BC, B1, B2, parity split
        degrees.push(TransitionConstraintDegree::new(2)); // R is a bit
        degrees.extend(vec![TransitionConstraintDegree::new(2); 3 * BITS]); // every bit is 0 or 1
        degrees.extend(vec![TransitionConstraintDegree::new(1); 3]); // I, B, D equal their bits
        IssuanceAir { context: AirContext::new(trace_info, degrees, 8, options), pub_inputs }
    }

    fn evaluate_transition<E: FieldElement + From<Self::BaseField>>(
        &self,
        frame: &EvaluationFrame<E>,
        _periodic_values: &[E],
        result: &mut [E],
    ) {
        let c = frame.current();
        let n = frame.next();
        let two = E::from(2u32);
        result[0] = n[M] - c[M] - c[I];
        result[1] = n[BC] - c[BC] - c[B];
        result[2] = n[B1] - c[B];
        result[3] = n[B2] - c[B1];
        result[4] = c[B2] - two * c[H] - c[R];
        result[5] = c[R] * (c[R] - E::ONE);
        let mut k = 6;
        for col in IBITS..WIDTH {
            result[k] = c[col] * (c[col] - E::ONE);
            k += 1;
        }
        let sum = |start: usize| {
            let mut acc = E::ZERO;
            for j in 0..BITS {
                acc += c[start + j] * E::from(E128::new(pow2(j)));
            }
            acc
        };
        let floor = E::from(self.pub_inputs.floor);
        result[k] = c[I] - sum(IBITS);
        result[k + 1] = c[B] - sum(BBITS);
        result[k + 2] = floor + c[H] - c[I] - sum(DBITS);
    }

    fn get_assertions(&self) -> Vec<Assertion<Self::BaseField>> {
        let last = self.trace_length() - 1;
        let p = &self.pub_inputs;
        vec![
            Assertion::single(M, 0, E128::ZERO),
            Assertion::single(BC, 0, E128::ZERO),
            Assertion::single(B1, 0, p.prev1),
            Assertion::single(B2, 0, p.prev2),
            Assertion::single(M, last, p.total_issued),
            Assertion::single(BC, last, p.total_burned),
            Assertion::single(I, last, E128::ZERO),
            Assertion::single(B, last, E128::ZERO),
        ]
    }

    fn context(&self) -> &AirContext<Self::BaseField> {
        &self.context
    }
}

pub struct IssuanceProver {
    options: ProofOptions,
    floor: u128,
}

impl Prover for IssuanceProver {
    type BaseField = E128;
    type Air = IssuanceAir;
    type Trace = TraceTable<E128>;
    type HashFn = Blake3_256<E128>;
    type VC = MerkleTree<Self::HashFn>;
    type RandomCoin = DefaultRandomCoin<Self::HashFn>;
    type TraceLde<E: FieldElement<BaseField = Self::BaseField>> =
        DefaultTraceLde<E, Self::HashFn, Self::VC>;
    type ConstraintCommitment<E: FieldElement<BaseField = Self::BaseField>> =
        DefaultConstraintCommitment<E, Self::HashFn, Self::VC>;
    type ConstraintEvaluator<'a, E: FieldElement<BaseField = Self::BaseField>> =
        DefaultConstraintEvaluator<'a, Self::Air, E>;

    fn get_pub_inputs(&self, trace: &Self::Trace) -> PublicInputs {
        let last = trace.length() - 1;
        PublicInputs {
            floor: E128::new(self.floor),
            prev1: trace.get(B1, 0),
            prev2: trace.get(B2, 0),
            total_issued: trace.get(M, last),
            total_burned: trace.get(BC, last),
        }
    }
    fn options(&self) -> &ProofOptions {
        &self.options
    }
    fn new_trace_lde<E: FieldElement<BaseField = Self::BaseField>>(
        &self,
        trace_info: &TraceInfo,
        main_trace: &ColMatrix<Self::BaseField>,
        domain: &StarkDomain<Self::BaseField>,
        partition_option: PartitionOptions,
    ) -> (Self::TraceLde<E>, TracePolyTable<E>) {
        DefaultTraceLde::new(trace_info, main_trace, domain, partition_option)
    }
    fn build_constraint_commitment<E: FieldElement<BaseField = Self::BaseField>>(
        &self,
        composition_poly_trace: CompositionPolyTrace<E>,
        num_constraint_composition_columns: usize,
        domain: &StarkDomain<Self::BaseField>,
        partition_options: PartitionOptions,
    ) -> (Self::ConstraintCommitment<E>, CompositionPoly<E>) {
        DefaultConstraintCommitment::new(
            composition_poly_trace,
            num_constraint_composition_columns,
            domain,
            partition_options,
        )
    }
    fn new_evaluator<'a, E: FieldElement<BaseField = Self::BaseField>>(
        &self,
        air: &'a Self::Air,
        aux_rand_elements: Option<AuxRandElements<E>>,
        composition_coefficients: ConstraintCompositionCoefficients<E>,
    ) -> Self::ConstraintEvaluator<'a, E> {
        DefaultConstraintEvaluator::new(air, aux_rand_elements, composition_coefficients)
    }
}

/// Build the execution trace from per-epoch (issued, burned) values.
fn build_trace(floor: u128, prev1: u128, prev2: u128, rows: &[(u128, u128)]) -> TraceTable<E128> {
    let trace_len = (rows.len() + 1).next_power_of_two().max(8);
    let mut cols = vec![vec![E128::ZERO; trace_len]; WIDTH];
    let (mut m, mut bc, mut b1, mut b2) = (E128::ZERO, E128::ZERO, prev1, prev2);
    for t in 0..trace_len {
        let (i, b) = if t < rows.len() { rows[t] } else { (0, 0) };
        let h = b2 / 2;
        let r = b2 % 2;
        // The honest slack; a cheater whose issuance exceeds the cap has no valid slack,
        // so we wrap around the field, which the 48-bit range check will reject.
        let d = (E128::new(floor) + E128::new(h) - E128::new(i)).as_int();
        cols[M][t] = m;
        cols[BC][t] = bc;
        let vals = [i, b, b1, b2, h, r];
        for (k, v) in vals.iter().enumerate() {
            cols[I + k][t] = E128::new(*v);
        }
        for j in 0..BITS {
            cols[IBITS + j][t] = E128::new((i >> j) & 1);
            cols[BBITS + j][t] = E128::new((b >> j) & 1);
            cols[DBITS + j][t] = E128::new((d >> j) & 1);
        }
        m += E128::new(i);
        bc += E128::new(b);
        b2 = b1;
        b1 = b;
    }
    TraceTable::init(cols)
}

fn options() -> ProofOptions {
    // 40 queries, blowup 8, 16 bits of grinding: about 136 bits of conjectured security
    ProofOptions::new(40, 8, 16, FieldExtension::None, 8, 31, BatchingMethod::Linear, BatchingMethod::Linear)
}

fn verify(proof: winterfell::Proof, pi: PublicInputs) -> Result<(), String> {
    winterfell::verify::<IssuanceAir, Blake3_256<E128>, DefaultRandomCoin<Blake3_256<E128>>, MerkleTree<Blake3_256<E128>>>(
        proof,
        pi,
        &AcceptableOptions::MinConjecturedSecurity(100),
    )
    .map_err(|e| format!("{e}"))
}

fn prove_and_verify(label: &str, floor: u128, prev1: u128, prev2: u128, rows: &[(u128, u128)], claim: Option<(u128, u128)>) {
    let trace = build_trace(floor, prev1, prev2, rows);
    let prover = IssuanceProver { options: options(), floor };
    let mut pi = prover.get_pub_inputs(&trace);
    let t0 = Instant::now();
    let proof = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| prover.prove(trace))) {
        Ok(Ok(p)) => p,
        Ok(Err(e)) => {
            println!("{label}: prover refused: {e}");
            return;
        }
        Err(_) => {
            println!("{label}: prover refused (constraint check failed)");
            return;
        }
    };
    let prove_ms = t0.elapsed().as_millis();
    let size = proof.to_bytes().len();
    let security = proof.conjectured_security::<Blake3_256<E128>>().bits();
    if let Some((ti, tb)) = claim {
        pi.total_issued = E128::new(ti);
        pi.total_burned = E128::new(tb);
    }
    let t1 = Instant::now();
    let verdict = verify(proof, pi.clone());
    let verify_ms = t1.elapsed().as_secs_f64() * 1000.0;
    match verdict {
        Ok(()) => println!(
            "{label}: ACCEPTED | proof {size} bytes, {security}-bit conjectured security, proved in {prove_ms} ms, verified in {verify_ms:.1} ms"
        ),
        Err(e) => println!("{label}: REJECTED by the verifier ({e})"),
    }
}

fn main() {
    let text = std::fs::read_to_string("mars_epochs.csv").expect("mars_epochs.csv");
    let mut lines = text.lines();
    let header = lines.next().unwrap();
    let get = |k: &str| -> u128 {
        header.split_whitespace().find_map(|p| p.strip_prefix(&format!("{k}="))).unwrap().parse().unwrap()
    };
    let (floor, prev1, prev2) = (get("floor"), get("prev1"), get("prev2"));
    let rows: Vec<(u128, u128)> = lines
        .map(|l| {
            let f: Vec<u128> = l.split(',').map(|x| x.parse().unwrap()).collect();
            (f[1], f[2])
        })
        .collect();
    let ti: u128 = rows.iter().map(|r| r.0).sum();
    let tb: u128 = rows.iter().map(|r| r.1).sum();
    println!(
        "Mars, epochs 156-207 (one halving period): {} epochs, floor {} PXA per epoch",
        rows.len(),
        floor / 100_000_000
    );
    println!("Public claim: issued {} PXA, burned {} PXA in total\n", ti as f64 / 1e8, tb as f64 / 1e8);

    prove_and_verify("1. Honest history", floor, prev1, prev2, &rows, None);

    let mut cheat = rows.clone();
    let cap = floor + prev2 / 2;
    cheat[0].0 = cap + 1; // one kepler above the cap in the first epoch
    prove_and_verify("2. Issues one kepler above the cap in one epoch", floor, prev1, prev2, &cheat, None);

    prove_and_verify("3. Honest history, but a smaller total is claimed", floor, prev1, prev2, &rows, Some((ti - 1, tb)));

    let mut neg = rows.clone();
    // a 'negative' burn: the field element -1, which would silently create coins
    neg[5].1 = (E128::ZERO - E128::ONE).as_int();
    prove_and_verify("4. Hides a negative burn", floor, prev1, prev2, &neg, None);

    println!("\nScaling: synthetic histories that follow the rule");
    for n in [255usize, 4095, 65535] {
        let mut rows = Vec::with_capacity(n);
        let (mut b1, mut b2) = (prev1, prev2);
        for t in 0..n as u128 {
            let b = 500_000_000_000 + (t * 7_919_000_017) % 200_000_000_000;
            let i = floor + b2 / 2 - (t % 3);
            rows.push((i, b));
            b2 = b1;
            b1 = b;
        }
        let years = n as f64 * 30.0 / 365.25;
        prove_and_verify(&format!("   {n} epochs ({years:.0} years)"), floor, prev1, prev2, &rows, None);
    }
}
