//! Looks for lamps on the home network, once, when the window opens the list of lamps: Elgato and Hue say themselves over
//! multicast DNS (`_elg._tcp`, `_hue._tcp`), Govee answers its LAN interface's scan. One question each, a second to answer.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const WAIT: Duration = Duration::from_millis(1200);
const MDNS: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(224, 0, 0, 251)), 5353);
pub const ELGATO: &str = "_elg._tcp.local";
pub const HUE: &str = "_hue._tcp.local";
const GOVEE_GROUP: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(239, 255, 255, 250)), 4001);
/// Govee's lamps answer to this port, whoever asked.
pub const GOVEE_ANSWERS: u16 = 4002;

/// Something that answered: its service, where it is, its own name.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub service: &'static str,
    pub ip: IpAddr,
    pub port: Option<u16>,
    pub name: String,
}

/// A question for all of a service (RFC 6762: a "PTR"; from a port of our own, so the answers come to us alone).
fn question(services: &[&str]) -> Vec<u8> {
    let mut q = vec![0, 0, 0, 0, 0, services.len() as u8, 0, 0, 0, 0, 0, 0];
    for s in services {
        for part in s.split('.') {
            q.push(part.len() as u8);
            q.extend(part.as_bytes());
        }
        q.extend([0, 0, 12, 0, 1]);
    }
    q
}

/// A name in a DNS answer and where it ends; None for a broken one (a pointer may only go back, so this ends).
fn name(b: &[u8], mut at: usize) -> Option<(String, usize)> {
    let (mut out, mut end) = (Vec::<String>::new(), None);
    loop {
        let len = usize::from(*b.get(at)?);
        match len {
            0 => return Some((out.join("."), end.unwrap_or(at + 1))),
            l if l & 0xc0 == 0xc0 => {
                let to = (l & 0x3f) << 8 | usize::from(*b.get(at + 1)?);
                end = end.or(Some(at + 2));
                if to >= at {
                    return None;
                }
                at = to;
            }
            l if l < 64 => {
                out.push(String::from_utf8_lossy(b.get(at + 1..at + 1 + l)?).into_owned());
                at += 1 + l;
            }
            _ => return None,
        }
    }
}

/// What an answer says: the instance's name of one of the services, and its port when it is there too.
pub fn answer(b: &[u8], services: &[&'static str]) -> Option<(&'static str, String, Option<u16>)> {
    let count = |i: usize| Some(usize::from(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?])));
    let mut at = 12;
    for _ in 0..count(4)? {
        at = name(b, at)?.1 + 4;
    }
    let (mut found, mut port) = (None, None);
    for _ in 0..count(6)? + count(8)? + count(10)? {
        let Some((owner, next)) = name(b, at) else { break };
        let (Some(kind), Some(len)) = (count(next), count(next + 8)) else { break };
        let data = next + 10;
        if kind == 12
            && let Some(s) = services.iter().find(|s| owner.eq_ignore_ascii_case(s))
            && let Some((instance, _)) = name(b, data)
        {
            // "Key Light 4A2B._elg._tcp.local"
            let own = instance.len().checked_sub(s.len() + 1).and_then(|n| instance.get(..n)).unwrap_or(&instance).to_string();
            found = found.or(Some((*s, own)));
        }
        if kind == 33 {
            port = port.or(count(data + 4).map(|p| p as u16));
        }
        at = data + len;
    }
    found.map(|(s, n)| (s, n, port))
}

/// Everyone who answered, each once.
pub fn mdns(services: &[&'static str], to: SocketAddr) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else { return out };
    if let Err(e) = socket.send_to(&question(services), to) {
        log::info!("lamps: nobody can be asked on this network ({e})");
        return out;
    }
    listen(&socket, |b, from| {
        if let Some((service, name, port)) = answer(b, services)
            && !out.iter().any(|f| f.ip == from.ip() && f.service == service)
        {
            out.push(Found { service, ip: from.ip(), port, name });
        }
    });
    out
}

fn listen(socket: &UdpSocket, mut heard: impl FnMut(&[u8], SocketAddr)) {
    let until = Instant::now() + WAIT;
    let mut buf = [0u8; 4096];
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() || socket.set_read_timeout(Some(left)).is_err() {
            return;
        }
        match socket.recv_from(&mut buf) {
            Ok((n, from)) => heard(&buf[..n], from),
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => return,
            // Windows tells here that an earlier datagram found nobody
            Err(_) => {}
        }
    }
}

