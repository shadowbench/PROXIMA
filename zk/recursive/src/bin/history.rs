//! Proxima: one proof for the whole issuance history, by cyclic recursion.
//!
//! Three levels, all Plonky2:
//!
//! 1. World proof (zero-knowledge), one per world per halving period of 52 epochs. The world proves
//!    that in every epoch it issued exactly
//!        floor_t + (genesis_t ? genesis_share_t : min(floor(pool_t * b_t / total_t), floor(b_t / 2)))
//!    where b_t is its burn of epoch t-2 as the rule counts it. Burns stay hidden behind a salted
//!    Poseidon commitment; the proof publishes the per-epoch floors, pools, totals and genesis data,
//!    which every world needs anyway, and the world's total issuance for the period.
//!
//! 2. Period proof (zero-knowledge), one per period. It verifies the three world proofs and checks
//!    what no world can check alone: same pools and totals for all; each total equals the sum of the
//!    worlds' committed burns; floors, pools and genesis shares follow from the period's global
//!    reward R, the period index k and Mars's admission epoch m (Mars counts as a member from m, as a
//!    burner from m+2, and gets a floor once mature, from m+52).
//!
//! 3. History proof, cyclic: the same circuit verifies the previous history proof and the next
//!    period proof. It enforces that periods follow one another from k = 0, that R starts at
//!    3 * 50,000 PXA and halves each period down to its tail, that m never changes, and it carries
//!    the cumulative issuance and a hash chain of every period's results. The last proof certifies
//!    the whole history; its size does not grow with the number of periods.

use anyhow::Result;
use plonky2::field::types::{Field, Field64, PrimeField64};
use plonky2::gates::noop::NoopGate;
use plonky2::hash::hash_types::HashOutTarget;
use plonky2::hash::poseidon::PoseidonHash;
use plonky2::iop::target::{BoolTarget, Target};
use plonky2::iop::witness::{PartialWitness, WitnessWrite};
use plonky2::plonk::circuit_builder::CircuitBuilder;
use plonky2::plonk::circuit_data::{CircuitConfig, CircuitData, CommonCircuitData, VerifierCircuitTarget};
use plonky2::plonk::config::{GenericConfig, Hasher, PoseidonGoldilocksConfig};
use plonky2::plonk::proof::{ProofWithPublicInputs, ProofWithPublicInputsTarget};
use plonky2::recursion::cyclic_recursion::check_cyclic_proof_verifier_data;
use plonky2::recursion::dummy_circuit::cyclic_base_proof;
use hashbrown::HashMap;
use std::time::Instant;

const D: usize = 2;
type C = PoseidonGoldilocksConfig;
type F = <C as GenericConfig<D>>::F;
type Proof = ProofWithPublicInputs<F, C, D>;

const N: usize = 52; // epochs per period
const NW: usize = 3; // Earth, Moon, Mars
const MARS: usize = 2;
const LIMB: usize = 24;
const OFF: i128 = 1 << 30;
const KEPLER: u64 = 100_000_000;
const R0_TOTAL: u64 = 3 * 50_000 * KEPLER; // global reward per epoch in period 0
const TAIL_TOTAL: u64 = 3 * (50_000 * KEPLER / 16); // global reward floor, forever
const PERIODS: usize = 5;

// world proof public inputs
const W_F: usize = 0;
const W_P: usize = N;
const W_T: usize = 2 * N;
const W_X: usize = 3 * N;
const W_G: usize = 4 * N;
const W_COMMIT: usize = 5 * N;
const W_TOTAL: usize = 5 * N + 4;
// period proof public inputs
const S_K: usize = 0;
const S_R: usize = 1;
const S_M: usize = 2;
const S_THASH: usize = 3;
const S_WTOT: usize = 7;
const S_GRAND: usize = 10;
// history proof public inputs (followed by the cyclic verifier data)
const H_K: usize = 0;
const H_R: usize = 1;
const H_M: usize = 2;
const H_CUM: usize = 3;
const H_ACC: usize = 4;

fn fe(x: i128) -> F {
    let p = F::ORDER as i128;
    F::from_canonical_u64((((x % p) + p) % p) as u64)
}
fn c(x: u64) -> F {
    F::from_canonical_u64(x)
}

// ------------------------------------------------------------------------------- data --

#[derive(Clone)]
struct World {
    f: Vec<u64>,
    p: Vec<u64>,
    t: Vec<u64>,
    l: Vec<u64>, // counted burn of epoch e-2
    x: Vec<u64>, // genesis share
    g: Vec<u64>, // genesis flag
    issued: Vec<u64>,
    salt: [u64; 4],
}

