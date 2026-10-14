//! SuperClipboard protocol 1: Noise XX, pinned device keys, explicit invitations.
use crate::{
    group::{self, Member},
    models::Block,
    store::{err, now, Result, Store},
    sync::{self, Bundle, Inventory, Payload, Revision},
    transfer::{self, Control},
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    io::{Read, Write},
    net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};

const PATTERN: &str = "Noise_XX_25519_ChaChaPoly_BLAKE2s";
const PROLOGUE: &[u8] = b"SuperClipboard LAN protocol 1";
const MAX_JSON: usize = 32 * 1024 * 1024;
const DISCOVERY_PORT: u16 = 45878;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub enabled: bool,
    pub name: String,
    pub port: u16,
    pub sync_on_startup: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: false,
            name: std::env::var("COMPUTERNAME")
                .or_else(|_| std::env::var("HOSTNAME"))
                .unwrap_or("My computer".into()),
            port: 45877,
            sync_on_startup: true,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Peer {
    pub id: String,
    pub name: String,
    pub address: String,
    pub public_key: String,
    pub last_sync: Option<i64>,
    pub error: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub introduced_by: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pending {
    pub id: String,
    pub name: String,
    pub address: String,
    pub public_key: String,
    pub expires: i64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub device_id: String,
    pub config: Config,
    pub addresses: Vec<String>,
    pub peers: Vec<Peer>,
    pub pending: Vec<Pending>,
    pub running: bool,
    pub message: String,
    pub recovery: crate::recovery::Status,
}
#[derive(Clone, Serialize, Deserialize)]
struct Identity {
    private: Vec<u8>,
    public: Vec<u8>,
}
#[derive(Clone, Serialize, Deserialize)]
struct Invitation {
    version: u8,
    device: String,
    key: String,
    address: String,
    secret: String,
    expires: i64,
}
#[derive(Serialize, Deserialize)]
struct Hello {
    version: u8,
    operation: String,
    device: String,
    name: String,
    port: u16,
    secret: String,
    #[serde(default, rename = "groupOnly")]
    group_only: bool,
}
// Keep Store's event inventory and archive representation unchanged. Older
// protocol-1 peers ignore members; missing metadata is accepted on receipt.
#[derive(Clone, Serialize, Deserialize)]
struct Snapshot {
    #[serde(flatten)]
    inventory: Inventory,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    members: Option<Vec<Member>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recoveries: Option<Vec<crate::recovery::Offer>>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairResult {
    pub paired: bool,
    pub id: String,
    pub name: String,
}
#[derive(Default, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncResult {
    pub received: usize,
    pub sent: usize,
}
#[derive(Serialize, Deserialize)]
struct Header {
    revision: Revision,
    block: Option<Block>,
    payloads: Vec<(String, String, usize)>,
}
#[derive(Serialize, Deserialize)]
struct Answer<T> {
    value: Option<T>,
    error: String,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Discovered {
    pub id: String,
    pub name: String,
    pub address: String,
}
pub struct Lan {
    pub store: Arc<Store>,
    identity: Identity,
    runtime: Mutex<Option<(Arc<AtomicBool>, u16)>>,
    invitation: Mutex<Option<Invitation>>,
    pending: Mutex<HashMap<String, Pending>>,
    operation: Mutex<()>,
    configuration: Mutex<()>,
    group: Mutex<()>,
    message: Mutex<String>,
    notify: Arc<dyn Fn() + Send + Sync>,
    automatic: bool,
    live_jobs: Arc<AtomicUsize>,
}
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn unhex(s: &str) -> Result<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return Err("Invalid pairing code.".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(err))
        .collect()
}
fn addresses(port: u16) -> Vec<String> {
    let mut result = vec![format!("127.0.0.1:{port}")];
    for target in ["192.168.0.1:9", "10.0.0.1:9", "172.16.0.1:9"] {
        if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
            if socket.connect(target).is_ok() {
                if let Ok(address) = socket.local_addr() {
                    let address = format!("{}:{port}", address.ip());
                    if !result.contains(&address) {
                        result.push(address);
                    }
                }
            }
        }
    }
    result
}
pub(crate) fn address(s: &str) -> Result<SocketAddr> {
    let a: SocketAddr = s
        .trim()
        .parse()
        .map_err(|_| "Enter an IP address and port, for example 192.168.1.20:45877.")?;
    let allowed = match a.ip() {
        IpAddr::V4(ip) => {
            // Tailscale and other overlay VPNs use RFC 6598 shared address
            // space (100.64.0.0/10), which is not classified as private IPv4.
            let [first, second, _, _] = ip.octets();
            ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || (first == 100 && (64..=127).contains(&second))
        }
        IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
    };
    if !allowed || a.port() == 0 {
        return Err("Use a private LAN, link-local, loopback, or shared VPN (100.64.0.0/10) IP with a nonzero port.".into());
    }
    Ok(a)
}
impl Lan {
    pub fn new(store: Arc<Store>, notify: impl Fn() + Send + Sync + 'static) -> Result<Arc<Self>> {
        Self::create(store, notify, true)
    }
    fn create(
        store: Arc<Store>,
        notify: impl Fn() + Send + Sync + 'static,
        automatic: bool,
    ) -> Result<Arc<Self>> {
        let identity = match store.lan_get::<Identity>("identity")? {
            Some(v) if v.private.len() == 32 && v.public.len() == 32 => v,
            Some(_) => return Err("LAN device identity is damaged.".into()),
            None => {
                let key = snow::Builder::new(PATTERN.parse().map_err(err)?)
                    .generate_keypair()
                    .map_err(err)?;
                let v = Identity {
                    private: key.private,
                    public: key.public,
                };
                store.lan_set("identity", &v)?;
                v
            }
        };
        Ok(Arc::new(Self {
            store,
            identity,
            runtime: Mutex::new(None),
            invitation: Mutex::new(None),
            pending: Mutex::new(HashMap::new()),
            operation: Mutex::new(()),
            configuration: Mutex::new(()),
            group: Mutex::new(()),
            message: Mutex::new(String::new()),
            notify: Arc::new(notify),
            automatic,
            live_jobs: Arc::new(AtomicUsize::new(0)),
        }))
    }
    pub fn config(&self) -> Result<Config> {
        Ok(self.store.lan_get("config")?.unwrap_or_default())
    }
    pub fn report_error(&self, error: String) {
        if let Ok(mut message) = self.message.lock() {
            *message = error;
        }
        (self.notify)();
    }
    pub fn peers(&self) -> Result<Vec<Peer>> {
        Ok(self.store.lan_get("peers")?.unwrap_or_default())
    }
    fn enabled(&self) -> Result<()> {
        if !self.config()?.enabled {
            return Err("LAN sharing is disabled.".into());
        }
        Ok(())
    }
    fn authorized(&self, id: &str, key: &str) -> Result<Peer> {
        self.enabled()?;
        let blocked: Vec<String> = self.store.lan_get("blocked")?.unwrap_or_default();
        if blocked.iter().any(|blocked| blocked == id) {
            return Err("This device is not approved: it was removed on this computer. Pair it again explicitly.".into());
        }
        self.peers()?
            .into_iter()
            .find(|p| p.id == id && p.public_key == key)
            .ok_or("This device is not approved. Pair it first.".into())
    }
    fn save_peer(&self, peer: Peer) -> Result<()> {
        let _group = self.group.lock().map_err(err)?;
        let mut peers = self.peers()?;
        let changed = peers.iter().find(|p| p.id == peer.id).is_none_or(|old| {
            old.name != peer.name
                || old.address != peer.address
                || old.public_key != peer.public_key
        });
        peers.retain(|p| p.id != peer.id);
        peers.push(peer.clone());
        if peers.len() >= group::MAX_MEMBERS {
            return Err("Paired group exceeds 1,024 computers.".into());
        }
        let mut blocked: Vec<String> = self.store.lan_get("blocked")?.unwrap_or_default();
        blocked.retain(|id| id != &peer.id);
        self.store.lan_set("blocked", &blocked)?;
        self.store.lan_set("peers", &peers)?;
        // Explicitly re-pairing an original identity supersedes a previously
        // approved replacement route for that same origin.
        if crate::recovery::route(&self.store, &peer.id)?.is_some() {
            crate::recovery::remove_route(&self.store, &peer.id)?;
        }
        if changed {
            self.store.changes.group_changed();
        }
        Ok(())
    }
    fn refresh_peer(&self, peer: Peer) -> Result<()> {
        let _group = self.group.lock().map_err(err)?;
        let mut changed = false;
        self.store.lan_update("peers", |peers: &mut Vec<Peer>| {
            let old = peers
                .iter_mut()
                .find(|p| p.id == peer.id && p.public_key == peer.public_key)
                .ok_or("Device approval was removed.")?;
            changed = old.name != peer.name || old.address != peer.address;
            *old = peer;
            Ok(())
        })?;
        if changed {
            self.store.changes.group_changed();
        }
        Ok(())
    }
    fn snapshot(&self, group_only: bool) -> Result<Snapshot> {
        let _group = self.group.lock().map_err(err)?;
        let config = self.config()?;
        let mut members: Vec<Member> = self.peers()?.iter().map(Member::from).collect();
        members.push(Member {
            id: self.store.device.clone(),
            name: config.name,
            address: addresses(config.port)
                .into_iter()
                .find(|a| !a.starts_with("127.") && address(a).is_ok())
                .unwrap_or(format!("127.0.0.1:{}", config.port)),
            public_key: hex(&self.identity.public),
        });
        members.sort_by(|a, b| a.id.cmp(&b.id));
        if members.len() > group::MAX_MEMBERS {
            return Err("Paired group exceeds 1,024 computers.".into());
        }
        Ok(Snapshot {
            inventory: if group_only {
                Inventory {
                    items: vec![],
                    hashes: vec![],
                }
            } else {
                self.store.sync_snapshot()?
            },
            members: Some(members),
            recoveries: Some(crate::recovery::offers(&self.store)?),
        })
    }
    fn validate_members(&self, source: &Peer, members: Option<&[Member]>) -> Result<()> {
        if let Some(members) = members {
            group::validate(
                members,
                (&source.id, &source.public_key),
                (&self.store.device, &hex(&self.identity.public)),
                &self.peers()?,
            )?;
        }
        Ok(())
    }
    fn receive_members(&self, source: &Peer, members: Option<&[Member]>) -> Result<()> {
        let Some(members) = members else {
            return Ok(());
        };
        let _group = self.group.lock().map_err(err)?;
        // Recheck the direct source and local removals immediately before the
        // commit, including after an interrupted/in-flight history exchange.
        self.authorized(&source.id, &source.public_key)?;
        let mut peers = self.peers()?;
        let blocked: Vec<String> = self.store.lan_get("blocked")?.unwrap_or_default();
        group::validate(
            members,
            (&source.id, &source.public_key),
            (&self.store.device, &hex(&self.identity.public)),
            &peers,
        )?;
        if group::merge(
            &mut peers,
            members,
            &source.id,
            &self.store.device,
            &blocked,
        )? {
            self.store.lan_set("peers", &peers)?;
            self.store.changes.group_changed();
        }
        Ok(())
    }
    pub fn status(&self) -> Result<Status> {
        let config = self.config()?;
        let mut pending = self.pending.lock().map_err(err)?;
        pending.retain(|_, p| p.expires > now());
        Ok(Status {
            device_id: self.store.device.clone(),
            addresses: addresses(config.port),
            config,
            peers: self.peers()?,
            pending: pending.values().cloned().collect(),
            running: self.runtime.lock().map_err(err)?.is_some(),
            message: self.message.lock().map_err(err)?.clone(),
            recovery: crate::recovery::status(&self.store)?,
        })
    }
    fn receive_recoveries(
        &self,
        source: &Peer,
        offers: Option<&[crate::recovery::Offer]>,
    ) -> Result<()> {
        let _group = self.group.lock().map_err(err)?;
        self.authorized(&source.id, &source.public_key)?;
        crate::recovery::receive(&self.store, source, offers)
    }
    pub fn approve_recovery(
        &self,
        source: &str,
        key: &str,
        origin: &str,
        version: &str,
    ) -> Result<()> {
        let _group = self.group.lock().map_err(err)?;
        self.authorized(source, key)?;
        crate::recovery::approve(&self.store, source, key, origin, version)?;
        (self.notify)();
        Ok(())
    }
    pub fn recover_files(
        &self,
        origin: &str,
        selected: &[String],
        fingerprint: &str,
        offset: usize,
    ) -> Result<crate::recovery::Offer> {
        let _group = self.group.lock().map_err(err)?;
        let offer =
            crate::recovery::recover_files(&self.store, origin, selected, fingerprint, offset)?;
        (self.notify)();
        Ok(offer)
    }
    pub fn configure(self: &Arc<Self>, config: Config) -> Result<()> {
        let _configuration = self.configuration.lock().map_err(err)?;
        if config.port == 0
            || config.port == DISCOVERY_PORT
            || config.name.trim().is_empty()
            || config.name.len() > 128
        {
            return Err(
                "Choose a device name and an available port (1–65535, except 45878).".into(),
            );
        }
        // Bind before persisting, leaving the old listener usable on failure.
        let old = self.config()?;
        let listener = if config.enabled
            && (!old.enabled
                || old.port != config.port
                || self.runtime.lock().map_err(err)?.is_none())
        {
            Some(
                TcpListener::bind(("0.0.0.0", config.port))
                    .map_err(|e| format!("LAN port could not be opened: {e}"))?,
            )
        } else {
            None
        };
        self.store.lan_set("config", &config)?;
        if !config.enabled || listener.is_some() {
            self.stop()?;
        }
        if let Some(listener) = listener {
            self.start_listener(listener, true)?;
        }
        if old.name != config.name || old.port != config.port {
            self.store.changes.group_changed();
        }
        self.message.lock().map_err(err)?.clear();
        (self.notify)();
        Ok(())
    }
    pub fn start(self: &Arc<Self>) -> Result<()> {
        let _configuration = self.configuration.lock().map_err(err)?;
        let config = self.config()?;
        if config.enabled {
            let listener = TcpListener::bind(("0.0.0.0", config.port))
                .map_err(|e| format!("LAN port could not be opened: {e}"))?;
            self.start_listener(listener, config.sync_on_startup)?;
            if config.sync_on_startup && !self.automatic {
                let lan = self.clone();
                thread::spawn(move || {
                    for peer in lan.peers().unwrap_or_default() {
                        let _ = lan.sync_peer(&peer.id);
                    }
                });
            }
        }
        Ok(())
    }
    fn stop(&self) -> Result<()> {
        if let Some((alive, port)) = self.runtime.lock().map_err(err)?.take() {
            alive.store(false, Ordering::SeqCst);
            let _ = TcpStream::connect(("127.0.0.1", port));
        }
        *self.invitation.lock().map_err(err)? = None;
        self.pending.lock().map_err(err)?.clear();
        self.store.changes.wake();
        Ok(())
    }
    fn start_listener(self: &Arc<Self>, listener: TcpListener, startup: bool) -> Result<()> {
        let port = listener.local_addr().map_err(err)?.port();
        let alive = Arc::new(AtomicBool::new(true));
        *self.runtime.lock().map_err(err)? = Some((alive.clone(), port));
        if self.automatic {
            crate::live_sync::start(
                Arc::downgrade(self),
                self.store.changes.clone(),
                alive.clone(),
                self.live_jobs.clone(),
                startup,
            );
        }
        let discovery_alive = alive.clone();
        let lan = self.clone();
        let active = Arc::new(AtomicUsize::new(0));
        thread::spawn(move || {
            while alive.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, remote)) if alive.load(Ordering::SeqCst) => {
                        if active.fetch_add(1, Ordering::SeqCst) >= 4 {
                            active.fetch_sub(1, Ordering::SeqCst);
                            continue;
                        }
                        let lan = lan.clone();
                        let active = active.clone();
                        thread::spawn(move || {
                            let _ = lan.serve(stream, remote);
                            active.fetch_sub(1, Ordering::SeqCst);
                        });
                    }
                    _ => break,
                }
            }
        });
        // Discovery is a convenience only. It never establishes identity or authorization.
        let lan = self.clone();
        let alive = discovery_alive;
        if let Ok(socket) = UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT)) {
            socket
                .set_read_timeout(Some(Duration::from_millis(500)))
                .map_err(err)?;
            thread::spawn(move || {
                let mut bytes = [0; 1024];
                while alive.load(Ordering::SeqCst) {
                    if let Ok((n, remote)) = socket.recv_from(&mut bytes) {
                        if &bytes[..n] == b"superclipboard-discover-1" {
                            if let Ok(config) = lan.config() {
                                if config.enabled {
                                    let found = Discovered {
                                        id: lan.store.device.clone(),
                                        name: config.name,
                                        address: port.to_string(),
                                    };
                                    if let Ok(bytes) = serde_json::to_vec(&found) {
                                        let _ = socket.send_to(&bytes, remote);
                                    }
                                }
                            }
                        }
                    }
                }
            });
        }
        Ok(())
    }
    pub fn discover(&self) -> Result<Vec<Discovered>> {
        self.enabled()?;
        let socket = UdpSocket::bind("0.0.0.0:0").map_err(err)?;
        socket.set_broadcast(true).map_err(err)?;
        socket
            .set_read_timeout(Some(Duration::from_millis(200)))
            .map_err(err)?;
        socket
            .send_to(
                b"superclipboard-discover-1",
                ("255.255.255.255", DISCOVERY_PORT),
            )
            .map_err(err)?;
        let _ = socket.send_to(b"superclipboard-discover-1", ("127.0.0.1", DISCOVERY_PORT));
        let until = std::time::Instant::now() + Duration::from_millis(900);
        let mut found = HashMap::new();
        let mut bytes = [0; 1024];
        while std::time::Instant::now() < until {
            if let Ok((n, remote)) = socket.recv_from(&mut bytes) {
                if let Ok(mut peer) = serde_json::from_slice::<Discovered>(&bytes[..n]) {
                    if peer.id != self.store.device
                        && peer.id.len() <= 128
                        && peer.name.len() <= 128
                    {
                        if let Ok(port) = peer.address.parse::<u16>() {
                            peer.address = SocketAddr::new(remote.ip(), port).to_string();
                            found.insert(peer.id.clone(), peer);
                        }
                    }
                }
            }
        }
        Ok(found.into_values().collect())
    }
    pub fn invite(&self, endpoint: &str) -> Result<String> {
        self.enabled()?;
        let endpoint = address(endpoint)?;
        if endpoint.port() != self.config()?.port {
            return Err("Pairing address must use this device's LAN port.".into());
        }
        let secret = snow::Builder::new(PATTERN.parse().map_err(err)?)
            .generate_keypair()
            .map_err(err)?
            .private;
        let invitation = Invitation {
            version: 1,
            device: self.store.device.clone(),
            key: hex(&self.identity.public),
            address: endpoint.to_string(),
            secret: hex(&secret),
            expires: now() + 300_000,
        };
        let code = format!(
            "scpair1:{}",
            hex(&serde_json::to_vec(&invitation).map_err(err)?)
        );
        *self.invitation.lock().map_err(err)? = Some(invitation);
        Ok(code)
    }
    pub fn pair(&self, code: &str, endpoint: &str) -> Result<PairResult> {
        self.enabled()?;
        if code.len() > 4096 {
            return Err("Invalid pairing code.".into());
        }
        let invitation: Invitation = serde_json::from_slice(&unhex(
            code.trim()
                .strip_prefix("scpair1:")
                .ok_or("Paste the pairing code from the other device.")?,
        )?)
        .map_err(err)?;
        if invitation.version != 1
            || invitation.expires < now()
            || invitation.device == self.store.device
            || unhex(&invitation.key)?.len() != 32
        {
            return Err("Pairing code has expired or is invalid. Generate a new code.".into());
        }
        let endpoint = address(if endpoint.trim().is_empty() {
            &invitation.address
        } else {
            endpoint
        })?;
        let mut channel = Channel::connect(endpoint, &self.identity, Some(&invitation.key))?;
        channel.send_json(&self.hello("pair", invitation.secret))?;
        let result: PairResult = channel.answer()?;
        if result.id != invitation.device {
            return Err("Device identity does not match the pairing code.".into());
        }
        if result.paired {
            self.save_peer(Peer {
                id: result.id.clone(),
                name: result.name.clone(),
                public_key: invitation.key,
                address: endpoint.to_string(),
                last_sync: None,
                error: String::new(),
                introduced_by: None,
            })?;
            (self.notify)();
        }
        Ok(result)
    }
    pub fn approve(&self, id: &str, key: &str) -> Result<()> {
        self.enabled()?;
        let peer = self
            .pending
            .lock()
            .map_err(err)?
            .remove(id)
            .ok_or("Pairing request has expired.")?;
        if peer.expires <= now() || peer.public_key != key {
            return Err("Pairing request changed. Verify the device again.".into());
        }
        self.save_peer(Peer {
            id: peer.id,
            name: peer.name,
            address: peer.address,
            public_key: peer.public_key,
            last_sync: None,
            error: String::new(),
            introduced_by: None,
        })?;
        *self.invitation.lock().map_err(err)? = None;
        (self.notify)();
        Ok(())
    }
    pub fn reject(&self, id: &str) -> Result<()> {
        self.pending.lock().map_err(err)?.remove(id);
        *self.invitation.lock().map_err(err)? = None;
        (self.notify)();
        Ok(())
    }
    pub fn forget(&self, id: &str) -> Result<()> {
        if id.is_empty() || id.len() > 128 || id == self.store.device {
            return Err("Choose a paired computer to remove.".into());
        }
        let _group = self.group.lock().map_err(err)?;
        crate::recovery::forget(&self.store, id)?;
        let mut blocked: Vec<String> = self.store.lan_get("blocked")?.unwrap_or_default();
        if !blocked.iter().any(|blocked| blocked == id) {
            blocked.push(id.into());
            self.store.lan_set("blocked", &blocked)?;
        }
        let mut changed = false;
        self.store.lan_update("peers", |peers: &mut Vec<Peer>| {
            changed = peers.iter().any(|p| p.id == id);
            peers.retain(|p| p.id != id);
            Ok(())
        })?;
        if changed {
            self.store.changes.group_changed();
        }
        (self.notify)();
        Ok(())
    }
    pub fn set_address(&self, id: &str, endpoint: &str) -> Result<()> {
        let endpoint = address(endpoint)?;
        let _group = self.group.lock().map_err(err)?;
        let mut changed = false;
        self.store.lan_update("peers", |peers: &mut Vec<Peer>| {
            let peer = peers
                .iter_mut()
                .find(|p| p.id == id)
                .ok_or("Device is not paired.")?;
            changed = peer.address != endpoint.to_string();
            peer.address = endpoint.to_string();
            Ok(())
        })?;
        if changed {
            self.store.changes.group_changed();
        }
        (self.notify)();
        Ok(())
    }
    fn hello(&self, operation: &str, secret: String) -> Hello {
        let config = self.config().unwrap_or_default();
        Hello {
            version: 1,
            operation: operation.into(),
            device: self.store.device.clone(),
            name: config.name,
            port: config.port,
            secret,
            group_only: false,
        }
    }
    fn serve(&self, stream: TcpStream, remote: SocketAddr) -> Result<()> {
        address(&remote.to_string())?;
        self.enabled()?;
        let mut channel = Channel::accept(stream, &self.identity)?;
        let result = self.handle(&mut channel, remote);
        if let Err(error) = &result {
            let _ = channel.send_json(&Answer::<()> {
                value: None,
                error: error.clone(),
            });
        }
        result
    }
    fn handle(&self, channel: &mut Channel, remote: SocketAddr) -> Result<()> {
        let hello: Hello = channel.read_json()?;
        if hello.version != 1
            || hello.device.is_empty()
            || hello.device.len() > 128
            || hello.device == self.store.device
            || hello.name.is_empty()
            || hello.name.len() > 128
            || hello.port == 0
        {
            return Err("Incompatible peer protocol or identity.".into());
        }
        if hello.operation == "pair" {
            let paired = self.authorized(&hello.device, &channel.key).is_ok();
            if !paired {
                let invitation = self.invitation.lock().map_err(err)?;
                if invitation
                    .as_ref()
                    .is_none_or(|i| i.expires <= now() || i.secret != hello.secret)
                {
                    return Err("Pairing code expired or was already used.".into());
                }
                let mut pending = self.pending.lock().map_err(err)?;
                if pending.len() >= 8 {
                    return Err("Too many pairing requests.".into());
                }
                if pending
                    .values()
                    .any(|p| p.id == hello.device && p.public_key != channel.key)
                {
                    return Err("Conflicting device identity.".into());
                }
                pending.insert(
                    hello.device.clone(),
                    Pending {
                        id: hello.device.clone(),
                        name: hello.name.clone(),
                        address: SocketAddr::new(remote.ip(), hello.port).to_string(),
                        public_key: channel.key.clone(),
                        expires: invitation.as_ref().unwrap().expires,
                    },
                );
            }
            channel.send_json(&Answer {
                value: Some(PairResult {
                    paired,
                    id: self.store.device.clone(),
                    name: self.config()?.name,
                }),
                error: String::new(),
            })?;
            (self.notify)();
            return Ok(());
        }
        let mut peer = self.authorized(&hello.device, &channel.key)?;
        peer.address = SocketAddr::new(remote.ip(), hello.port).to_string();
        peer.name = hello.name;
        channel.authorization = Some((self.store.clone(), peer.id.clone(), channel.key.clone()));
        if hello.operation != "sync" && hello.operation != "files" {
            return Err("Unsupported LAN operation.".into());
        }
        let _operation = self
            .operation
            .try_lock()
            .map_err(|_| crate::live_sync::BUSY)?;
        if hello.operation == "files" {
            return transfer::serve(&self.store, channel);
        }
        let group_only = hello.group_only;
        let local = self.snapshot(group_only)?;
        channel.send_json(&Answer {
            value: Some(local.clone()),
            error: String::new(),
        })?;
        let Snapshot {
            inventory: remote,
            members,
            recoveries,
        } = channel.read_json()?;
        sync::validate_snapshot(&remote)?;
        self.validate_members(&peer, members.as_deref())?;
        let mut known: HashSet<String> = remote.hashes.into_iter().collect();
        let wanted = if group_only {
            vec![]
        } else {
            sync::wanted(&local.inventory.items, &remote.items)
        };
        channel.send_json(&wanted)?;
        let requests: Vec<String> = channel.read_json()?;
        if !valid_requests(&requests, &local.inventory.items) {
            return Err("Invalid sync request.".into());
        }
        for id in requests {
            self.authorized(&peer.id, &channel.key)?;
            channel.send_bundle(&self.store.sync_bundle(&id)?, &mut known)?;
        }
        let mut received = 0;
        for id in &wanted {
            let bundle = channel.read_bundle()?;
            if &bundle.revision.id != id {
                return Err("Unexpected shared clip.".into());
            }
            self.authorized(&peer.id, &channel.key)?;
            received += usize::from(self.store.sync_receive(bundle)?);
        }
        peer.last_sync = Some(now());
        peer.error.clear();
        if let Some(member) = members
            .as_ref()
            .and_then(|members| members.iter().find(|m| m.id == peer.id))
        {
            peer.name = member.name.clone();
        }
        self.receive_members(&peer, members.as_deref())?;
        self.receive_recoveries(&peer, recoveries.as_deref())?;
        self.refresh_peer(peer)?;
        channel.send_json(&Answer {
            value: Some(received),
            error: String::new(),
        })?;
        (self.notify)();
        Ok(())
    }
    pub fn sync_peer(&self, id: &str) -> Result<SyncResult> {
        self.sync_peer_inner(id, None, false)
    }
    pub(crate) fn sync_peer_live(&self, id: &str, alive: Arc<AtomicBool>) -> Result<SyncResult> {
        self.sync_peer_inner(id, Some(alive), false)
    }
    pub(crate) fn sync_peer_groups_live(
        &self,
        id: &str,
        alive: Arc<AtomicBool>,
    ) -> Result<SyncResult> {
        self.sync_peer_inner(id, Some(alive), true)
    }
    fn sync_peer_inner(
        &self,
        id: &str,
        alive: Option<Arc<AtomicBool>>,
        group_only: bool,
    ) -> Result<SyncResult> {
        self.enabled()?;
        let mut peer = self
            .peers()?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or("Device is not paired.")?;
        let result = (|| {
            let mut channel = Channel::connect(
                address(&peer.address)?,
                &self.identity,
                Some(&peer.public_key),
            )?;
            channel.alive = alive.clone();
            // Offline connects and handshakes must not hold the shared history/
            // file-operation lock and delay another reachable peer or a Copy.
            let _operation = self
                .operation
                .try_lock()
                .map_err(|_| crate::live_sync::BUSY)?;
            self.authorized(&peer.id, &peer.public_key)?;
            channel.authorization =
                Some((self.store.clone(), peer.id.clone(), channel.key.clone()));
            let mut hello = self.hello("sync", String::new());
            hello.group_only = group_only;
            channel.send_json(&hello)?;
            let Snapshot {
                inventory: remote,
                members,
                recoveries,
            } = channel.answer()?;
            sync::validate_snapshot(&remote)?;
            self.validate_members(&peer, members.as_deref())?;
            let mut known: HashSet<String> = remote.hashes.into_iter().collect();
            let local = self.snapshot(group_only)?;
            channel.send_json(&local)?;
            let requests: Vec<String> = channel.read_json()?;
            if !valid_requests(&requests, &local.inventory.items) {
                return Err("Invalid peer sync request.".into());
            }
            let wanted = if group_only {
                vec![]
            } else {
                sync::wanted(&local.inventory.items, &remote.items)
            };
            channel.send_json(&wanted)?;
            let mut received = 0;
            for id in &wanted {
                let bundle = channel.read_bundle()?;
                if &bundle.revision.id != id {
                    return Err("Unexpected shared clip.".into());
                }
                self.authorized(&peer.id, &channel.key)?;
                received += usize::from(self.store.sync_receive(bundle)?);
            }
            for id in &requests {
                self.authorized(&peer.id, &channel.key)?;
                channel.send_bundle(&self.store.sync_bundle(id)?, &mut known)?;
            }
            let sent: usize = channel.answer()?;
            if let Some(member) = members
                .as_ref()
                .and_then(|members| members.iter().find(|m| m.id == peer.id))
            {
                peer.name = member.name.clone();
            }
            self.receive_members(&peer, members.as_deref())?;
            self.receive_recoveries(&peer, recoveries.as_deref())?;
            Ok(SyncResult { received, sent })
        })();
        if alive
            .as_ref()
            .is_some_and(|alive| !alive.load(Ordering::SeqCst))
        {
            return result;
        }
        match &result {
            Ok(_) => {
                peer.last_sync = Some(now());
                peer.error.clear();
            }
            Err(error) if error == crate::live_sync::BUSY => return result,
            Err(error) => peer.error = format!("Sync failed: {error}"),
        }
        // Do not recreate a peer removed while this connection was in flight.
        if self.authorized(&peer.id, &peer.public_key).is_ok() {
            let _group = self.group.lock().map_err(err)?;
            self.store.lan_update("peers", |peers: &mut Vec<Peer>| {
                if let Some(current) = peers
                    .iter_mut()
                    .find(|p| p.id == peer.id && p.public_key == peer.public_key)
                {
                    // An old failed connection must not undo an address correction.
                    if current.address == peer.address {
                        current.error = peer.error.clone();
                    }
                    if result.is_ok() {
                        current.last_sync = peer.last_sync;
                        current.name = peer.name.clone();
                    }
                }
                Ok(())
            })?;
        }
        (self.notify)();
        result
    }
    pub(crate) fn with_files<T>(
        &self,
        block: &Block,
        control: &Control,
        action: impl FnOnce(&mut Channel) -> Result<T>,
    ) -> Result<T> {
        control.check()?;
        self.enabled()?;
        let _operation = self
            .operation
            .try_lock()
            .map_err(|_| "Another sync or transfer is running. Try again shortly.")?;
        let recovery = crate::recovery::route(&self.store, &block.origin_device)?;
        let source = recovery
            .as_ref()
            .map(|r| r.source.as_str())
            .unwrap_or(&block.origin_device);
        let peer = self
            .peers()?
            .into_iter()
            .find(|p| p.id == source && recovery.as_ref().is_none_or(|r| r.key == p.public_key))
            .ok_or(
                "The original source device is not paired. Pair it and sync before downloading.",
            )?;
        let mut channel = Channel::connect_cancellable(
            address(&peer.address)?,
            &self.identity,
            Some(&peer.public_key),
            control,
        )?;
        channel.control = Some(control.clone());
        channel.authorization = Some((self.store.clone(), peer.id, channel.key.clone()));
        channel.recovery = recovery;
        channel.send_json(&self.hello("files", String::new()))?;
        action(&mut channel)
    }
}

