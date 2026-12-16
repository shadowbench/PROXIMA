//! Proxima: recursive, zero-knowledge proofs of issuance for a whole system of worlds.
//!
//! Level 1, one proof per world. A world proves that over one halving period (52 epochs) it issued
//! exactly what the rule allows in every epoch:
//!     issued_t = floor_t + min( floor(pool_t * b_t / total_t), floor(b_t / 2) )
//! where b_t is what the world burned two epochs before epoch t. The burns stay hidden: the proof
//! publishes the floors, pools and totals (which every world needs to compute its own budget), a
//! salted Poseidon commitment to the burns, and the world's total issuance. Per-epoch burns and
//! per-epoch issuance are not revealed (Plonky2 with zero_knowledge = true).
//!
//! Level 2, one proof for the system. A single proof verifies the three world proofs inside a
//! circuit and checks what no world can check alone: that every world used the same pools and
//! totals, that each total equals the sum of all worlds' committed burns, and that the floors and
//! pools follow from the period's global reward R (20% floor split equally, 80% activity pool).
//! It publishes only R, a hash of the totals, each world's total issuance and the grand total.
//!
//! Arithmetic: values are below 2^48. Products reach 2^82, above the 64-bit Goldilocks field, so
//! the division pool * b = q * total + rem is checked over the integers with 24-bit limbs and
//! range-checked carries.

use anyhow::Result;
use plonky2::field::types::{Field, Field64, PrimeField64};
use plonky2::hash::hash_types::HashOutTarget;
use plonky2::hash::poseidon::PoseidonHash;
use plonky2::iop::target::{BoolTarget, Target};
use plonky2::iop::witness::{PartialWitness, WitnessWrite};
use plonky2::plonk::circuit_builder::CircuitBuilder;
use plonky2::plonk::circuit_data::{CircuitConfig, CircuitData};
use plonky2::plonk::config::{GenericConfig, PoseidonGoldilocksConfig};
use plonky2::plonk::proof::{ProofWithPublicInputs, ProofWithPublicInputsTarget};
use std::time::Instant;

const D: usize = 2;
type C = PoseidonGoldilocksConfig;
type F = <C as GenericConfig<D>>::F;

const N: usize = 52; // epochs in one halving period
const NW: usize = 3; // worlds
const LIMB: usize = 24;
const OFF: i128 = 1 << 30; // offset that makes carries non-negative

// layout of a world proof's public inputs
const PI_F: usize = 0;
const PI_P: usize = N;
const PI_T: usize = 2 * N;
const PI_COMMIT: usize = 3 * N;
const PI_TOTAL: usize = 3 * N + 4;

fn fe(x: i128) -> F {
    let p = F::ORDER as i128;
    F::from_canonical_u64((((x % p) + p) % p) as u64)
}

// ------------------------------------------------------------------ level 1: one world --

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
    f: Vec<Target>,
    p: Vec<Target>,
    t: Vec<Target>,
    burns: Vec<Target>,
    salt: Vec<Target>,
    ep: Vec<EpochT>,
}

