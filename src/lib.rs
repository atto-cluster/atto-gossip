//! Only authenticated direct observations can clear suspicion. Relayed
//! membership hints merely nominate addresses for an independent probe.
use atto_discovery::{Credential, PeerTable};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    net::{SocketAddr, ToSocketAddrs},
};
pub fn seeds<'a>(items: impl IntoIterator<Item = &'a str>) -> io::Result<Vec<SocketAddr>> {
    let mut result = BTreeSet::new();
    for item in items.into_iter().take(64) {
        for addr in item.to_socket_addrs()?.take(16) {
            if addr.port() != 0 && !addr.ip().is_unspecified() && !addr.ip().is_multicast() {
                result.insert(addr);
            }
            if result.len() == 64 {
                return Ok(result.into_iter().collect());
            }
        }
    }
    Ok(result.into_iter().collect())
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Beat {
    pub id: u64,
    pub incarnation: u64,
    pub seq: u64,
    pub addr: SocketAddr,
}
#[derive(Default)]
pub struct Membership {
    peers: PeerTable,
    latest: BTreeMap<u64, (Beat, u64)>,
    now: u64,
}
impl Membership {
    pub fn direct(&mut self, authenticated_id: u64, b: Beat, now: u64) -> bool {
        if b.id != authenticated_id
            || [b.id, b.incarnation, b.seq].contains(&0)
            || now < self.now
            || b.addr.port() == 0
        {
            return false;
        }
        if let Some((prev, _)) = self.latest.get(&b.id) {
            if b.incarnation < prev.incarnation {
                return false;
            }
            if b.incarnation == prev.incarnation {
                if b.seq <= prev.seq || b.addr != prev.addr {
                    return false;
                }
                self.now = now;
                self.latest.insert(b.id, (b, now));
                return true;
            }
        } else if self.latest.len() >= 1024 {
            return false;
        }
        if self
            .peers
            .register(b.id, &b.addr.to_string(), b.incarnation, Credential::Valid)
            .is_err()
        {
            return false;
        }
        self.now = now;
        self.latest.insert(b.id, (b, now));
        true
    }
    pub fn tick(&mut self, now: u64, timeout: u64) {
        self.now = self.now.max(now);
        for (&id, (_, last)) in &self.latest {
            if self.now - *last >= timeout {
                self.peers.suspect(id);
            }
        }
    }
    pub fn suspect(&self, id: u64) -> Option<bool> {
        self.peers.peer(id).map(|p| p.suspect)
    }
    pub fn digest(&self) -> impl Iterator<Item = Beat> + '_ {
        self.latest.values().map(|(b, _)| *b)
    }
    pub fn probe_candidates(&self, remote: impl IntoIterator<Item = Beat>) -> Vec<Beat> {
        remote
            .into_iter()
            .take(1024)
            .filter(|b| {
                self.latest
                    .get(&b.id)
                    .is_none_or(|(old, _)| b.incarnation > old.incarnation)
            })
            .take(32)
            .collect()
    }
}
#[test]
fn reordering_and_rejoin() {
    let addr = seeds(["127.0.0.1:7400", "127.0.0.1:7400"]).unwrap();
    assert_eq!(addr.len(), 1);
    let b = Beat {
        id: 1,
        seq: 1,
        incarnation: 1,
        addr: addr[0],
    };
    let mut a = Membership::default();
    let mut c = Membership::default();
    assert!(!a.direct(2, b, 0));
    assert!(a.direct(1, b, 0));
    assert_eq!(c.probe_candidates(a.digest()), vec![b]);
    assert_eq!(c.suspect(1), None);
    assert!(c.direct(1, b, 0));
    c.tick(10, 10);
    assert_eq!(c.suspect(1), Some(true));
    assert!(!c.direct(1, b, 11));
    assert!(c.direct(
        1,
        Beat {
            incarnation: 2,
            ..b
        },
        12
    ));
    assert!(!c.direct(1, Beat { seq: 99, ..b }, 13));
    assert_eq!(c.suspect(1), Some(false));
}