fn load() -> (Vec<Vec<World>>, u64) {
    let text = std::fs::read_to_string("../history.csv").expect("../history.csv");
    let mut m = 0;
    let mut periods: Vec<Vec<World>> = (0..PERIODS)
        .map(|k| {
            (0..NW)
                .map(|w| World {
                    f: vec![], p: vec![], t: vec![], l: vec![], x: vec![], g: vec![], issued: vec![],
                    // demo salts; a real world draws four random field elements per period, kept secret
                    salt: [0x9e37_79b9 + w as u64, 0x7f4a_7c15 + k as u64, 0x85eb_ca6b, 0xc2b2_ae35],
                })
                .collect()
        })
        .collect();
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("# mars_admission_epoch=") {
            m = v.trim().parse().unwrap();
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split(',').collect();
        let e: usize = f[0].parse().unwrap();
        let w = ["earth", "moon", "mars"].iter().position(|n| *n == f[1]).unwrap();
        let v: Vec<u64> = f[2..].iter().map(|x| x.parse().unwrap()).collect();
        let wd = &mut periods[e / N][w];
        wd.f.push(v[0]);
        wd.p.push(v[1]);
        wd.t.push(v[2]);
        wd.l.push(v[3]);
        wd.x.push(v[4]);
        wd.g.push(v[5]);
        wd.issued.push(v[6]);
    }
    (periods, m)
}

fn global_reward(k: usize) -> u64 {
    (R0_TOTAL >> k).max(TAIL_TOTAL)
}

// ------------------------------------------------------------------ level 1: world --

struct EpochT {
    q: Target,
    rem: Target,
    h: Target,
    r: BoolTarget,
    s: BoolTarget,
    c0: Target,
    c1: Target,
}

struct WorldCircuit {
    data: CircuitData<F, C, D>,
    cols: [Vec<Target>; 5], // f, p, t, x, g
    l: Vec<Target>,
    salt: Vec<Target>,
    ep: Vec<EpochT>,
}

fn world_circuit() -> WorldCircuit {
    let mut b = CircuitBuilder::<F, D>::new(CircuitConfig::standard_recursion_zk_config());
    let mut col = || -> Vec<Target> { (0..N).map(|_| b.add_virtual_public_input()).collect() };
    let cols = [col(), col(), col(), col(), col()];
    let [f, p, t, x, g] = &cols;
    let l: Vec<Target> = (0..N).map(|_| b.add_virtual_target()).collect();
    let salt: Vec<Target> = (0..4).map(|_| b.add_virtual_target()).collect();
    let two24 = c(1 << LIMB);
    let off = c(OFF as u64);
    let mut total = b.zero();
    let mut ep = vec![];
    for i in 0..N {
        let e = EpochT {
            q: b.add_virtual_target(),
            rem: b.add_virtual_target(),
            h: b.add_virtual_target(),
            r: b.add_virtual_bool_target_safe(),
            s: b.add_virtual_bool_target_safe(),
            c0: b.add_virtual_target(),
            c1: b.add_virtual_target(),
        };
        let (p0, p1) = b.split_low_high(p[i], LIMB, 48);
        let (l0, l1) = b.split_low_high(l[i], LIMB, 48);
        let (q0, q1) = b.split_low_high(e.q, LIMB, 48);
        let (t0, t1) = b.split_low_high(t[i], LIMB, 48);
        let (r0, r1) = b.split_low_high(e.rem, LIMB, 48);
        b.range_check(e.h, 48);
        let one = b.one();
        let tm1 = b.sub(t[i], one);
        let gap = b.sub(tm1, e.rem);
        b.range_check(gap, 48); // rem < total (so total >= 1)
        b.range_check(e.c0, 32);
        b.range_check(e.c1, 32);
        let c0 = b.add_const(e.c0, -off);
        let c1 = b.add_const(e.c1, -off);
        let lo_l = b.mul(p0, l0);
        let lo_r = b.mul_add(q0, t0, r0);
        let mid_l = { let a = b.mul(p0, l1); b.mul_add(p1, l0, a) };
        let mid_r = { let a = b.mul_add(q0, t1, r1); b.mul_add(q1, t0, a) };
        let hi_l = b.mul(p1, l1);
        let hi_r = b.mul(q1, t1);
        let d0 = b.sub(lo_l, lo_r);
        let c0s = b.mul_const(two24, c0);
        b.connect(d0, c0s);
        let d1 = { let z = b.sub(mid_l, mid_r); b.add(z, c0) };
        let c1s = b.mul_const(two24, c1);
        b.connect(d1, c1s);
        let d2 = { let z = b.sub(hi_l, hi_r); b.add(z, c1) };
        let zero = b.zero();
        b.connect(d2, zero);
        let two_h = b.mul_const(F::TWO, e.h);
        let hb = b.add(two_h, e.r.target);
        b.connect(hb, l[i]);
        let a = b.select(e.s, e.q, e.h);
        let h_q = b.sub(e.h, e.q);
        let q_h = b.sub(e.q, e.h);
        let slack = b.select(e.s, h_q, q_h);
        b.range_check(slack, 48);
        // genesis epochs: the equal share x replaces the activity share
        let xa = b.sub(x[i], a);
        let act = b.mul_add(g[i], xa, a);
        let issued = b.add(f[i], act);
        total = b.add(total, issued);
        ep.push(e);
    }
    let mut pre = l.clone();
    pre.extend_from_slice(&salt);
    let commit = b.hash_n_to_hash_no_pad::<PoseidonHash>(pre);
    b.register_public_inputs(&commit.elements);
    b.register_public_input(total);
    WorldCircuit { data: b.build::<C>(), cols, l, salt, ep }
}

