//! Proxima: a STARK proof that a world issued exactly what the full issuance rule allows.
//!
//! For every epoch t of one halving period, the proof shows:
//!   issued_t = floor_t + min( floor(pool_t * b_{t-2} / total_t) , floor(b_{t-2} / 2) )
//! where
//!   floor_t  is the world's equal floor share,
//!   pool_t   is the activity part of the global pool,
//!   total_t  is the total burned by all admitted worlds two epochs earlier,
//!   b_{t-2}  is what this world burned two epochs earlier.
//! floor_t, pool_t, total_t and the world's own burns are public inputs. Since all inputs are public,
//! anyone could recompute the issuance directly: this proof adds integrity and a short certificate,
//! not privacy (Winterfell 0.13 proofs are not zero-knowledge). It is the building block for later
//! steps: private burns, and one recursive proof covering every world.
//! Division and minimum are proven with range-checked quotients, remainders and slacks.

use std::time::Instant;
use winterfell::{
    crypto::{hashers::Blake3_256, DefaultRandomCoin, MerkleTree},
    math::{fields::f128::BaseElement, FieldElement, StarkField, ToElements},
    matrix::ColMatrix,
    AcceptableOptions, Air, AirContext, Assertion, AuxRandElements, BatchingMethod,
    CompositionPoly, CompositionPolyTrace, ConstraintCompositionCoefficients,
    DefaultConstraintCommitment, DefaultConstraintEvaluator, DefaultTraceLde, EvaluationFrame,
    FieldExtension, PartitionOptions, ProofOptions, Prover, StarkDomain, TraceInfo,
    TracePolyTable, TraceTable, TransitionConstraintDegree,
};

type E128 = BaseElement;
const BITS: usize = 48;

// main columns
const M: usize = 0; // cumulative issued
const BC: usize = 1; // cumulative burned
const I: usize = 2; // issued this epoch
const B: usize = 3; // burned this epoch
const B1: usize = 4; // burned one epoch earlier
const B2: usize = 5; // burned two epochs earlier
const H: usize = 6; // floor(B2 / 2)
const R: usize = 7; // B2 mod 2
const Q: usize = 8; // floor(pool * B2 / total)
const REM: usize = 9; // pool * B2 mod total
const S: usize = 10; // 1 if Q is the smaller of Q and H
const A: usize = 11; // activity share = min(Q, H)
// range-checked bit blocks
const QB: usize = 12;
const REMB: usize = QB + BITS;
const RSB: usize = REMB + BITS; // total - 1 - rem >= 0
const MINB: usize = RSB + BITS; // |H - Q|, with the sign fixed by S
const HB: usize = MINB + BITS;
const WIDTH: usize = HB + BITS;

#[derive(Clone)]
pub struct PublicInputs {
    floor: Vec<E128>,
    pool: Vec<E128>,
    total: Vec<E128>,
    burned: Vec<E128>,
    prev1: E128,
    prev2: E128,
    total_issued: E128,
    total_burned: E128,
}

impl ToElements<E128> for PublicInputs {
    fn to_elements(&self) -> Vec<E128> {
        let mut v = vec![self.prev1, self.prev2, self.total_issued, self.total_burned];
        for col in [&self.floor, &self.pool, &self.total, &self.burned] {
            v.extend_from_slice(col);
        }
        v
    }
}

pub struct RuleAir {
    context: AirContext<E128>,
    pi: PublicInputs,
}

impl Air for RuleAir {
    type BaseField = E128;
    type PublicInputs = PublicInputs;

    fn new(trace_info: TraceInfo, pi: PublicInputs, options: ProofOptions) -> Self {
        assert_eq!(WIDTH, trace_info.width());
        let n = trace_info.length();
        let degrees = degrees_for(n);
        RuleAir { context: AirContext::new(trace_info, degrees, 8, options), pi }
    }

    fn get_periodic_column_values(&self) -> Vec<Vec<E128>> {
        vec![self.pi.floor.clone(), self.pi.pool.clone(), self.pi.total.clone(), self.pi.burned.clone()]
    }