pub(crate) struct Channel {
    stream: TcpStream,
    transport: snow::TransportState,
    key: String,
    authorization: Option<(Arc<Store>, String, String)>,
    recovery: Option<crate::recovery::Route>,
    pub(crate) sharing: Option<String>,
    pub(crate) file_source: bool,
    control: Option<Control>,
    alive: Option<Arc<AtomicBool>>,
}
fn valid_requests(requests: &[String], items: &[Revision]) -> bool {
    let available: HashSet<_> = items.iter().map(|r| &r.id).collect();
    let distinct: HashSet<_> = requests.iter().collect();
    requests.len() <= items.len()
        && distinct.len() == requests.len()
        && requests.iter().all(|id| available.contains(id))
}
fn write_frame(stream: &mut TcpStream, bytes: &[u8]) -> Result<()> {
    if bytes.len() > 65535 {
        return Err("LAN frame too large.".into());
    }
    stream
        .write_all(&(bytes.len() as u16).to_be_bytes())
        .map_err(err)?;
    stream.write_all(bytes).map_err(err)
}
fn read_frame(stream: &mut TcpStream) -> Result<Vec<u8>> {
    let mut length = [0; 2];
    stream.read_exact(&mut length).map_err(err)?;
    let mut bytes = vec![0; u16::from_be_bytes(length) as usize];
    stream.read_exact(&mut bytes).map_err(err)?;
    Ok(bytes)
}
impl Channel {
    fn connect(endpoint: SocketAddr, identity: &Identity, expected: Option<&str>) -> Result<Self> {
        let stream = TcpStream::connect_timeout(&endpoint, Duration::from_secs(5))
            .map_err(|e| format!("Source offline or blocked by firewall: {e}"))?;
        Self::handshake(stream, identity, true, expected)
    }
    fn connect_cancellable(
        endpoint: SocketAddr,
        identity: &Identity,
        expected: Option<&str>,
        control: &Control,
    ) -> Result<Self> {
        control.check()?;
        let stream = TcpStream::connect_timeout(&endpoint, Duration::from_secs(5))
            .map_err(|e| format!("Source offline or blocked by firewall: {e}"))?;
        control.socket(&stream)?; // Cancellation can interrupt the Noise handshake too.
        control.check()?;
        Self::handshake(stream, identity, true, expected)
    }
    fn accept(stream: TcpStream, identity: &Identity) -> Result<Self> {
        Self::handshake(stream, identity, false, None)
    }
    fn handshake(
        mut stream: TcpStream,
        identity: &Identity,
        initiator: bool,
        expected: Option<&str>,
    ) -> Result<Self> {
        stream
            .set_read_timeout(Some(Duration::from_secs(15)))
            .map_err(err)?;
        stream
            .set_write_timeout(Some(Duration::from_secs(15)))
            .map_err(err)?;
        stream.set_nodelay(true).map_err(err)?;
        let builder = snow::Builder::new(PATTERN.parse().map_err(err)?)
            .local_private_key(&identity.private)
            .prologue(PROLOGUE);
        let mut noise = if initiator {
            builder.build_initiator()
        } else {
            builder.build_responder()
        }
        .map_err(err)?;
        let mut buffer = vec![0; 65535];
        if initiator {
            let n = noise.write_message(&[], &mut buffer).map_err(err)?;
            write_frame(&mut stream, &buffer[..n])?;
        }
        let bytes = read_frame(&mut stream)?;
        noise.read_message(&bytes, &mut buffer).map_err(err)?;
        let n = noise.write_message(&[], &mut buffer).map_err(err)?;
        write_frame(&mut stream, &buffer[..n])?;
        if !initiator {
            let bytes = read_frame(&mut stream)?;
            noise.read_message(&bytes, &mut buffer).map_err(err)?;
        }
        let key = hex(noise
            .get_remote_static()
            .ok_or("Peer did not provide a device key.")?);
        if expected.is_some_and(|expected| expected != key) {
            return Err(
                "Device key changed. Remove and pair the device again after verifying it.".into(),
            );
        }
        Ok(Self {
            stream,
            transport: noise.into_transport_mode().map_err(err)?,
            key,
            authorization: None,
            recovery: None,
            sharing: None,
            file_source: false,
            control: None,
            alive: None,
        })
    }
    pub(crate) fn check(&self) -> Result<()> {
        if self
            .alive
            .as_ref()
            .is_some_and(|alive| !alive.load(Ordering::SeqCst))
        {
            return Err("LAN sharing stopped.".into());
        }
        if let Some(control) = &self.control {
            control.check()?;
        }
        if let Some((store, id, key)) = &self.authorization {
            let config: Config = store.lan_get("config")?.unwrap_or_default();
            let peers: Vec<Peer> = store.lan_get("peers")?.unwrap_or_default();
            let blocked: Vec<String> = store.lan_get("blocked")?.unwrap_or_default();
            if !config.enabled
                || blocked.contains(id)
                || !peers.iter().any(|p| &p.id == id && &p.public_key == key)
            {
                return Err("LAN sharing was disabled or device approval was removed.".into());
            }
            if let Some(route) = &self.recovery {
                if crate::recovery::route(store, &route.origin)?.is_none_or(|r| {
                    r.source != route.source || r.key != route.key || r.version != route.version
                }) {
                    return Err(
                        "Device recovery approval was removed. Review the replacement again."
                            .into(),
                    );
                }
            }
            if let Some(id) = &self.sharing {
                if !store.share_allowed(id)?
                    || (self.file_source && !store.owns_files(&store.block(id)?)?)
                {
                    return Err("Clip is no longer available for sharing.".into());
                }
            }
        }
        Ok(())
    }
    pub(crate) fn send(&mut self, bytes: &[u8]) -> Result<()> {
        self.check()?;
        let mut output = vec![0; bytes.len() + 16];
        let n = self
            .transport
            .write_message(bytes, &mut output)
            .map_err(err)?;
        write_frame(&mut self.stream, &output[..n])
    }
    pub(crate) fn read(&mut self) -> Result<Vec<u8>> {
        self.check()?;
        let bytes = read_frame(&mut self.stream)?;
        let mut output = vec![0; bytes.len()];
        let n = self
            .transport
            .read_message(&bytes, &mut output)
            .map_err(err)?;
        self.check()?;
        output.truncate(n);
        Ok(output)
    }
    fn send_bytes(&mut self, bytes: &[u8]) -> Result<()> {
        self.send(&(bytes.len() as u64).to_be_bytes())?;
        for chunk in bytes.chunks(60_000) {
            self.send(chunk)?;
        }
        Ok(())
    }
    fn read_bytes(&mut self, limit: usize) -> Result<Vec<u8>> {
        let length = self.read()?;
        let length: [u8; 8] = length
            .try_into()
            .map_err(|_| "Invalid LAN content length.")?;
        let length = u64::from_be_bytes(length);
        if length > limit as u64 {
            return Err("LAN content exceeds the size limit.".into());
        }
        let mut output = Vec::with_capacity(length as usize);
        while output.len() < length as usize {
            let bytes = self.read()?;
            if bytes.is_empty() || output.len() + bytes.len() > length as usize {
                return Err("Invalid LAN content framing.".into());
            }
            output.extend(bytes);
        }
        Ok(output)
    }
    pub(crate) fn send_json<T: Serialize>(&mut self, value: &T) -> Result<()> {
        let bytes = serde_json::to_vec(value).map_err(err)?;
        if bytes.len() > MAX_JSON {
            return Err("LAN metadata exceeds 32 MB.".into());
        }
        self.send_bytes(&bytes)
    }
    pub(crate) fn read_json<T: DeserializeOwned>(&mut self) -> Result<T> {
        serde_json::from_slice(&self.read_bytes(MAX_JSON)?).map_err(err)
    }
    pub(crate) fn answer<T: DeserializeOwned>(&mut self) -> Result<T> {
        let answer: Answer<T> = self.read_json()?;
        answer.value.ok_or(answer.error)
    }
    pub(crate) fn send_answer<T: Serialize>(&mut self, value: &T) -> Result<()> {
        self.send_json(&Answer {
            value: Some(value),
            error: String::new(),
        })
    }
    fn send_bundle(&mut self, bundle: &Bundle, known: &mut HashSet<String>) -> Result<()> {
        self.sharing = bundle.block.as_ref().map(|b| b.id.clone());
        let payloads: Vec<_> = bundle
            .payloads
            .iter()
            .filter(|p| !known.contains(&p.hash))
            .collect();
        self.send_json(&Header {
            revision: bundle.revision.clone(),
            block: bundle.block.clone(),
            payloads: payloads
                .iter()
                .map(|p| (p.hash.clone(), p.mime.clone(), p.bytes.len()))
                .collect(),
        })?;
        for p in payloads {
            self.send_bytes(&p.bytes)?;
            known.insert(p.hash.clone());
        }
        self.sharing = None;
        Ok(())
    }
    fn read_bundle(&mut self) -> Result<Bundle> {
        let header: Header = self.read_json()?;
        if header.payloads.len() > 4 {
            return Err("Too many clip representations.".into());
        }
        let mut payloads = vec![];
        for (hash, mime, length) in header.payloads {
            if length > crate::store::MAX_ITEM_BYTES {
                return Err("Shared payload exceeds 32 MB.".into());
            }
            let bytes = self.read_bytes(crate::store::MAX_ITEM_BYTES)?;
            if bytes.len() != length {
                return Err("Shared payload length mismatch.".into());
            }
            payloads.push(Payload { hash, mime, bytes });
        }
        Ok(Bundle {
            revision: header.revision,
            block: header.block,
            payloads,
        })
    }
}