#[derive(Clone, Copy, PartialEq)]
enum WorldCheat {
    None,
    PlusOne,
}

fn prove_world(wc: &WorldCircuit, w: &World, cheat: WorldCheat) -> Result<Proof> {
    let mut pw = PartialWitness::new();
    for i in 0..N {
        for (k, v) in [&w.f, &w.p, &w.t, &w.x, &w.g].iter().enumerate() {
            pw.set_target(wc.cols[k][i], c(v[i]))?;
        }
        pw.set_target(wc.l[i], c(w.l[i]))?;
        let (p, l, t) = (w.p[i] as i128, w.l[i] as i128, w.t[i] as i128);
        let mut q = p * l / t;
        let mut rem = p * l % t;
        let h = l / 2;
        let s = q <= h;
        if cheat == WorldCheat::PlusOne && i == 10 {
            q += 1;
            rem -= t;
        }
        let m = (1i128 << LIMB) - 1;
        let c0 = ((p & m) * (l & m) - (q & m) * (t & m) - (rem & m)) >> LIMB;
        let c1 = ((p & m) * (l >> LIMB) + (p >> LIMB) * (l & m) - (q & m) * (t >> LIMB) - (q >> LIMB) * (t & m) - (rem >> LIMB) + c0) >> LIMB;
        let e = &wc.ep[i];
        pw.set_target(e.q, fe(q))?;
        pw.set_target(e.rem, fe(rem))?;
        pw.set_target(e.h, fe(h))?;
        pw.set_bool_target(e.r, l % 2 == 1)?;
        pw.set_bool_target(e.s, s)?;
        pw.set_target(e.c0, fe(c0 + OFF))?;
        pw.set_target(e.c1, fe(c1 + OFF))?;
    }
    for k in 0..4 {
        pw.set_target(wc.salt[k], c(w.salt[k]))?;
    }
    wc.data.prove(pw)
}

// ----------------------------------------------------------------- level 2: period --

struct Cmp {
    bit: BoolTarget,
}

/// bit = (a >= b), for a, b < 2^31
fn ge(bld: &mut CircuitBuilder<F, D>, a: Target, b: Target) -> Cmp {
    let bit = bld.add_virtual_bool_target_safe();
    let amb = bld.sub(a, b);
    let one = bld.one();
    let bm1 = bld.sub(b, one);
    let bma = bld.sub(bm1, a);
    let d = bld.select(bit, amb, bma);
    bld.range_check(d, 32);
    Cmp { bit }
}

struct EpochS {
    member: Cmp,
    mature: Cmp,
    lagm: Cmp,
    unit: Target,
    unit_rem: Target,
    gshare: Target,
    gshare_rem: Target,
}

struct PeriodCircuit {
    data: CircuitData<F, C, D>,
    k: Target,
    r: Target,
    m: Target,
    fp: Target,
    proofs: Vec<ProofWithPublicInputsTarget<D>>,
    l: Vec<Vec<Target>>,
    salts: Vec<Vec<Target>>,
    ep: Vec<EpochS>,
}