/// Govee's lamps that have "LAN control" on: address and model.
pub fn govee(to: SocketAddr) -> Result<HashMap<IpAddr, String>, String> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, GOVEE_ANSWERS)).map_err(|_| "another program on this computer listens for Govee's lamps".to_string())?;
    let scan = json!({"msg": {"cmd": "scan", "data": {"account_topic": "reserve"}}});
    socket.send_to(scan.to_string().as_bytes(), to).map_err(|e| e.to_string())?;
    let mut out = HashMap::new();
    listen(&socket, |b, _| {
        if let Some((ip, model)) = scanned(b) {
            out.insert(ip, model);
        }
    });
    Ok(out)
}

fn scanned(b: &[u8]) -> Option<(IpAddr, String)> {
    let v: Value = serde_json::from_slice(b).ok()?;
    (v["msg"]["cmd"] == "scan").then_some(())?;
    let data = &v["msg"]["data"];
    Some((data["ip"].as_str()?.parse().ok()?, data["sku"].as_str().unwrap_or("").to_string()))
}

/// Everything at once.
pub fn all() -> (Vec<Found>, HashMap<IpAddr, String>) {
    let govee = std::thread::spawn(|| govee(GOVEE_GROUP));
    let found = mdns(&[ELGATO, HUE], MDNS);
    let govee = govee.join().unwrap_or_else(|_| Ok(HashMap::new())).unwrap_or_else(|e| {
        log::info!("lamps: {e}");
        HashMap::new()
    });
    (found, govee)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An answer as a Key Light gives it: the question again, a pointer to it, the name, its port.
    fn key_light() -> Vec<u8> {
        let mut b = question(&[ELGATO]);
        (b[2], b[7], b[11]) = (0x84, 1, 1);
        // PTR: owner = the question's name (offset 12)
        b.extend([0xc0, 12, 0, 12, 0, 1, 0, 0, 0, 120, 0, 17, 14]);
        b.extend(b"Key Light 4A2B");
        b.extend([0xc0, 12]);
        // SRV of the instance: its name begins 12 bytes into the PTR, which follows the header (12) and the question (21)
        let instance = 12 + 21 + 12;
        b.extend([0xc0, instance, 0, 33, 0, 1, 0, 0, 0, 120, 0, 8, 0, 0, 0, 0, 0x23, 0xa3, 0xc0, 12]);
        b
    }

    #[test]
    fn a_question_and_an_answer() {
        let q = question(&[ELGATO, HUE]);
        assert_eq!((q[5], name(&q, 12)), (2, Some((ELGATO.to_string(), 29))));
        assert_eq!(answer(&key_light(), &[HUE, ELGATO]), Some((ELGATO, "Key Light 4A2B".into(), Some(9123))));
        assert_eq!(answer(&key_light(), &[HUE]), None);
    }

    #[test]
    fn broken_answers_do_no_harm() {
        let whole = key_light();
        for cut in 0..whole.len() {
            let _ = answer(&whole[..cut], &[ELGATO]);
        }
        // a name that points at itself
        let mut round = question(&[ELGATO]);
        (round[7], round[5]) = (1, 0);
        round.truncate(12);
        round.extend([0xc0, 12, 0, 12]);
        assert_eq!(answer(&round, &[ELGATO]), None);
    }

    #[test]
    fn a_lamp_that_answers_here_is_found() {
        let lamp = UdpSocket::bind("127.0.0.1:0").unwrap();
        let at = lamp.local_addr().unwrap();
        std::thread::spawn(move || {
            let mut b = [0; 512];
            let (_, from) = lamp.recv_from(&mut b).unwrap();
            for _ in 0..2 {
                lamp.send_to(&key_light(), from).unwrap();
            }
        });
        let found = mdns(&[ELGATO, HUE], at);
        assert_eq!(found, [Found { service: ELGATO, ip: at.ip(), port: Some(9123), name: "Key Light 4A2B".into() }], "answered twice, listed once");
    }

    #[test]
    fn govees_scan_answer() {
        let b = br#"{"msg":{"cmd":"scan","data":{"ip":"192.168.1.23","device":"1F:80:C5:32:32:36:72:4E","sku":"H618A"}}}"#;
        assert_eq!(scanned(b), Some(("192.168.1.23".parse().unwrap(), "H618A".into())));
        assert_eq!(scanned(br#"{"msg":{"cmd":"devStatus","data":{}}}"#), None);
        assert_eq!(scanned(b"no json"), None);
    }
}