fn world_circuit() -> WorldCircuit {
    let mut b = CircuitBuilder::<F, D>::new(CircuitConfig::standard_recursion_zk_config());
    let pubvec = |b: &mut CircuitBuilder<F, D>| -> Vec<Target> {
        (0..N).map(|_| { let x = b.add_virtual_target(); b.register_public_input(x); x }).collect()
    };
    let f = pubvec(&mut b);
    let p = pubvec(&mut b);
    let t = pubvec(&mut b);
    let burns: Vec<Target> = (0..N).map(|_| b.add_virtual_target()).collect();
    let salt: Vec<Target> = (0..4).map(|_| b.add_virtual_target()).collect();
    let two24 = F::from_canonical_u64(1 << LIMB);
    let off = F::from_canonical_u64(OFF as u64);
    let mut total = b.zero();
    let mut ep = Vec::new();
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
        // 48-bit range checks, which also give the 24-bit limbs
        let (p0, p1) = b.split_low_high(p[i], LIMB, 48);
        let (l0, l1) = b.split_low_high(burns[i], LIMB, 48);
        let (q0, q1) = b.split_low_high(e.q, LIMB, 48);
        let (t0, t1) = b.split_low_high(t[i], LIMB, 48);
        let (r0, r1) = b.split_low_high(e.rem, LIMB, 48);
        b.range_check(e.h, 48);
        // rem < total
        let one = b.one();
        let tm1 = b.sub(t[i], one);
        let gap = b.sub(tm1, e.rem);
        b.range_check(gap, 48);
        // pool * burn = q * total + rem, over the integers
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
        let d1 = { let x = b.sub(mid_l, mid_r); b.add(x, c0) };
        let c1s = b.mul_const(two24, c1);
        b.connect(d1, c1s);
        let d2 = { let x = b.sub(hi_l, hi_r); b.add(x, c1) };
        let zero = b.zero();
        b.connect(d2, zero);
        // burn = 2h + r
        let two_h = b.mul_const(F::TWO, e.h);
        let hb = b.add(two_h, e.r.target);
        b.connect(hb, burns[i]);
        // activity share = min(q, h): s = 1 when q <= h
        let a = b.select(e.s, e.q, e.h);
        let h_q = b.sub(e.h, e.q);
        let q_h = b.sub(e.q, e.h);
        let slack = b.select(e.s, h_q, q_h);
        b.range_check(slack, 48);
        let issued = b.add(f[i], a);
        total = b.add(total, issued);
        ep.push(e);
    }
    let mut pre = burns.clone();
    pre.extend_from_slice(&salt);
    let commit = b.hash_n_to_hash_no_pad::<PoseidonHash>(pre);
    b.register_public_inputs(&commit.elements);
    b.register_public_input(total);
    WorldCircuit { data: b.build::<C>(), f, p, t, burns, salt, ep }
}

#[derive(Clone)]
struct WorldData {
    name: String,
    f: Vec<u64>,
    p: Vec<u64>,
    t: Vec<u64>,
    burns: Vec<u64>,
    issued: Vec<u64>,
    salt: [u64; 4],
}

#[derive(Clone, Copy, PartialEq)]
enum WorldCheat {
    None,
    PlusOne,     // one kepler more than the rule, in epoch 0
    TakeLarger,  // the larger of the two terms, in epoch 0
}

fn prove_world(wc: &WorldCircuit, w: &WorldData, cheat: WorldCheat) -> Result<ProofWithPublicInputs<F, C, D>> {
    let mut pw = PartialWitness::new();
    for i in 0..N {
        pw.set_target(wc.f[i], F::from_canonical_u64(w.f[i]))?;
        pw.set_target(wc.p[i], F::from_canonical_u64(w.p[i]))?;
        pw.set_target(wc.t[i], F::from_canonical_u64(w.t[i]))?;
        pw.set_target(wc.burns[i], F::from_canonical_u64(w.burns[i]))?;
        let (p, l, t) = (w.p[i] as i128, w.burns[i] as i128, w.t[i] as i128);
        let mut q = p * l / t;
        let mut rem = p * l % t;
        let h = l / 2;
        let mut s = q <= h;
        if i == 0 && cheat == WorldCheat::PlusOne {
            q += 1;
            rem -= t;
        }
        if i == 0 && cheat == WorldCheat::TakeLarger {
            s = !s;
        }
        let m = (1i128 << LIMB) - 1;
        let (p0, p1, l0, l1) = (p & m, p >> LIMB, l & m, l >> LIMB);
        let (q0, q1, t0, t1) = (q & m, q >> LIMB, t & m, t >> LIMB);
        let (r0, r1) = (rem & m, rem >> LIMB);
        let c0 = (p0 * l0 - q0 * t0 - r0) >> LIMB;
        let c1 = (p0 * l1 + p1 * l0 - q0 * t1 - q1 * t0 - r1 + c0) >> LIMB;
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
        pw.set_target(wc.salt[k], F::from_canonical_u64(w.salt[k]))?;
    }
    wc.data.prove(pw)
}

// --------------------------------------------------------------- level 2: the system --

struct SystemCircuit {
    data: CircuitData<F, C, D>,
    proofs: Vec<ProofWithPublicInputsTarget<D>>,
    burns: Vec<Vec<Target>>,
    salts: Vec<Vec<Target>>,
    r: Target,
    fp: Target,
    floor: Target,
    rem3: Target,
}