/// q * n + rem = x with rem < n, for n in {2, 3}
fn divide_small(b: &mut CircuitBuilder<F, D>, x: Target, n: Target, q: Target, rem: Target) {
    b.range_check(q, 48);
    b.range_check(rem, 2);
    let one = b.one();
    let nm1 = b.sub(n, one);
    let gap = b.sub(nm1, rem);
    b.range_check(gap, 2);
    let qn = b.mul_add(q, n, rem);
    b.connect(qn, x);
}

fn period_circuit(world: &CircuitData<F, C, D>) -> PeriodCircuit {
    let mut b = CircuitBuilder::<F, D>::new(CircuitConfig::standard_recursion_zk_config());
    let vd = b.constant_verifier_data(&world.verifier_only);
    let k = b.add_virtual_public_input();
    let r = b.add_virtual_public_input();
    let m = b.add_virtual_public_input();
    b.range_check(k, 16);
    b.range_check(r, 48);
    b.range_check(m, 30);
    // floor pool = 20% of R, the rest is the activity pool
    let fp = b.add_virtual_target();
    b.range_check(fp, 48);
    let five_fp = b.mul_const(c(5), fp);
    b.connect(five_fp, r);
    let pool = b.sub(r, fp);
    let k_is_0 = {
        let zero = b.zero();
        b.is_equal(k, zero)
    };
    let base_e = b.mul_const(c(N as u64), k);
    let m2 = b.add_const(m, c(2));
    let m52 = b.add_const(m, c(N as u64));

    let mut proofs = vec![];
    let mut l = vec![];
    let mut salts = vec![];
    for _ in 0..NW {
        let pt = b.add_virtual_proof_with_pis(&world.common);
        b.verify_proof::<C>(&pt, &vd, &world.common);
        let lw: Vec<Target> = (0..N).map(|_| b.add_virtual_target()).collect();
        let sw: Vec<Target> = (0..4).map(|_| b.add_virtual_target()).collect();
        let mut pre = lw.clone();
        pre.extend_from_slice(&sw);
        let h: HashOutTarget = b.hash_n_to_hash_no_pad::<PoseidonHash>(pre);
        for j in 0..4 {
            b.connect(h.elements[j], pt.public_inputs[W_COMMIT + j]);
        }
        proofs.push(pt);
        l.push(lw);
        salts.push(sw);
    }
    let mut ep = vec![];
    for i in 0..N {
        let e = b.add_const(base_e, c(i as u64));
        let member = ge(&mut b, e, m);
        let mature = ge(&mut b, e, m52);
        let lagm = ge(&mut b, e, m2);
        let two = b.two();
        // floor unit: floor pool split among mature worlds (Earth, Moon, and Mars once mature)
        let n_mature = b.add(two, mature.bit.target);
        let unit = b.add_virtual_target();
        let unit_rem = b.add_virtual_target();
        divide_small(&mut b, fp, n_mature, unit, unit_rem);
        // genesis share: activity pool split among members, in the first two epochs only
        let n_members = b.add(two, member.bit.target);
        let gshare = b.add_virtual_target();
        let gshare_rem = b.add_virtual_target();
        divide_small(&mut b, pool, n_members, gshare, gshare_rem);
        let g = if i < 2 { k_is_0.target } else { b.zero() };
        let gx = b.mul(g, gshare);
        let one = b.one();
        let not_g = b.sub(one, g);
        let mut sum_l = b.zero();
        for w in 0..NW {
            let pis = &proofs[w].public_inputs;
            let (fw, xw) = if w == MARS {
                (b.mul(mature.bit.target, unit), b.mul(member.bit.target, gx))
            } else {
                (unit, gx)
            };
            b.connect(pis[W_F + i], fw);
            b.connect(pis[W_X + i], xw);
            b.connect(pis[W_P + i], pool);
            b.connect(pis[W_G + i], g);
            b.connect(pis[W_T + i], proofs[0].public_inputs[W_T + i]);
            sum_l = b.add(sum_l, l[w][i]);
        }
        // Mars's burns count only from m (so, as lagged burns, from epoch m + 2)
        let not_lagm = b.sub(one, lagm.bit.target);
        let z = b.mul(l[MARS][i], not_lagm);
        let zero = b.zero();
        b.connect(z, zero);
        // total = sum of committed burns; 1 in genesis epochs, where it is not used
        let t = proofs[0].public_inputs[W_T + i];
        let diff = b.sub(t, sum_l);
        let z1 = b.mul(not_g, diff);
        b.connect(z1, zero);
        let tm1 = b.sub(t, one);
        let z2 = b.mul(g, tm1);
        b.connect(z2, zero);
        ep.push(EpochS { member, mature, lagm, unit, unit_rem, gshare, gshare_rem });
    }
    let tvec: Vec<Target> = (0..N).map(|i| proofs[0].public_inputs[W_T + i]).collect();
    let th = b.hash_n_to_hash_no_pad::<PoseidonHash>(tvec);
    b.register_public_inputs(&th.elements);
    let mut grand = b.zero();
    for w in 0..NW {
        let tw = proofs[w].public_inputs[W_TOTAL];
        b.register_public_input(tw);
        grand = b.add(grand, tw);
    }
    b.register_public_input(grand);
    let cap = b.mul_const(c(N as u64), r);
    let room = b.sub(cap, grand);
    b.range_check(room, 56);
    PeriodCircuit { data: b.build::<C>(), k, r, m, fp, proofs, l, salts, ep }
}

