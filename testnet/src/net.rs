//! Length-prefixed bincode frames over TCP.

use crate::types::Msg;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::Duration;

pub fn write_msg(s: &mut TcpStream, m: &Msg) -> std::io::Result<()> {
    let b = bincode::serialize(m).unwrap();
    s.write_all(&(b.len() as u32).to_le_bytes())?;
    s.write_all(&b)
}

pub fn read_msg(s: &mut TcpStream) -> std::io::Result<Msg> {
    let mut len = [0u8; 4];
    s.read_exact(&mut len)?;
    let n = u32::from_le_bytes(len) as usize;
    if n > 64 << 20 {
        return Err(std::io::Error::other("frame too large"));
    }
    let mut b = vec![0u8; n];
    s.read_exact(&mut b)?;
    bincode::deserialize(&b).map_err(std::io::Error::other)
}

pub enum Inbound {
    Msg(Msg, Option<TcpStream>), // the stream is given back for Subscribe and GetBlocks
}

/// Accepts connections and forwards every frame to the node's inbox.
pub fn listen(addr: &str, inbox: Sender<Inbound>) {
    let l = TcpListener::bind(addr).unwrap_or_else(|e| panic!("bind {addr}: {e}"));
    thread::spawn(move || {
        for s in l.incoming().flatten() {
            let inbox = inbox.clone();
            thread::spawn(move || {
                let mut s = s;
                s.set_nodelay(true).ok();
                while let Ok(m) = read_msg(&mut s) {
                    let back = match m {
                        Msg::Subscribe | Msg::GetBlocks { .. } => s.try_clone().ok(),
                        _ => None,
                    };
                    if inbox.send(Inbound::Msg(m, back)).is_err() {
                        return;
                    }
                }
            });
        }
    });
}

/// A connection to one peer that reconnects on failure. Messages sent while down are dropped.
pub fn peer(addr: String) -> Sender<Msg> {
    let (tx, rx): (Sender<Msg>, Receiver<Msg>) = channel();
    thread::spawn(move || {
        let mut conn: Option<TcpStream> = None;
        let mut retry_at = std::time::Instant::now();
        for m in rx {
            for _ in 0..2 {
                if conn.is_none() {
                    if std::time::Instant::now() < retry_at {
                        break;
                    }
                    retry_at = std::time::Instant::now() + Duration::from_millis(500);
                    conn = TcpStream::connect_timeout(&addr.parse().unwrap(), Duration::from_millis(200)).ok();
                    if let Some(c) = &conn {
                        c.set_nodelay(true).ok();
                    }
                }
                let ok = match conn.as_mut() {
                    Some(c) => write_msg(c, &m).is_ok(),
                    None => false,
                };
                if ok {
                    break;
                }
                conn = None;
            }
        }
    });
    tx
}
