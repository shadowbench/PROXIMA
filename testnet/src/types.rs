//! Wire types, hashing and signatures.

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub type Hash = [u8; 32];
pub type Key = [u8; 32];

pub const KEPLER: u64 = 100_000_000;

pub fn sha(bytes: &[u8]) -> Hash {
    Sha256::digest(bytes).into()
}

pub fn hash_of<T: Serialize>(x: &T) -> Hash {
    sha(&bincode::serialize(x).unwrap())
}

pub fn sign(key: &SigningKey, msg: &[u8]) -> Vec<u8> {
    key.sign(msg).to_bytes().to_vec()
}

pub fn verify(pubkey: &Key, msg: &[u8], sig: &[u8]) -> bool {
    let Ok(vk) = VerifyingKey::from_bytes(pubkey) else { return false };
    let Ok(sig) = <[u8; 64]>::try_from(sig) else { return false };
    vk.verify(msg, &Signature::from_bytes(&sig)).is_ok()
}

pub fn key_from_seed(seed: &str) -> SigningKey {
    SigningKey::from_bytes(&sha(seed.as_bytes()))
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Header {
    pub world: u8,
    pub height: u64,
    pub time: u64, // milliseconds since genesis, BFT time chosen by the proposer
    pub prev: Hash,
    pub proposer: u8,
    pub txs_hash: Hash,
    pub reports_hash: Hash, // hash of the epoch reports closed in this block, zero if none
    pub state_hash: Hash,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Block {
    pub header: Header,
    pub txs: Vec<Tx>,
    pub reports: Vec<EpochReport>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Outgoing {
    pub id: Hash,
    pub dest: u8,
    pub to: Key,
    pub amount: u64,
}

/// What a world publishes when an epoch closes: its fee burns and its outgoing transfers.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct EpochReport {
    pub world: u8,
    pub epoch: u64,
    pub burned: u64,
    pub close_time: u64,
    pub outgoing: Vec<Outgoing>,
}

/// A finalized block header of another world, its commit certificate, and the reports it closed.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReportPacket {
    pub src: u8,
    pub header: Header,
    pub round: u32,
    pub cert: Vec<(u8, Vec<u8>)>,
    pub reports: Vec<EpochReport>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum TxBody {
    Transfer { to: Key, amount: u64 },
    BurnOut { dest: u8, to: Key, amount: u64 },
    Report(ReportPacket),
    Centaura(CentauraOp),
}

/// Operations on Centaura, the stable money that runs on each world (amounts in micro-units).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum CentauraOp {
    Transfer { to: Key, amount: u64 },
    Exit { amount: u64 },
    CancelExit,
    Entry { amount: u64 },
    CancelEntry,
    BuyS { q: u64, num: u64, den: u64 },
    SellS { s: u64, num: u64, den: u64 },
    /// A market reading for the anchor: B's time-weighted price against one dollar issuer's
    /// token on one chain. In production it carries a light-client or storage proof of that
    /// market's state; on this testnet the proof is a signature by the market's own key.
    Reading { chain: String, issuer: String, num: u64, den: u64 },
}

pub const CENTAURA_CHAINS: [&str; 5] = ["ethereum", "solana", "base", "arbitrum", "tron"];
pub const CENTAURA_ISSUERS: [&str; 3] = ["USDC", "USDT", "PYUSD"];

/// The key that signs one market's readings (testnet stand-in for a market-state proof).
pub fn market_key(chain: &str, issuer: &str) -> SigningKey {
    key_from_seed(&format!("proxima-testnet-market|{chain}|{issuer}"))
}

/// The testnet's market maker for S, quoting both sides every epoch.
pub fn market_maker(world: usize) -> SigningKey {
    key_from_seed(&format!("proxima-testnet-centaura-mm|{world}"))
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Tx {
    pub from: Key,
    pub body: TxBody,
    pub salt: u64,
    pub sig: Vec<u8>,
}

impl Tx {
    pub fn signed(key: &SigningKey, body: TxBody, salt: u64) -> Tx {
        let from = key.verifying_key().to_bytes();
        let sig = sign(key, &bincode::serialize(&(&from, &body, salt)).unwrap());
        Tx { from, body, salt, sig }
    }
    pub fn report(p: ReportPacket) -> Tx {
        Tx { from: [0; 32], body: TxBody::Report(p), salt: 0, sig: vec![] }
    }
    pub fn id(&self) -> Hash {
        hash_of(self)
    }
    pub fn sig_ok(&self) -> bool {
        match self.body {
            TxBody::Report(_) => true, // checked by the light client
            _ => verify(&self.from, &bincode::serialize(&(&self.from, &self.body, self.salt)).unwrap(), &self.sig),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum VoteKind {
    Prevote,
    Precommit,
}

pub fn vote_msg(kind: VoteKind, world: u8, height: u64, round: u32, hash: Option<Hash>) -> Vec<u8> {
    bincode::serialize(&(kind, world, height, round, hash)).unwrap()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Vote {
    pub kind: VoteKind,
    pub height: u64,
    pub round: u32,
    pub hash: Option<Hash>,
    pub validator: u8,
    pub sig: Vec<u8>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Msg {
    Proposal { height: u64, round: u32, valid_round: i64, block: Block, sig: Vec<u8> },
    Vote(Vote),
    Commit { block: Block, round: u32, cert: Vec<(u8, Vec<u8>)> },
    Tx { tx: Tx, gossip: bool },
    GetBlocks { from: u64 },
    Subscribe,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WorldCfg {
    pub name: String,
    pub validators: Vec<String>, // hex public keys
    pub addrs: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    pub epoch_ms: u64,
    pub grace_ms: u64,
    pub halving_epochs: u64,
    pub block_ms: u64,
    pub r0_total: u64,
    pub tail_total: u64,
    pub fee: u64,
    pub genesis_users: usize,
    pub genesis_balance: u64,
    pub worlds: Vec<WorldCfg>,
}

impl Config {
    pub fn load(path: &str) -> Config {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }
    pub fn pubkey(&self, world: usize, i: usize) -> Key {
        hex::decode(&self.worlds[world].validators[i]).unwrap().try_into().unwrap()
    }
    pub fn epoch_of(&self, t: u64) -> u64 {
        t / self.epoch_ms
    }
    pub fn global_reward(&self, e: u64) -> u64 {
        let k = e / self.halving_epochs;
        if k >= 63 { self.tail_total } else { (self.r0_total >> k).max(self.tail_total) }
    }
}

pub fn user_key(world: usize, i: usize) -> SigningKey {
    key_from_seed(&format!("proxima-testnet-user|{world}|{i}"))
}

pub fn treasury(world: u8) -> Key {
    let mut k = [0xEE; 32];
    k[0] = world;
    k
}