fn prove_period(pc: &PeriodCircuit, proofs: &[Proof], worlds: &[World], k: usize, r: u64, m: u64) -> Result<Proof> {
    let mut pw = PartialWitness::new();
    pw.set_target(pc.k, c(k as u64))?;
    pw.set_target(pc.r, c(r))?;
    pw.set_target(pc.m, c(m))?;
    let fp = r / 5;
    pw.set_target(pc.fp, c(fp))?;
    let pool = r - fp;
    for w in 0..NW {
        pw.set_proof_with_pis_target(&pc.proofs[w], &proofs[w])?;
        for i in 0..N {
            pw.set_target(pc.l[w][i], c(worlds[w].l[i]))?;
        }
        for j in 0..4 {
            pw.set_target(pc.salts[w][j], c(worlds[w].salt[j]))?;
        }
    }
    for i in 0..N {
        let e = (N * k + i) as u64;
        let es = &pc.ep[i];
        pw.set_bool_target(es.member.bit, e >= m)?;
        pw.set_bool_target(es.mature.bit, e >= m + N as u64)?;
        pw.set_bool_target(es.lagm.bit, e >= m + 2)?;
        let nm = 2 + (e >= m + N as u64) as u64;
        let nb = 2 + (e >= m) as u64;
        pw.set_target(es.unit, c(fp / nm))?;
        pw.set_target(es.unit_rem, c(fp % nm))?;
        pw.set_target(es.gshare, c(pool / nb))?;
        pw.set_target(es.gshare_rem, c(pool % nb))?;
    }
    pc.data.prove(pw)
}

// ---------------------------------------------------------------- level 3: history --

struct HistoryCircuit {
    data: CircuitData<F, C, D>,
    cond: BoolTarget,
    inner: ProofWithPublicInputsTarget<D>,
    vd: VerifierCircuitTarget,
    period: ProofWithPublicInputsTarget<D>,
    half: Target,
    half_bit: BoolTarget,
    is_half: BoolTarget,
    m: Target,
}

