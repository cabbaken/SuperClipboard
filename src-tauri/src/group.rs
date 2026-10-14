//! Trusted group introductions travel inside the existing encrypted sync exchange.
use crate::{
    lan::{address, Peer},
    store::Result,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub(crate) const MAX_MEMBERS: usize = 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Member {
    pub id: String,
    pub name: String,
    pub address: String,
    pub public_key: String,
}
impl From<&Peer> for Member {
    fn from(peer: &Peer) -> Self {
        Self {
            id: peer.id.clone(),
            name: peer.name.clone(),
            address: peer.address.clone(),
            public_key: peer.public_key.clone(),
        }
    }
}

pub(crate) fn validate(
    members: &[Member],
    source: (&str, &str),
    local: (&str, &str),
    peers: &[Peer],
) -> Result<()> {
    let mut ids = HashSet::new();
    if members.len() > MAX_MEMBERS
        || members.iter().any(|m| {
            m.id.is_empty()
                || m.id.len() > 128
                || m.name.trim().is_empty()
                || m.name.len() > 128
                || m.address.len() > 128
                || address(&m.address).is_err()
                || m.public_key.len() != 64
                || !m.public_key.bytes().all(|b| b.is_ascii_hexdigit())
                || !ids.insert(&m.id)
        })
    {
        return Err("Invalid paired-group member inventory.".into());
    }
    for member in members {
        let expected = if member.id == source.0 {
            Some(source.1)
        } else if member.id == local.0 {
            Some(local.1)
        } else {
            peers
                .iter()
                .find(|p| p.id == member.id)
                .map(|p| p.public_key.as_str())
        };
        if expected.is_some_and(|key| !key.eq_ignore_ascii_case(&member.public_key)) {
            return Err("Group member key conflicts with an existing device identity. Verify the device and pair it explicitly.".into());
        }
    }
    Ok(())
}

pub(crate) fn merge(
    peers: &mut Vec<Peer>,
    members: &[Member],
    source: &str,
    local: &str,
    blocked: &[String],
) -> Result<bool> {
    let mut updated = peers.clone();
    for member in members {
        if member.id == local || blocked.contains(&member.id) {
            continue;
        }
        if let Some(peer) = updated.iter_mut().find(|p| p.id == member.id) {
            // A directly authenticated member can rename itself. A third-party
            // advertisement cannot undo a saved address or rename another peer.
            if member.id == source {
                peer.name = member.name.clone();
            }
        } else {
            updated.push(Peer {
                id: member.id.clone(),
                name: member.name.clone(),
                address: member.address.clone(),
                public_key: member.public_key.to_ascii_lowercase(),
                last_sync: None,
                error: String::new(),
                introduced_by: Some(source.into()),
            });
        }
    }
    if updated.len() >= MAX_MEMBERS {
        return Err("Paired group exceeds 1,024 computers.".into());
    }
    let changed = updated.len() != peers.len()
        || updated
            .iter()
            .zip(peers.iter())
            .any(|(a, b)| a.name != b.name);
    *peers = updated;
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn member(id: &str) -> Member {
        Member {
            id: id.into(),
            name: id.into(),
            address: "127.0.0.1:45877".into(),
            public_key: "12".repeat(32),
        }
    }
    fn peer(id: &str) -> Peer {
        let m = member(id);
        Peer {
            id: m.id,
            name: m.name,
            address: m.address,
            public_key: m.public_key,
            last_sync: None,
            error: String::new(),
            introduced_by: None,
        }
    }
    #[test]
    fn group_introductions_preserve_pins_addresses_and_local_removals() {
        let mut peers = vec![peer("b"), peer("c")];
        peers[1].address = "100.101.102.103:40000".into();
        let mut advertised_b = member("b");
        advertised_b.name = "Renamed B".into();
        let mut advertised_c = member("c");
        advertised_c.name = "Stale C".into();
        let members = vec![advertised_b, advertised_c, member("d"), member("removed")];
        validate(
            &members,
            ("b", &"12".repeat(32)),
            ("a", &"34".repeat(32)),
            &peers,
        )
        .unwrap();
        assert!(merge(&mut peers, &members, "b", "a", &["removed".into()]).unwrap());
        assert_eq!(peers.len(), 3);
        assert_eq!(peers[0].name, "Renamed B");
        assert_eq!(peers[1].name, "c");
        assert_eq!(peers[1].address, "100.101.102.103:40000");
        assert_eq!(peers[2].introduced_by.as_deref(), Some("b"));
        assert!(!merge(&mut peers, &members, "b", "a", &["removed".into()]).unwrap());
        let mut conflict = member("c");
        conflict.public_key = "99".repeat(32);
        assert!(validate(
            &[conflict],
            ("b", &"12".repeat(32)),
            ("a", &"34".repeat(32)),
            &peers
        )
        .is_err());
    }
    #[test]
    fn group_member_bounds_and_duplicate_identity_are_checked() {
        let check = |members: &[Member]| {
            validate(
                members,
                ("b", &"12".repeat(32)),
                ("a", &"34".repeat(32)),
                &[],
            )
        };
        assert!(check(&[member("b")]).is_ok());
        assert!(check(&[member("b"), member("b")]).is_err());
        let mut bad = member("b");
        bad.public_key = "34".repeat(32);
        assert!(check(&[bad]).is_err());
        let mut bad = member("c");
        bad.public_key = "x".repeat(64);
        assert!(check(&[bad]).is_err());
        let mut bad = member("c");
        bad.address = "8.8.8.8:45877".into();
        assert!(check(&[bad]).is_err());
        let mut bad = member("c");
        bad.name = "x".repeat(129);
        assert!(check(&[bad]).is_err());
        let mut bad = member("c");
        bad.id = "x".repeat(129);
        assert!(check(&[bad]).is_err());
        let many: Vec<_> = (0..=MAX_MEMBERS)
            .map(|i| member(&format!("device-{i}")))
            .collect();
        assert!(check(&many).is_err());
    }
}