fn system_circuit(world: &CircuitData<F, C, D>) -> SystemCircuit {
    let mut b = CircuitBuilder::<F, D>::new(CircuitConfig::standard_recursion_zk_config());
    let vd = b.constant_verifier_data(&world.verifier_only);
    let r = b.add_virtual_target();
    b.register_public_input(r);
    b.range_check(r, 48);
    // floor pool = 20% of R, split equally among the three mature worlds; activity pool = the rest
    let fp = b.add_virtual_target();
    let five_fp = b.mul_const(F::from_canonical_u64(5), fp);
    b.connect(five_fp, r);
    let floor = b.add_virtual_target();
    let rem3 = b.add_virtual_target();
    b.range_check(rem3, 2);
    let two = b.two();
    let g = b.sub(two, rem3);
    b.range_check(g, 2); // rem3 <= 2
    let three_f = b.mul_const(F::from_canonical_u64(3), floor);
    let fsum = b.add(three_f, rem3);
    b.connect(fsum, fp);
    let pool = b.sub(r, fp);

    let mut proofs = Vec::new();
    let mut burns = Vec::new();
    let mut salts = Vec::new();
    for _ in 0..NW {
        let pt = b.add_virtual_proof_with_pis(&world.common);
        b.verify_proof::<C>(&pt, &vd, &world.common);
        let bw: Vec<Target> = (0..N).map(|_| b.add_virtual_target()).collect();
        let sw: Vec<Target> = (0..4).map(|_| b.add_virtual_target()).collect();
        let mut pre = bw.clone();
        pre.extend_from_slice(&sw);
        let h: HashOutTarget = b.hash_n_to_hash_no_pad::<PoseidonHash>(pre);
        for k in 0..4 {
            b.connect(h.elements[k], pt.public_inputs[PI_COMMIT + k]);
        }
        for i in 0..N {
            b.connect(pt.public_inputs[PI_F + i], floor);
            b.connect(pt.public_inputs[PI_P + i], pool);
        }
        proofs.push(pt);
        burns.push(bw);
        salts.push(sw);
    }
    // every world used the same totals, and each total is the sum of all worlds' committed burns
    let mut grand = b.zero();
    for i in 0..N {
        let t = proofs[0].public_inputs[PI_T + i];
        for w in 1..NW {
            b.connect(proofs[w].public_inputs[PI_T + i], t);
        }
        let mut sum = b.zero();
        for w in 0..NW {
            sum = b.add(sum, burns[w][i]);
        }
        b.connect(sum, t);
    }
    let tvec: Vec<Target> = (0..N).map(|i| proofs[0].public_inputs[PI_T + i]).collect();
    let th = b.hash_n_to_hash_no_pad::<PoseidonHash>(tvec);
    b.register_public_inputs(&th.elements);
    for w in 0..NW {
        let tw = proofs[w].public_inputs[PI_TOTAL];
        b.register_public_input(tw);
        grand = b.add(grand, tw);
    }
    b.register_public_input(grand);
    // the system never issues more than the global reward of the period
    let cap = b.mul_const(F::from_canonical_u64(N as u64), r);
    let room = b.sub(cap, grand);
    b.range_check(room, 56);
    SystemCircuit { data: b.build::<C>(), proofs, burns, salts, r, fp, floor, rem3 }
}

fn prove_system(
    sc: &SystemCircuit,
    proofs: &[ProofWithPublicInputs<F, C, D>],
    worlds: &[WorldData],
    r: u64,
    lie_burn: bool,
) -> Result<ProofWithPublicInputs<F, C, D>> {
    let mut pw = PartialWitness::new();
    pw.set_target(sc.r, F::from_canonical_u64(r))?;
    let fp = r / 5;
    pw.set_target(sc.fp, F::from_canonical_u64(fp))?;
    pw.set_target(sc.floor, F::from_canonical_u64(fp / 3))?;
    pw.set_target(sc.rem3, F::from_canonical_u64(fp % 3))?;
    for w in 0..NW {
        pw.set_proof_with_pis_target(&sc.proofs[w], &proofs[w])?;
        for i in 0..N {
            let mut v = worlds[w].burns[i];
            if lie_burn && w == 2 && i == 0 {
                v += 1;
            }
            pw.set_target(sc.burns[w][i], F::from_canonical_u64(v))?;
        }
        for k in 0..4 {
            pw.set_target(sc.salts[w][k], F::from_canonical_u64(worlds[w].salt[k]))?;
        }
    }
    sc.data.prove(pw)
}