/// Builds the cyclic history circuit, given the common data it must end up with.
fn history_circuit(period: &CircuitData<F, C, D>, goal: &CommonCircuitData<F, D>, pad_to: usize) -> HistoryCircuit {
    let mut b = CircuitBuilder::<F, D>::new(CircuitConfig::standard_recursion_config());
    let k_out = b.add_virtual_public_input();
    let r_out = b.add_virtual_public_input();
    let m = b.add_virtual_public_input();
    let cum_out = b.add_virtual_public_input();
    let acc_out: Vec<Target> = (0..4).map(|_| b.add_virtual_public_input()).collect();
    let vd = b.add_verifier_data_public_inputs();
    let mut goal = goal.clone();
    goal.num_public_inputs = b.num_public_inputs();

    let cond = b.add_virtual_bool_target_safe();
    let inner = b.add_virtual_proof_with_pis(&goal);
    let ip = inner.public_inputs.clone();
    let one = b.one();
    let zero = b.zero();
    // period index: 0 at the start, then previous + 1
    let kp1 = b.add(ip[H_K], one);
    let k = b.mul(cond.target, kp1);
    b.connect(k, k_out);
    // global reward: R0_TOTAL at the start, then max(previous / 2, tail)
    let half = b.add_virtual_target();
    let half_bit = b.add_virtual_bool_target_safe();
    b.range_check(half, 48);
    let twoh = b.mul_const(F::TWO, half);
    let rec = b.add(twoh, half_bit.target);
    b.connect(rec, ip[H_R]);
    let tail = b.constant(c(TAIL_TOTAL));
    let is_half = b.add_virtual_bool_target_safe();
    let step = b.select(is_half, half, tail);
    let h_t = b.sub(half, tail);
    let t_h = b.sub(tail, half);
    let slack = b.select(is_half, h_t, t_h);
    b.range_check(slack, 48);
    let r0 = b.constant(c(R0_TOTAL));
    let r = b.select(cond, step, r0);
    b.connect(r, r_out);
    // Mars's admission epoch never changes along the chain
    let dm = b.sub(m, ip[H_M]);
    let z = b.mul(cond.target, dm);
    b.connect(z, zero);
    // the period proof for period k
    let pvd = b.constant_verifier_data(&period.verifier_only);
    let pp = b.add_virtual_proof_with_pis(&period.common);
    b.verify_proof::<C>(&pp, &pvd, &period.common);
    b.connect(pp.public_inputs[S_K], k);
    b.connect(pp.public_inputs[S_R], r);
    b.connect(pp.public_inputs[S_M], m);
    // cumulative issuance and a hash chain of every period's results
    let grand = pp.public_inputs[S_GRAND];
    let cum = b.mul_add(cond.target, ip[H_CUM], grand);
    b.connect(cum, cum_out);
    let mut pre = vec![];
    for j in 0..4 {
        pre.push(b.select(cond, ip[H_ACC + j], zero));
    }
    for j in 0..4 {
        pre.push(pp.public_inputs[S_THASH + j]);
    }
    for w in 0..NW {
        pre.push(pp.public_inputs[S_WTOT + w]);
    }
    pre.push(k);
    let acc = b.hash_n_to_hash_no_pad::<PoseidonHash>(pre);
    for j in 0..4 {
        b.connect(acc.elements[j], acc_out[j]);
    }
    b.conditionally_verify_cyclic_proof_or_dummy::<C>(cond, &inner, &goal).unwrap();
    while b.num_gates() < pad_to {
        b.add_gate(NoopGate, vec![]);
    }
    let (data, _matched) = b.try_build_with_options::<C>(true);
    HistoryCircuit { data, cond, inner, vd, period: pp, half, half_bit, is_half, m }
}

/// Finds the fixed point: a history circuit whose common data is the one it verifies.
fn build_history(period: &CircuitData<F, C, D>) -> HistoryCircuit {
    // start from the shape of a circuit that verifies two proofs
    let mut b = CircuitBuilder::<F, D>::new(CircuitConfig::standard_recursion_config());
    let pt = b.add_virtual_proof_with_pis(&period.common);
    let vd = b.add_virtual_verifier_data(period.common.config.fri_config.cap_height);
    b.verify_proof::<C>(&pt, &vd, &period.common);
    let mut goal = b.build::<C>().common;
    let mut pad = 1 << 12;
    for round in 0..8 {
        let hc = history_circuit(period, &goal, pad);
        if hc.data.common == goal {
            println!("History circuit: fixed point after {round} rounds (degree 2^{}).", hc.data.common.degree_bits());
            return hc;
        }
        // grow the padding to the next power of two the circuit fills, then try again
        pad = pad.max(1 << (hc.data.common.degree_bits() - 1)) + 1;
        goal = hc.data.common.clone();
    }
    panic!("no fixed point for the history circuit");
}

fn prove_history(hc: &HistoryCircuit, prev: Option<&Proof>, period: &Proof, m: u64) -> Result<Proof> {
    let mut pw = PartialWitness::new();
    let goal = &hc.data.common;
    match prev {
        None => {
            pw.set_bool_target(hc.cond, false)?;
            let base = cyclic_base_proof(goal, &hc.data.verifier_only, HashMap::new());
            pw.set_proof_with_pis_target(&hc.inner, &base)?;
            pw.set_target(hc.half, F::ZERO)?;
            pw.set_bool_target(hc.half_bit, false)?;
            pw.set_bool_target(hc.is_half, false)?;
        }
        Some(p) => {
            pw.set_bool_target(hc.cond, true)?;
            pw.set_proof_with_pis_target(&hc.inner, p)?;
            let r_prev = p.public_inputs[H_R].to_canonical_u64();
            pw.set_target(hc.half, c(r_prev / 2))?;
            pw.set_bool_target(hc.half_bit, r_prev % 2 == 1)?;
            pw.set_bool_target(hc.is_half, r_prev / 2 >= TAIL_TOTAL)?;
        }
    }
    pw.set_target(hc.m, c(m))?;
    pw.set_verifier_data_target(&hc.vd, &hc.data.verifier_only)?;
    pw.set_proof_with_pis_target(&hc.period, period)?;
    hc.data.prove(pw)
}

