//! Contract model for gossip: authenticated membership observations,
//! convergence and bounded state.
//!
//! Models the design constraints in README.md: authenticated membership
//! observations, regional gossip and bounded anti-entropy. Suspicion is
//! not ownership authority. Membership state grows with peers, not with
//! events — repeated observations and gossip rounds never grow it.
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Auth { Authenticated, Unauthenticated }

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
struct Fact {
    incarnation: u64,
    suspect: bool,
}

/// The membership view: one fact per peer. Bounded by the number of peers
/// ever observed — events (re-observations, gossip rounds) never add
/// entries.
struct Membership {
    facts: BTreeMap<u64, Fact>,
    ownership: BTreeMap<String, u64>, // actor id -> owner peer; suspicion never edits it
}

impl Membership {
    fn observe(&mut self, peer: u64, fact: Fact, auth: Auth) -> bool {
        if auth == Auth::Unauthenticated {
            return false; // ignored, not merged
        }
        let merge = match self.facts.get(&peer) {
            None => true,
            Some(cur) => fact.incarnation > cur.incarnation
                || (fact.incarnation == cur.incarnation && fact.suspect && !cur.suspect),
        };
        if merge {
            self.facts.insert(peer, fact);
        }
        merge
    }

    /// One anti-entropy round: merge the remote's facts into the local
    /// view. Newer incarnations win; suspicion only ever escalates at an
    /// equal incarnation. Bounded: no entry is created for a peer the
    /// remote does not know, and repeated rounds converge without growth.
    fn anti_entropy(&mut self, remote: &Membership) {
        for (peer, fact) in &remote.facts {
            self.observe(*peer, *fact, Auth::Authenticated);
        }
    }

    fn size(&self) -> usize {
        self.facts.len()
    }

    fn set_owner(&mut self, actor: &str, peer: u64) {
        self.ownership.insert(actor.to_string(), peer);
    }
    fn owner(&self, actor: &str) -> Option<u64> {
        self.ownership.get(actor).copied()
    }
}

fn fact(inc: u64, suspect: bool) -> Fact {
    Fact { incarnation: inc, suspect }
}

#[test]
fn unauthenticated_observations_are_ignored() {
    let mut m = Membership { facts: BTreeMap::new(), ownership: BTreeMap::new() };
    assert!(!m.observe(1, fact(1, false), Auth::Unauthenticated));
    assert_eq!(m.size(), 0);
    assert!(m.observe(1, fact(1, false), Auth::Authenticated));
    assert_eq!(m.size(), 1);
}

#[test]
fn newer_incarnation_wins_and_suspicion_escalates() {
    let mut m = Membership { facts: BTreeMap::new(), ownership: BTreeMap::new() };
    m.observe(1, fact(1, false), Auth::Authenticated); // new peer: merged
    // Equal incarnation: suspicion escalates, but never clears.
    assert!(m.observe(1, fact(1, true), Auth::Authenticated));
    assert!(!m.observe(1, fact(1, false), Auth::Authenticated));
    // Stale observation: ignored.
    assert!(!m.observe(1, fact(0, false), Auth::Authenticated));
    // Newer incarnation: wins outright, suspicion cleared.
    assert!(m.observe(1, fact(2, false), Auth::Authenticated));
    assert_eq!(m.facts[&1], fact(2, false));
}

#[test]
fn anti_entropy_converges_and_stays_bounded() {
    let mut a = Membership { facts: BTreeMap::new(), ownership: BTreeMap::new() };
    let mut b = Membership { facts: BTreeMap::new(), ownership: BTreeMap::new() };
    for peer in 0..5 {
        a.observe(peer, fact(peer + 1, false), Auth::Authenticated);
    }
    for peer in 3..8 {
        b.observe(peer, fact(peer + 1, peer == 4), Auth::Authenticated);
    }
    // Two rounds of anti-entropy converge both views.
    for _ in 0..2 {
        a.anti_entropy(&b);
        b.anti_entropy(&a);
    }
    assert_eq!(a.facts, b.facts);
    // Bounded: the merged view has one entry per known peer, never more.
    assert_eq!(a.size(), 8);
    // Repeated rounds with no new information do not grow the table.
    for _ in 0..50 {
        a.anti_entropy(&b);
    }
    assert_eq!(a.size(), 8);
}

#[test]
fn suspicion_is_not_ownership_authority() {
    let mut m = Membership { facts: BTreeMap::new(), ownership: BTreeMap::new() };
    m.set_owner("orders", 1);
    m.observe(1, fact(1, true), Auth::Authenticated); // owner becomes suspect
    // Ownership is unaffected: suspicion does not transfer or drop it.
    assert_eq!(m.owner("orders"), Some(1));
    // Only an explicit re-assignment moves ownership.
    m.set_owner("orders", 2);
    assert_eq!(m.owner("orders"), Some(2));
}