    fn evaluate_transition<E: FieldElement + From<Self::BaseField>>(
        &self,
        frame: &EvaluationFrame<E>,
        p: &[E],
        res: &mut [E],
    ) {
        let (fl, pool, total, pub_b) = (p[0], p[1], p[2], p[3]);
        let c = frame.current();
        let n = frame.next();
        let one = E::ONE;
        let two = E::from(2u32);
        let sum = |start: usize| {
            let mut acc = E::ZERO;
            for j in 0..BITS {
                acc += c[start + j] * E::from(E128::new(1u128 << j));
            }
            acc
        };
        res[0] = n[M] - c[M] - c[I];
        res[1] = n[BC] - c[BC] - c[B];
        res[2] = n[B1] - c[B];
        res[3] = n[B2] - c[B1];
        res[4] = c[B] - pub_b;
        res[5] = c[B2] - two * c[H] - c[R];
        res[6] = c[R] * (c[R] - one);
        res[7] = pool * c[B2] - c[Q] * total - c[REM];
        res[8] = c[S] * (c[S] - one);
        res[9] = c[A] - c[S] * c[Q] - (one - c[S]) * c[H];
        res[10] = sum(MINB) - c[S] * (c[H] - c[Q]) - (one - c[S]) * (c[Q] - c[H]);
        res[11] = c[I] - fl - c[A];
        res[12] = c[Q] - sum(QB);
        res[13] = c[REM] - sum(REMB);
        res[14] = total - one - c[REM] - sum(RSB);
        res[15] = c[H] - sum(HB);
        for (k, col) in (QB..WIDTH).enumerate() {
            res[16 + k] = c[col] * (c[col] - one);
        }
    }

    fn get_assertions(&self) -> Vec<Assertion<E128>> {
        let last = self.trace_length() - 1;
        vec![
            Assertion::single(M, 0, E128::ZERO),
            Assertion::single(BC, 0, E128::ZERO),
            Assertion::single(B1, 0, self.pi.prev1),
            Assertion::single(B2, 0, self.pi.prev2),
            Assertion::single(M, last, self.pi.total_issued),
            Assertion::single(BC, last, self.pi.total_burned),
            Assertion::single(I, last, E128::ZERO),
            Assertion::single(B, last, E128::ZERO),
        ]
    }

    fn context(&self) -> &AirContext<E128> {
        &self.context
    }
}

/// Degree of each transition constraint, in the order of `evaluate_transition`.
fn degrees_for(n: usize) -> Vec<TransitionConstraintDegree> {
    let d1 = || TransitionConstraintDegree::new(1);
    let d2 = || TransitionConstraintDegree::new(2);
    // a trace column times a public column: degree 1 in the trace, one full-length periodic factor
    let mixed = || TransitionConstraintDegree::with_cycles(1, vec![n]);
    let mut v = vec![
        d1(), d1(), d1(), d1(), // M, BC, B1, B2 move forward
        d1(),                   // B equals the published burn
        d1(), d2(),             // parity split, R is a bit
        mixed(),                // pool * B2 = Q * total + rem
        d2(), d2(), d2(),       // S is a bit, A = min(Q, H), slack with the right sign
        d1(),                   // I = floor + A
        d1(), d1(), d1(), d1(), // Q, rem, total - 1 - rem, H equal their bits
    ];
    v.extend((0..5 * BITS).map(|_| d2()));
    v
}

pub struct RuleProver {
    options: ProofOptions,
    pi: PublicInputs,
}

impl Prover for RuleProver {
    type BaseField = E128;
    type Air = RuleAir;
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