fn verify_history(hc: &HistoryCircuit, p: &Proof) -> Result<()> {
    check_cyclic_proof_verifier_data(p, &hc.data.verifier_only, &hc.data.common)?;
    hc.data.verify(p.clone())
}

// ------------------------------------------------------------------------------- main --

fn kb(p: &Proof) -> String {
    format!("{:.0} KB", p.to_bytes().len() as f64 / 1024.0)
}

fn acc_native(prev: [F; 4], period: &Proof, k: usize) -> [F; 4] {
    let mut pre = prev.to_vec();
    pre.extend_from_slice(&period.public_inputs[S_THASH..S_THASH + 4]);
    pre.extend_from_slice(&period.public_inputs[S_WTOT..S_WTOT + 3]);
    pre.push(c(k as u64));
    PoseidonHash::hash_no_pad(&pre).elements
}

fn main() -> Result<()> {
    let (periods, m) = load();
    let m = m as u64;
    println!("Data: Earth, Moon and Mars, epochs 0-259 (five halving periods), simulator v0.2 seed 7.");
    println!("Mars admitted at epoch {m}: member from {m}, its burns count from {}, mature from {}.\n", m + 2, m + 52);
    let t = Instant::now();
    let wc = world_circuit();
    let pc = period_circuit(&wc.data);
    println!("World circuit 2^{}, period circuit 2^{}, built in {:.1} s.", wc.data.common.degree_bits(), pc.data.common.degree_bits(), t.elapsed().as_secs_f64());
    let t = Instant::now();
    let hc = build_history(&pc.data);
    println!("History circuit built in {:.1} s.\n", t.elapsed().as_secs_f64());

    let mut prev: Option<Proof> = None;
    let mut period_proofs = vec![];
    let mut acc = [F::ZERO; 4];
    let mut sim_total = 0u64;
    let mut times = (0.0, 0.0, 0.0);
    for k in 0..PERIODS {
        let r = global_reward(k);
        let t = Instant::now();
        let wp: Vec<Proof> = periods[k].iter().map(|w| prove_world(&wc, w, WorldCheat::None)).collect::<Result<_>>()?;
        let t_w = t.elapsed().as_secs_f64();
        for p in &wp {
            wc.data.verify(p.clone())?;
        }
        let t = Instant::now();
        let pp = prove_period(&pc, &wp, &periods[k], k, r, m)?;
        let t_p = t.elapsed().as_secs_f64();
        pc.data.verify(pp.clone())?;
        let t = Instant::now();
        let hp = prove_history(&hc, prev.as_ref(), &pp, m)?;
        let t_h = t.elapsed().as_secs_f64();
        verify_history(&hc, &hp)?;
        let period_sim: u64 = periods[k].iter().map(|w| w.issued.iter().sum::<u64>()).sum();
        sim_total += period_sim;
        acc = acc_native(acc, &pp, k);
        let cum = hp.public_inputs[H_CUM].to_canonical_u64();
        println!("Period {k} (epochs {}-{}), R = {:>9.2} PXA/epoch: 3 world proofs {:.1} s, period proof {:.1} s ({}), history proof {:.1} s ({})",
            N * k, N * k + N - 1, r as f64 / KEPLER as f64, t_w, t_p, kb(&pp), t_h, kb(&hp));
        println!("   issued this period {:>12.2} PXA (simulator {:>12.2}); cumulative proven {:>12.2} PXA = simulator: {}",
            pp.public_inputs[S_GRAND].to_canonical_u64() as f64 / 1e8, period_sim as f64 / 1e8, cum as f64 / 1e8, cum == sim_total);
        times = (times.0 + t_w, times.1 + t_p, times.2 + t_h);
        period_proofs.push((wp, pp));
        prev = Some(hp);
    }
    let last = prev.clone().unwrap();
    let t = Instant::now();
    verify_history(&hc, &last)?;
    println!("\nFINAL: one history proof for 260 epochs (about 21 years): {}, verified in {:.1} ms.",
        kb(&last), t.elapsed().as_secs_f64() * 1000.0);
    let out: Vec<u64> = last.public_inputs[..8].iter().map(|x| x.to_canonical_u64()).collect();
    println!("   public results: last period k = {}, R = {}, Mars admission epoch = {}, cumulative issuance = {} keplers",
        out[0], out[1], out[2], out[3]);
    println!("   the hash chain in the proof equals one recomputed from the five published period results: {}",
        last.public_inputs[H_ACC..H_ACC + 4] == acc[..]);
    println!("   total proving time: worlds {:.0} s, periods {:.0} s, history {:.0} s", times.0, times.1, times.2);

    println!("\nCHEATS");
    let report = |label: &str, res: Result<bool>| match res {
        Ok(true) => println!("  {label}: ACCEPTED"),
        Ok(false) => println!("  {label}: rejected by the verifier"),
        Err(e) => println!("  {label}: no proof could be made ({})", e.to_string().lines().next().unwrap_or("")),
    };
    // 1. Mars over-issues by one kepler in period 2
    report("1. Mars issues one kepler more than the rule, period 2",
        prove_world(&wc, &periods[2][MARS], WorldCheat::PlusOne).map(|p| wc.data.verify(p).is_ok()));
    // 2. Mars takes a floor before it is mature (period 1, epochs 57-108 are member-but-immature)
    let mut early = periods[1].clone();
    let unit = global_reward(1) / 5 / 3;
    for i in 0..N {
        if early[MARS].f[i] == 0 && (N + i) as u64 >= m {
            early[MARS].f[i] = unit;
        }
    }
    let wp_early: Vec<Proof> = early.iter().map(|w| prove_world(&wc, w, WorldCheat::None)).collect::<Result<_>>()?;
    report("2a. Mars takes a floor while still immature (period 1), its own proof alone", Ok(wc.data.verify(wp_early[MARS].clone()).is_ok()));
    report("2b. The same proof in the period proof", prove_period(&pc, &wp_early, &early, 1, global_reward(1), m).map(|p| pc.data.verify(p).is_ok()));
    // 3. Mars counts burns from before its admission (period 1)
    let mut pre = periods[1].clone();
    let mut changed = 0;
    for i in 0..N {
        if pre[MARS].l[i] == 0 && pre[MARS].g[i] == 0 && (N + i) as u64 >= m {
            pre[MARS].l[i] = 50 * KEPLER;
            for w in 0..NW {
                pre[w].t[i] += 50 * KEPLER;
            }
            changed += 1;
        }
    }
    let wp_pre: Vec<Proof> = pre.iter().map(|w| prove_world(&wc, w, WorldCheat::None)).collect::<Result<_>>()?;
    report(&format!("3. Mars counts 50 PXA of pre-admission burns in {changed} epochs, all totals adjusted"),
        prove_period(&pc, &wp_pre, &pre, 1, global_reward(1), m).map(|p| pc.data.verify(p).is_ok()));
    // 4. a period proof that claims a reward R that is not the schedule's
    let (wp3, _) = &period_proofs[3];
    report("4. Period 3 proven with the reward of period 2 (all worlds agree)",
        prove_period(&pc, wp3, &periods[3], 3, global_reward(2), m).map(|p| pc.data.verify(p).is_ok()));
    // 5. history: skip a period
    let h1 = {
        let mut p = None;
        for k in 0..2 {
            p = Some(prove_history(&hc, p.as_ref(), &period_proofs[k].1, m)?);
        }
        p.unwrap()
    };
    report("5. History: period 3 appended right after period 1 (period 2 skipped)",
        prove_history(&hc, Some(&h1), &period_proofs[3].1, m).map(|p| verify_history(&hc, &p).is_ok()));
    // 6. history: change Mars's admission epoch midway
    report("6. History: period 2 appended with a different Mars admission epoch",
        prove_history(&hc, Some(&h1), &period_proofs[2].1, m + 1).map(|p| verify_history(&hc, &p).is_ok()));
    // 7. history: start from a fake base with a big cumulative total
    let mut map = HashMap::new();
    map.insert(H_K, c(1));
    map.insert(H_R, c(global_reward(1))); // consistent with period 2, so only the proof itself is false
    map.insert(H_M, c(m));
    map.insert(H_CUM, c(1_000_000 * KEPLER));
    let fake = cyclic_base_proof(&hc.data.common, &hc.data.verifier_only, map);
    report("7. History: period 2 appended to a forged previous proof",
        prove_history(&hc, Some(&fake), &period_proofs[2].1, m).map(|p| verify_history(&hc, &p).is_ok()));
    // 8. edit the final proof's cumulative issuance
    let mut forged = last.clone();
    forged.public_inputs[H_CUM] -= F::ONE;
    report("8. Final history proof with cumulative issuance edited by one kepler", Ok(verify_history(&hc, &forged).is_ok()));
    Ok(())
}