// ------------------------------------------------------------------------------ data --

fn load() -> (Vec<WorldData>, u64) {
    let text = std::fs::read_to_string("../worlds_rule.csv").expect("../worlds_rule.csv");
    let names = ["earth", "moon", "mars"];
    let mut ws: Vec<WorldData> = names
        .iter()
        .enumerate()
        .map(|(k, n)| WorldData {
            name: n.to_string(),
            f: vec![], p: vec![], t: vec![], burns: vec![], issued: vec![],
            // illustrative salts; a real world draws 4 random field elements and keeps them secret
            salt: [0x9e37_79b9 + k as u64, 0x7f4a_7c15, 0x85eb_ca6b ^ (k as u64), 0xc2b2_ae35],
        })
        .collect();
    let mut by_world: std::collections::HashMap<String, Vec<(u64, u64)>> = Default::default();
    let mut rows = vec![];
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("# ") {
            if let Some((name, vals)) = rest.split_once(" prev1=") {
                let (a, b) = vals.split_once(" prev2=").unwrap();
                by_world.insert(name.to_string(), vec![(a.parse().unwrap(), b.parse().unwrap())]);
            }
            continue;
        }
        let f: Vec<&str> = line.split(',').collect();
        rows.push((f[1].to_string(), f[2..].iter().map(|x| x.parse::<u64>().unwrap()).collect::<Vec<u64>>()));
    }
    for w in ws.iter_mut() {
        let (prev1, prev2) = by_world[&w.name][0];
        let own: Vec<&Vec<u64>> = rows.iter().filter(|(n, _)| *n == w.name).map(|(_, v)| v).collect();
        let burned: Vec<u64> = own.iter().map(|v| v[3]).collect();
        for i in 0..N {
            let v = own[i];
            w.f.push(v[0]);
            w.p.push(v[1]);
            w.t.push(v[2]);
            w.issued.push(v[4]);
            // burns two epochs earlier
            w.burns.push(match i { 0 => prev2, 1 => prev1, _ => burned[i - 2] });
        }
    }
    let r = ws[0].p[0] + 3 * ws[0].f[0]; // R = activity pool + floor pool (floor pool divides by 3 here)
    (ws, r)
}

fn kb(p: &ProofWithPublicInputs<F, C, D>) -> String {
    format!("{:.0} KB", p.to_bytes().len() as f64 / 1024.0)
}

