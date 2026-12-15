#[cfg(test)]
pub(crate) mod tests;

use crate::{Result, Session};
use ring::{
    digest::{SHA256, digest},
    rand::{SecureRandom, SystemRandom},
};
use rustls::{ServerConfig, ServerConnection, StreamOwned, pki_types::PrivatePkcs8KeyDer};
use std::{
    io::{self, Read, Write},
    net::TcpStream,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

pub(crate) type Secure = StreamOwned<ServerConnection, Wire>;

// Bound the whole handshake even if a peer trickles partial TLS records.
pub(crate) struct Wire {
    socket: TcpStream,
    deadline: Option<Instant>,
}
impl std::ops::Deref for Wire {
    type Target = TcpStream;
    fn deref(&self) -> &TcpStream {
        &self.socket
    }
}
impl Read for Wire {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if let Some(end) = self.deadline {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(io::ErrorKind::TimedOut.into());
            }
            self.socket
                .set_read_timeout(Some(left.min(Duration::from_secs(2))))?;
        }
        self.socket.read(buf)
    }
}
impl Write for Wire {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.socket.write(data)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.socket.flush()
    }
}
type Secret = Zeroizing<[u8; 32]>;
const HELLO: [u8; 4] = [0x7f, 0, 0, 2];

// ring supports our API 21 TLS 1.2 peers. This provider does not offer
// post-quantum key exchange. Keep the compatibility decision localized.
fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    provider.into()
}

fn random() -> Result<Secret> {
    let mut s = Zeroizing::new([0; 32]);
    SystemRandom::new()
        .fill(&mut *s)
        .map_err(|_| "OS random source unavailable")?;
    Ok(s)
}
fn hash(data: &[u8]) -> [u8; 32] {
    digest(&SHA256, data).as_ref().try_into().unwrap()
}

// Deliberately excluded from Snapshot, Debug, events and diagnostic exports.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PairRequest {
    id: [u8; 32],
    pub code: u32,
}
#[derive(Default)]
pub(crate) struct Gate {
    prompt: Mutex<Option<(PairRequest, Option<bool>)>>,
    #[cfg(test)]
    cert: std::sync::OnceLock<rustls::pki_types::CertificateDer<'static>>,
}
impl Gate {
    pub fn pending(&self) -> Option<PairRequest> {
        self.prompt
            .lock()
            .unwrap()
            .and_then(|(p, answer)| answer.is_none().then_some(p))
    }
    pub fn answer(&self, request: PairRequest, allow: bool) {
        if let Some((p, answer)) = self.prompt.lock().unwrap().as_mut()
            && *p == request
            && answer.is_none()
        {
            *answer = Some(allow)
        }
    }
    fn confirm(&self, session: &Session, io: &mut Secure, request: PairRequest) -> Result<()> {
        *self.prompt.lock().unwrap() = Some((request, None));
        let result = (|| {
            let mut tablet = false;
            let end = Instant::now() + Duration::from_secs(60);
            while !session.stopped() && Instant::now() < end {
                let host = self.prompt.lock().unwrap().and_then(|(_, answer)| answer);
                if host == Some(false) {
                    break;
                }
                if tablet && host == Some(true) {
                    return Ok(());
                }
                let mut b = [0];
                io.sock.deadline = Some(Instant::now() + Duration::from_millis(150));
                match io.read(&mut b) {
                    Ok(1) if !tablet && b == [1] => tablet = true,
                    Err(e)
                        if matches!(
                            e.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                        ) => {}
                    _ => break,
                }
            }
            Err("Pairing interrupted".into())
        })();
        *self.prompt.lock().unwrap() = None;
        result
    }
}