#[cfg(test)]
#[path = "live_sync_tests.rs"]
mod live_tests;
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::models::{Capture, Query};
    #[test]
    fn address_accepts_tailscale_shared_range_and_rejects_public_hosts() {
        for endpoint in [
            "100.64.0.0:45877",
            "100.101.102.103:45877",
            "100.127.255.255:65535",
            "10.0.0.1:45877",
            "172.16.0.1:45877",
            "192.168.1.20:45877",
            "169.254.1.1:45877",
            "127.0.0.1:45877",
            "[::1]:45877",
            "[fd7a:115c:a1e0::1]:45877",
        ] {
            assert_eq!(address(endpoint).unwrap().to_string(), endpoint);
        }
        for endpoint in [
            "100.63.255.255:45877",
            "100.128.0.0:45877",
            "100.1.2.3:45877",
            "8.8.8.8:45877",
            "0.0.0.0:45877",
            "224.0.0.1:45877",
            "255.255.255.255:45877",
            "100.64.0.1:0",
            "[2606:4700:4700::1111]:45877",
            "device.tailnet.ts.net:45877",
        ] {
            assert!(
                address(endpoint).is_err(),
                "Unexpectedly accepted {endpoint}"
            );
        }
        // The same validator guards invitation creation, so prove a Tailscale
        // endpoint survives the pairing-code encoding without opening a socket.
        let dir = tempfile::tempdir().unwrap();
        let lan = Lan::new(
            Arc::new(Store::open(&dir.path().join("a.sqlite3")).unwrap()),
            || {},
        )
        .unwrap();
        lan.store
            .lan_set(
                "config",
                &Config {
                    enabled: true,
                    ..Config::default()
                },
            )
            .unwrap();
        let code = lan.invite("100.101.102.103:45877").unwrap();
        let invitation: Invitation =
            serde_json::from_slice(&unhex(code.strip_prefix("scpair1:").unwrap()).unwrap())
                .unwrap();
        assert_eq!(invitation.address, "100.101.102.103:45877");
    }
    pub(crate) fn fixture(dir: &std::path::Path, name: &str) -> Arc<Lan> {
        // Explicit/manual transport fixtures keep their deterministic assertions;
        // live-sync fixtures below use the production constructor.
        let lan = Lan::create(
            Arc::new(Store::open(&dir.join(format!("{name}.sqlite3"))).unwrap()),
            || {},
            false,
        )
        .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        lan.configure(Config {
            enabled: true,
            port,
            name: name.into(),
            sync_on_startup: false,
        })
        .unwrap();
        lan
    }
    pub(crate) fn pair(a: &Arc<Lan>, b: &Arc<Lan>) {
        let code = a
            .invite(&format!("127.0.0.1:{}", a.config().unwrap().port))
            .unwrap();
        assert!(!b.pair(&code, "").unwrap().paired);
        let pending = a.status().unwrap().pending.remove(0);
        assert_eq!(pending.id, b.store.device);
        a.approve(&pending.id, &pending.public_key).unwrap();
        assert!(b.pair(&code, "").unwrap().paired);
    }
    fn capture(store: &Store, text: &str) {
        store
            .capture(Capture {
                text: Some(text.into()),
                html: None,
                rtf: None,
                image: None,
                files: None,
                source_id: "test".into(),
                source_name: "Test".into(),
                attribution: "confirmed".into(),
                provenance: "manual".into(),
            })
            .unwrap();
    }
    #[test]
    fn real_encrypted_pairing_bidirectional_sync_revocation_and_key_change() {
        let dir = tempfile::tempdir().unwrap();
        let a = fixture(dir.path(), "a");
        let b = fixture(dir.path(), "b");
        capture(&a.store, &"中文 :: ".repeat(30_000));
        capture(&b.store, "from b");
        assert!(b.sync_peer(&a.store.device).is_err());
        pair(&a, &b);
        let result = b.sync_peer(&a.store.device).unwrap();
        assert_eq!(result.received, 1);
        assert_eq!(result.sent, 1);
        let second = b.sync_peer(&a.store.device).unwrap();
        assert_eq!(second.received + second.sent, 0);
        let page = a
            .store
            .query(&Query {
                text: "from b".into(),
                source: "".into(),
                kind: "".into(),
                pinned: false,
                limit: 50,
                offset: 0,
            })
            .unwrap();
        assert_eq!(page.total, 1);
        let mut peer = b.peers().unwrap().remove(0);
        let original = peer.public_key.clone();
        peer.public_key = "00".repeat(32);
        b.save_peer(peer.clone()).unwrap();
        assert!(b
            .sync_peer(&a.store.device)
            .unwrap_err()
            .contains("key changed"));
        peer.public_key = original;
        b.save_peer(peer).unwrap();
        a.forget(&b.store.device).unwrap();
        assert!(b
            .sync_peer(&a.store.device)
            .unwrap_err()
            .contains("not approved"));
        a.configure(Config {
            enabled: false,
            ..a.config().unwrap()
        })
        .unwrap();
        b.configure(Config {
            enabled: false,
            ..b.config().unwrap()
        })
        .unwrap();
        assert!(b
            .sync_peer(&a.store.device)
            .unwrap_err()
            .contains("disabled"));
    }
    #[test]
    fn expired_invitation_wrong_secret_and_port_failure_leave_history_intact() {
        let dir = tempfile::tempdir().unwrap();
        let a = fixture(dir.path(), "a");
        let b = fixture(dir.path(), "b");
        capture(&a.store, "private history");
        let code = a
            .invite(&format!("127.0.0.1:{}", a.config().unwrap().port))
            .unwrap();
        let mut invitation: Invitation =
            serde_json::from_slice(&unhex(code.strip_prefix("scpair1:").unwrap()).unwrap())
                .unwrap();
        invitation.secret = "00".repeat(32);
        let bad = format!("scpair1:{}", hex(&serde_json::to_vec(&invitation).unwrap()));
        assert!(b.pair(&bad, "").is_err());
        assert!(a.status().unwrap().pending.is_empty());
        invitation.expires = 1;
        let bad = format!("scpair1:{}", hex(&serde_json::to_vec(&invitation).unwrap()));
        assert!(b.pair(&bad, "").is_err());
        let blocked = TcpListener::bind("0.0.0.0:0").unwrap();
        let mut config = a.config().unwrap();
        config.port = blocked.local_addr().unwrap().port();
        assert!(a.configure(config).is_err());
        assert!(a.status().unwrap().running);
        assert_eq!(a.store.stats().unwrap().total, 1);
        a.stop().unwrap();
        b.stop().unwrap();
    }
    #[test]
    fn startup_sync_uses_persisted_keys_and_received_images_and_files_keep_their_origin() {
        let dir = tempfile::tempdir().unwrap();
        let a = fixture(dir.path(), "a");
        let b = fixture(dir.path(), "b");
        pair(&a, &b);
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(1, 1)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        a.store
            .capture(Capture {
                text: Some("image and files".into()),
                html: None,
                rtf: None,
                image: Some(png.into_inner()),
                files: Some(vec![crate::models::FileRef {
                    path: "D:\\source\\report.txt".into(),
                    name: "report.txt".into(),
                    directory: false,
                    size: Some(123),
                    modified: None,
                }]),
                source_id: "editor".into(),
                source_name: "Editor".into(),
                attribution: "confirmed".into(),
                provenance: "manual".into(),
            })
            .unwrap();
        b.store
            .lan_set(
                "config",
                &Config {
                    sync_on_startup: true,
                    ..b.config().unwrap()
                },
            )
            .unwrap();
        b.stop().unwrap();
        thread::sleep(Duration::from_millis(20));
        let restarted = Lan::new(b.store.clone(), || {}).unwrap();
        assert_eq!(restarted.identity.public, b.identity.public);
        restarted.start().unwrap();
        let until = std::time::Instant::now() + Duration::from_secs(4);
        while restarted.store.stats().unwrap().total == 0 && std::time::Instant::now() < until {
            thread::sleep(Duration::from_millis(20));
        }
        let page = restarted
            .store
            .query(&Query {
                text: "".into(),
                source: "".into(),
                kind: "".into(),
                pinned: false,
                limit: 50,
                offset: 0,
            })
            .unwrap();
        assert_eq!(page.total, 1);
        let block = &page.blocks[0];
        assert_eq!(block.origin_device, a.store.device);
        assert_eq!(block.files[0].path, "D:\\source\\report.txt");
        assert!(restarted
            .store
            .payload(block.image_hash.as_ref().unwrap())
            .is_ok());
        restarted.stop().unwrap();
        a.stop().unwrap();
    }
    #[test]
    fn transfer_frames_recheck_revocation_and_local_only_changes() {
        let dir = tempfile::tempdir().unwrap();
        let a = fixture(dir.path(), "a");
        let b = fixture(dir.path(), "b");
        pair(&a, &b);
        capture(&b.store, "becomes private");
        let peer = b.peers().unwrap().remove(0);
        let mut channel = Channel::connect(
            address(&peer.address).unwrap(),
            &b.identity,
            Some(&peer.public_key),
        )
        .unwrap();
        channel.authorization = Some((b.store.clone(), peer.id.clone(), peer.public_key.clone()));
        let item = b
            .store
            .query(&Query {
                text: "".into(),
                source: "".into(),
                kind: "".into(),
                pinned: false,
                limit: 50,
                offset: 0,
            })
            .unwrap()
            .blocks
            .remove(0);
        channel.sharing = Some(item.id.clone());
        assert!(channel.check().is_ok());
        b.store.update(&item.id, false, true).unwrap();
        assert!(channel.check().unwrap_err().contains("no longer available"));
        channel.sharing = None;
        b.forget(&peer.id).unwrap();
        assert!(channel
            .check()
            .unwrap_err()
            .contains("approval was removed"));
        drop(channel);
        a.stop().unwrap();
        b.stop().unwrap();
    }

    #[test]
    fn corrupt_file_checksum_and_streamed_source_error_never_publish_partial_files() {
        let dir = tempfile::tempdir().unwrap();
        let a = fixture(dir.path(), "a");
        let b = fixture(dir.path(), "b");
        pair(&a, &b);
        let source = dir.path().join("file.txt");
        std::fs::write(&source, b"correct").unwrap();
        a.store
            .capture(Capture {
                text: None,
                html: None,
                rtf: None,
                image: None,
                files: Some(vec![crate::models::FileRef {
                    path: source.to_string_lossy().into_owned(),
                    name: "file.txt".into(),
                    directory: false,
                    size: Some(7),
                    modified: None,
                }]),
                source_id: "test".into(),
                source_name: "Test".into(),
                attribution: "confirmed".into(),
                provenance: "manual".into(),
            })
            .unwrap();
        b.sync_peer(&a.store.device).unwrap();
        let block = b
            .store
            .query(&Query {
                text: "".into(),
                source: "".into(),
                kind: "".into(),
                pinned: false,
                limit: 50,
                offset: 0,
            })
            .unwrap()
            .blocks
            .remove(0);
        for source_error in [false, true] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            b.set_address(&a.store.device, &listener.local_addr().unwrap().to_string())
                .unwrap();
            let identity = a.identity.clone();
            let expected = block.clone();
            let server = thread::spawn(move || {
                let (stream, _) = listener.accept().unwrap();
                let mut channel = Channel::accept(stream, &identity).unwrap();
                let hello: Hello = channel.read_json().unwrap();
                assert_eq!(hello.operation, "files");
                let request: serde_json::Value = channel.read_json().unwrap();
                assert_eq!(request, serde_json::json!({"id": expected.id}));
                channel.send_answer(&serde_json::json!({ "version": 1, "id": expected.id, "origin": expected.origin_device, "roots": expected.files,
                    "entries": [{ "root": 0, "path": [], "directory": false, "size": 7, "modified": null }], "total": 7 })).unwrap();
                assert!(channel.read_json::<bool>().unwrap());
                channel.send(b"\0correct").unwrap();
                if source_error {
                    channel
                        .send(b"\x03Changed: source changed during transfer.")
                        .unwrap();
                } else {
                    let mut bad = vec![1];
                    bad.extend_from_slice("00".repeat(32).as_bytes());
                    channel.send(&bad).unwrap();
                }
            });
            let cache = dir.path().join(if source_error {
                "error-cache"
            } else {
                "corrupt-cache"
            });
            let transfers = crate::transfer::Transfers::new(
                b.store.clone(),
                Ok(b.clone()),
                cache.clone(),
                |_| {},
            );
            let result = transfers.copy(&block.id, &uuid::Uuid::new_v4().to_string(), |_| {
                panic!("Invalid files must not reach the clipboard")
            });
            let error = result.unwrap_err();
            assert!(
                error.contains(if source_error {
                    "Changed:"
                } else {
                    "integrity"
                }),
                "{error}"
            );
            server.join().unwrap();
            assert!(std::fs::read_dir(&cache).unwrap().next().is_none());
        }
        a.stop().unwrap();
        b.stop().unwrap();
    }
}