    fn get_pub_inputs(&self, _trace: &Self::Trace) -> PublicInputs {
        self.pi.clone()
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
        DefaultConstraintCommitment::new(composition_poly_trace, num_constraint_composition_columns, domain, partition_options)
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

/// One epoch of public data: (floor, activity pool, total burns two epochs earlier, own burns).
type Epoch = (u128, u128, u128, u128);

#[derive(Clone, Copy, PartialEq)]
enum Cheat {
    None,
    PlusOne,     // issue one kepler more than the rule allows
    MinusOne,    // issue one kepler less (the rule is an equality)
    TakeLarger,  // take the larger of the two terms instead of the smaller
    FakeTotal,   // compute the share against a smaller total of burns than the public one
}

fn build(epochs: &[Epoch], prev1: u128, prev2: u128, cheat: Cheat) -> (TraceTable<E128>, PublicInputs) {
    let n = (epochs.len() + 1).next_power_of_two().max(8);
    let mut cols = vec![vec![E128::ZERO; n]; WIDTH];
    let mut pubs = [vec![E128::ZERO; n], vec![E128::ZERO; n], vec![E128::ONE; n], vec![E128::ZERO; n]];
    let (mut m, mut bc, mut b1, mut b2) = (E128::ZERO, E128::ZERO, prev1, prev2);
    for t in 0..n {
        let (fl, pool, total, b) = if t < epochs.len() { epochs[t] } else { (0, 0, 1, 0) };
        let last = t == n - 1;
        let b = if last { 0 } else { b };
        if t < n {
            pubs[0][t] = E128::new(fl);
            pubs[1][t] = E128::new(pool);
            pubs[2][t] = E128::new(total);
            pubs[3][t] = E128::new(b);
        }
        let used_total = if cheat == Cheat::FakeTotal && t == 0 { total / 2 } else { total };
        let h = b2 / 2;
        let r = b2 % 2;
        let q = pool * b2 / used_total;
        let rem = pool * b2 % used_total;
        let (mut s, mut a) = if q <= h { (1u128, q) } else { (0u128, h) };
        if cheat == Cheat::TakeLarger && t == 0 {
            (s, a) = if q <= h { (0, h) } else { (1, q) };
        }
        let mut i = if last { 0 } else { fl + a };
        if t == 0 {
            if cheat == Cheat::PlusOne { i += 1; }
            if cheat == Cheat::MinusOne { i -= 1; }
        }
        let min_slack = (if s == 1 { E128::new(h) - E128::new(q) } else { E128::new(q) - E128::new(h) }).as_int();
        let rs = (E128::new(total) - E128::ONE - E128::new(rem)).as_int();
        cols[M][t] = m;
        cols[BC][t] = bc;
        for (col, v) in [(I, i), (B, b), (B1, b1), (B2, b2), (H, h), (R, r), (Q, q), (REM, rem), (S, s), (A, a)] {
            cols[col][t] = E128::new(v);
        }
        for j in 0..BITS {
            cols[QB + j][t] = E128::new((q >> j) & 1);
            cols[REMB + j][t] = E128::new((rem >> j) & 1);
            cols[RSB + j][t] = E128::new((rs >> j) & 1);
            cols[MINB + j][t] = E128::new((min_slack >> j) & 1);
            cols[HB + j][t] = E128::new((h >> j) & 1);
        }
        m += E128::new(i);
        bc += E128::new(b);
        b2 = b1;
        b1 = b;
    }
    let pi = PublicInputs {
        floor: pubs[0].clone(),
        pool: pubs[1].clone(),
        total: pubs[2].clone(),
        burned: pubs[3].clone(),
        prev1: E128::new(prev1),
        prev2: E128::new(prev2),
        total_issued: m,
        total_burned: bc,
    };
    (TraceTable::init(cols), pi)
}

fn options() -> ProofOptions {
    ProofOptions::new(40, 8, 16, FieldExtension::None, 8, 31, BatchingMethod::Linear, BatchingMethod::Linear)
}

fn run(label: &str, epochs: &[Epoch], prev1: u128, prev2: u128, cheat: Cheat) -> Option<u128> {
    let (trace, pi) = build(epochs, prev1, prev2, cheat);
    let claimed = pi.total_issued.as_int();
    let prover = RuleProver { options: options(), pi: pi.clone() };
    let t0 = Instant::now();
    let proof = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| prover.prove(trace))) {
        Ok(Ok(p)) => p,
        _ => {
            println!("{label}: the prover could not produce a proof");
            return None;
        }
    };
    let ms = t0.elapsed().as_millis();
    let size = proof.to_bytes().len();
    let bits = proof.conjectured_security::<Blake3_256<E128>>().bits();
    let t1 = Instant::now();
    let ok = winterfell::verify::<RuleAir, Blake3_256<E128>, DefaultRandomCoin<Blake3_256<E128>>, MerkleTree<Blake3_256<E128>>>(
        proof, pi, &AcceptableOptions::MinConjecturedSecurity(100));
    let vms = t1.elapsed().as_secs_f64() * 1000.0;
    match ok {
        Ok(()) => println!("{label}: ACCEPTED | proof {size} bytes, {bits}-bit conjectured security, proved in {ms} ms, verified in {vms:.1} ms"),
        Err(e) => println!("{label}: REJECTED by the verifier ({e})"),
    }
    Some(claimed)
}

fn main() {
    let text = std::fs::read_to_string("mars_rule.csv").expect("mars_rule.csv");
    let mut prev = (0u128, 0u128);
    let mut epochs = Vec::new();
    let mut issued = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("# prev1=") {
            let mut it = rest.split(" prev2=");
            prev = (it.next().unwrap().parse().unwrap(), it.next().unwrap().parse().unwrap());
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let f: Vec<u128> = line.split(',').map(|x| x.parse().unwrap()).collect();
        epochs.push((f[1], f[2], f[3], f[4]));
        issued.push(f[5]);
    }
    let sim_total: u128 = issued.iter().sum();
    println!("Mars, epochs 156-207: proving that issuance equals the full rule in every epoch\n");
    if let Some(claimed) = run("1. Honest history", &epochs, prev.0, prev.1, Cheat::None) {
        println!("   total issued in the proof: {claimed} keplers; in the simulator: {sim_total} keplers; equal: {}", claimed == sim_total);
    }
    run("2. One kepler more than the rule allows, in one epoch", &epochs, prev.0, prev.1, Cheat::PlusOne);
    run("3. One kepler less than the rule allows, in one epoch", &epochs, prev.0, prev.1, Cheat::MinusOne);
    run("4. Takes the larger term instead of the smaller", &epochs, prev.0, prev.1, Cheat::TakeLarger);
    run("5. Divides by a smaller total of burns than the public one", &epochs, prev.0, prev.1, Cheat::FakeTotal);
}