pub(crate) struct Authority {
    config: Arc<ServerConfig>,
    fingerprint: [u8; 32],
    paired: Option<Secret>,
}
impl Authority {
    pub fn new(_session: &Session) -> Result<Self> {
        let identity = rcgen::generate_simple_self_signed(vec!["localhost".into()])?;
        let cert = identity.cert.der().clone();
        let fingerprint = hash(cert.as_ref());
        let key = PrivatePkcs8KeyDer::from(identity.signing_key.serialize_der());
        #[cfg(test)]
        _session.gate().cert.set(cert.clone()).unwrap();
        let mut config = ServerConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(vec![cert], key.into())?;
        config.session_storage = Arc::new(rustls::server::NoServerSessionStorage {});
        config.send_tls13_tickets = 0;
        Ok(Self {
            config: Arc::new(config),
            fingerprint,
            paired: None,
        })
    }
    pub fn config(&self) -> Arc<ServerConfig> {
        self.config.clone()
    }
    pub fn video(&mut self, socket: TcpStream, session: &Session) -> Result<(Secure, Lease)> {
        let mut io = open(socket, self.config(), b'V')?;
        match &self.paired {
            Some(key) => {
                io.write_all(b"R")?;
                verify(&mut io, key)?;
            }
            None => {
                let host = random()?;
                io.write_all(b"P")?;
                io.write_all(&hash(host.as_ref()))?;
                let mut tablet = [0; 32];
                io.read_exact(&mut tablet)?;
                io.write_all(host.as_ref())?;
                let request = pair_request(&self.fingerprint, &host, &tablet);
                session.gate().confirm(session, &mut io, request)?;
            }
        }
        let lease = Lease(Arc::new(random()?));
        // The app saves the ticket before acknowledging. A lost acknowledgement
        // can retry a new pairing. Never replace an already authorized peer.
        let ticket = match &self.paired {
            Some(k) => k.clone(),
            None => random()?,
        };
        io.write_all(b"Y")?;
        io.write_all(ticket.as_ref())?;
        io.write_all(lease.0.as_ref().as_ref())?;
        io.sock.deadline = Some(Instant::now() + Duration::from_secs(2));
        let mut ack = [0];
        io.read_exact(&mut ack)?;
        if ack != [1] || session.stopped() {
            return Err("Missing video confirmation".into());
        }
        io.sock.deadline = None;
        self.paired = Some(ticket);
        Ok((io, lease))
    }
}

fn pair_request(cert: &[u8; 32], host: &[u8; 32], tablet: &[u8; 32]) -> PairRequest {
    let mut data = [0u8; 96];
    data[..32].copy_from_slice(cert);
    data[32..64].copy_from_slice(host);
    data[64..].copy_from_slice(tablet);
    let id = hash(&data);
    PairRequest {
        id,
        code: u32::from_be_bytes(id[..4].try_into().unwrap()) % 100_000_000,
    }
}

#[derive(Clone)]
pub(crate) struct Lease(Arc<Secret>);
impl Lease {
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    pub fn authenticate(&self, io: &mut Secure) -> Result<()> {
        verify(io, &self.0)?;
        io.sock.deadline = None;
        io.write_all(b"Y")?;
        Ok(())
    }
}
fn verify(io: &mut impl Read, expected: &Secret) -> Result<()> {
    let mut proof = Zeroizing::new([0; 32]);
    io.read_exact(&mut *proof)?;
    if !bool::from(proof.ct_eq(&**expected)) {
        return Err("Invalid session".into());
    }
    Ok(())
}
pub(crate) fn open(mut socket: TcpStream, config: Arc<ServerConfig>, role: u8) -> Result<Secure> {
    socket.set_nodelay(true)?;
    socket.set_read_timeout(Some(Duration::from_secs(2)))?;
    socket.set_write_timeout(Some(Duration::from_secs(2)))?;
    socket.write_all(&HELLO)?;
    let mut io = StreamOwned::new(
        ServerConnection::new(config)?,
        Wire {
            socket,
            deadline: Some(Instant::now() + Duration::from_secs(4)),
        },
    );
    let mut request = [0; 5];
    io.read_exact(&mut request)?;
    if request[..4] != HELLO || request[4] != role {
        return Err("Incompatible viewer".into());
    }
    Ok(io)
}