fn main() -> Result<()> {
    let (worlds, r) = load();
    println!("Data: Earth, Moon and Mars, epochs 156-207 (one halving period), simulator v0.2 seed 7. R = {r} keplers per epoch.\n");

    let t = Instant::now();
    let wc = world_circuit();
    println!("World circuit built in {:.1} s (degree 2^{}).", t.elapsed().as_secs_f64(), wc.data.common.degree_bits());
    let t = Instant::now();
    let sc = system_circuit(&wc.data);
    println!("System circuit built in {:.1} s (degree 2^{}).\n", t.elapsed().as_secs_f64(), sc.data.common.degree_bits());

    println!("LEVEL 1: one zero-knowledge proof per world");
    let mut proofs = vec![];
    for w in &worlds {
        let t = Instant::now();
        let p = prove_world(&wc, w, WorldCheat::None)?;
        let pt = t.elapsed().as_secs_f64();
        let t = Instant::now();
        wc.data.verify(p.clone())?;
        let vt = t.elapsed().as_secs_f64() * 1000.0;
        let proven = p.public_inputs[PI_TOTAL].to_canonical_u64();
        let sim: u64 = w.issued.iter().sum();
        println!("  {:5}: accepted | {}, proved in {:.2} s, verified in {:.1} ms | proven total {} = simulator {}: {}",
            w.name, kb(&p), pt, vt, proven, sim, proven == sim);
        proofs.push(p);
    }
    let pis = &proofs[2].public_inputs;
    let burns_shown = worlds[2].burns.iter().any(|b| pis.iter().any(|x| x.to_canonical_u64() == *b));
    println!("  Mars's per-epoch burns appear among its public inputs: {burns_shown}");

    println!("\nLEVEL 2: one proof that verifies all three world proofs");
    let t = Instant::now();
    let sp = prove_system(&sc, &proofs, &worlds, r, false)?;
    let pt = t.elapsed().as_secs_f64();
    let t = Instant::now();
    sc.data.verify(sp.clone())?;
    let vt = t.elapsed().as_secs_f64() * 1000.0;
    let out: Vec<u64> = sp.public_inputs.iter().map(|x| x.to_canonical_u64()).collect();
    println!("  system: accepted | {}, proved in {:.2} s, verified in {:.1} ms", kb(&sp), pt, vt);
    println!("  public outputs: R = {}, per-world totals = {:?}, grand total = {} keplers ({:.2} PXA), cap 52R = {}",
        out[0], &out[5..8], out[8], out[8] as f64 / 1e8, 52 * r);
    println!("  number of public inputs: world proof {}, system proof {}", proofs[0].public_inputs.len(), out.len());

    println!("\nCHEATS");
    let report = |label: &str, res: Result<bool>| match res {
        Ok(true) => println!("  {label}: ACCEPTED"),
        Ok(false) => println!("  {label}: rejected by the verifier"),
        Err(e) => println!("  {label}: no proof could be made ({})", e.to_string().lines().next().unwrap_or("")),
    };
    let try_world = |w: &WorldData, c: WorldCheat| -> Result<bool> {
        let p = prove_world(&wc, w, c)?;
        Ok(wc.data.verify(p).is_ok())
    };
    report("1. Mars issues one kepler more than the rule in one epoch", try_world(&worlds[2], WorldCheat::PlusOne));
    report("2. Mars takes the larger term instead of the smaller", try_world(&worlds[2], WorldCheat::TakeLarger));

    // 3. Mars claims it burned more than it did: its own proof is valid, the system proof is not
    let mut mars_hi = worlds[2].clone();
    mars_hi.burns[0] += 10_000_000_000; // 100 PXA of burns that never happened
    let p_hi = prove_world(&wc, &mars_hi, WorldCheat::None)?;
    let gain = p_hi.public_inputs[PI_TOTAL].to_canonical_u64() as i64 - proofs[2].public_inputs[PI_TOTAL].to_canonical_u64() as i64;
    report(&format!("3a. Mars claims 100 PXA of burns it never made (gain {} PXA), its own proof alone", gain as f64 / 1e8),
        Ok(wc.data.verify(p_hi.clone()).is_ok()));
    let mut ws3 = worlds.clone();
    ws3[2] = mars_hi;
    let mixed = vec![proofs[0].clone(), proofs[1].clone(), p_hi];
    report("3b. The same proof inside the system proof",
        prove_system(&sc, &mixed, &ws3, r, false).map(|p| sc.data.verify(p).is_ok()));

    // 4. Moon claims a floor one kepler larger: valid alone, rejected by the system
    let mut moon = worlds[1].clone();
    for f in moon.f.iter_mut() { *f += 1; }
    let p_moon = prove_world(&wc, &moon, WorldCheat::None)?;
    report("4a. Moon claims a floor one kepler larger, its own proof alone", Ok(wc.data.verify(p_moon.clone()).is_ok()));
    let mixed = vec![proofs[0].clone(), p_moon, proofs[2].clone()];
    report("4b. The same proof inside the system proof", prove_system(&sc, &mixed, &worlds, r, false).map(|p| sc.data.verify(p).is_ok()));

    report("5. Honest world proofs, but Mars's burns opened with one kepler changed",
        prove_system(&sc, &proofs, &worlds, r, true).map(|p| sc.data.verify(p).is_ok()));
    let mut forged = sp.clone();
    forged.public_inputs[8] += F::ONE;
    report("6. Honest system proof with the grand total edited by one kepler", Ok(sc.data.verify(forged).is_ok()));
    let mut forged = sp.clone();
    forged.public_inputs[0] += F::ONE;
    report("7. Honest system proof presented with a different R", Ok(sc.data.verify(forged).is_ok()));
    Ok(())
}
