use super::*;
use rustls::{ClientConfig, ClientConnection, RootCertStore};
use std::{net::TcpListener, thread};

type Client = StreamOwned<ClientConnection, TcpStream>;

pub(crate) fn connect(session: &Session, port: u16, role: u8) -> Result<Client> {
    let mut roots = RootCertStore::empty();
    roots.add(session.gate().cert.get().unwrap().clone())?;
    let config = ClientConfig::builder_with_provider(provider())
        // Exercise the oldest viewer transport even on a TLS 1.3 capable PC.
        .with_protocol_versions(&[&rustls::version::TLS12])?
        .with_root_certificates(roots)
        .with_no_client_auth();
    let mut socket = TcpStream::connect(("127.0.0.1", port))?;
    socket.set_read_timeout(Some(Duration::from_secs(8)))?;
    let mut header = [0; 4];
    socket.read_exact(&mut header)?;
    assert_eq!(header, HELLO);
    let mut client = StreamOwned::new(
        ClientConnection::new(config.into(), "localhost".try_into()?)?,
        socket,
    );
    client.write_all(&HELLO)?;
    client.write_all(&[role])?;
    Ok(client)
}

fn byte(client: &mut Client) -> Result<u8> {
    let mut value = [0];
    client.read_exact(&mut value)?;
    Ok(value[0])
}

fn begin(session: &Session, port: u16) -> Result<(Client, PairRequest)> {
    let mut client = connect(session, port, b'V')?;
    assert_eq!(byte(&mut client)?, b'P');
    let mut commitment = [0; 32];
    client.read_exact(&mut commitment)?;
    let tablet = [9; 32];
    client.write_all(&tablet)?;
    let mut nonce = [0; 32];
    client.read_exact(&mut nonce)?;
    assert_eq!(hash(&nonce), commitment);
    let fingerprint = hash(client.conn.peer_certificates().unwrap()[0].as_ref());
    let request = pair_request(&fingerprint, &nonce, &tablet);
    let end = Instant::now() + Duration::from_secs(2);
    while session.gate().pending() != Some(request) {
        assert!(Instant::now() < end);
        thread::sleep(Duration::from_millis(5));
    }
    Ok((client, request))
}

fn receive(mut client: Client) -> Result<(Client, [u8; 32], [u8; 32])> {
    assert_eq!(byte(&mut client)?, b'Y');
    let mut resume = [0; 32];
    let mut grant = [0; 32];
    client.read_exact(&mut resume)?;
    client.read_exact(&mut grant)?;
    client.write_all(&[1])?;
    Ok((client, resume, grant))
}

pub(crate) fn pair(session: &Session, port: u16) -> Result<(Client, [u8; 32], [u8; 32])> {
    let (mut client, request) = begin(session, port)?;
    session.gate().answer(request, true);
    client.write_all(&[1])?;
    receive(client)
}

#[test]
fn approval_is_scoped_to_one_attempt_and_needs_both_peers() -> Result<()> {
    let session = Session::default();
    let mut authority = Authority::new(&session)?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let server = session.clone();
    let worker = thread::spawn(move || {
        for _ in 0..4 {
            assert!(
                authority
                    .video(listener.accept().unwrap().0, &server)
                    .is_err()
            );
            assert!(authority.paired.is_none());
        }
    });
    let mut wrong_role = connect(&session, port, b'T')?;
    assert!(byte(&mut wrong_role).is_err());
    let (interrupted, old) = begin(&session, port)?;
    drop(interrupted);
    let (mut denied, current) = begin(&session, port)?;
    session.gate().answer(old, true);
    assert!(session.gate().pending() == Some(current));
    session.gate().answer(current, false);
    session.gate().answer(current, true);
    let _ = denied.write_all(&[1]);
    assert!(byte(&mut denied).is_err());
    let (mut rejected, current) = begin(&session, port)?;
    session.gate().answer(current, true);
    rejected.write_all(&[0])?;
    assert!(byte(&mut rejected).is_err());
    worker.join().unwrap();
    assert!(session.gate().pending().is_none());
    Ok(())
}

#[test]
fn resume_requires_ticket_and_rotates_touch_grant() -> Result<()> {
    let session = Session::default();
    let mut authority = Authority::new(&session)?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let server = session.clone();
    let worker = thread::spawn(move || {
        let accept = || listener.accept().unwrap().0;
        let (_, old) = authority.video(accept(), &server).unwrap();
        assert!(authority.video(accept(), &server).is_err());
        let (_, new) = authority.video(accept(), &server).unwrap();
        assert!(!old.same(&new));
        for valid in [false, true] {
            let mut io = open(accept(), authority.config(), b'T').unwrap();
            assert_eq!(new.authenticate(&mut io).is_ok(), valid);
        }
    });
    let (_, resume, old) = pair(&session, port)?;
    let mut wrong = connect(&session, port, b'V')?;
    assert_eq!(byte(&mut wrong)?, b'R');
    wrong.write_all(&old)?;
    assert!(byte(&mut wrong).is_err());
    let mut retry = connect(&session, port, b'V')?;
    assert_eq!(byte(&mut retry)?, b'R');
    retry.write_all(&resume)?;
    let (_, _, new) = receive(retry)?;
    assert!(new != old);
    for key in [old, new] {
        let mut touch = connect(&session, port, b'T')?;
        touch.write_all(&key)?;
        assert_eq!(byte(&mut touch).ok(), (key == new).then_some(b'Y'));
    }
    worker.join().unwrap();
    Ok(())
}

// Opt in separately so the usual interactive Windows suite never takes over a tablet.
#[test]
#[ignore = "manual signed viewer check, see android/RELEASE.md"]
fn viewer_decoder_recovery() -> Result<()> {
    if std::env::var("OTD_VIEWER_CHECK").as_deref() != Ok("1") {
        eprintln!("Skipping manual viewer check");
        return Ok(());
    }
    let listener = TcpListener::bind("127.0.0.1:7000")?;
    listener.set_nonblocking(true)?;
    let accept = || -> Result<TcpStream> {
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            match listener.accept() {
                Ok((socket, _)) => {
                    socket.set_nonblocking(false)?;
                    return Ok(socket);
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock && Instant::now() < end => {
                    thread::sleep(Duration::from_millis(50))
                }
                Err(e) => return Err(e.into()),
            }
        }
    };
    let session = Session::default();
    let mut authority = Authority::new(&session)?;
    eprintln!("Listening for the viewer");
    let socket = accept()?;
    let ui = session.clone();
    thread::spawn(move || {
        let end = Instant::now() + Duration::from_secs(10);
        while Instant::now() < end {
            if let Some(request) = ui.gate().pending() {
                eprintln!(
                    "Pair tablet {:08} - compare both screens and enter matching digits",
                    request.code
                );
                let mut line = String::new();
                let _ = io::stdin().read_line(&mut line);
                ui.gate()
                    .answer(request, line.trim() == format!("{:08}", request.code));
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
    });
    let _media = crate::engine::Media::start(&session)?;
    // No desktop capture or touch listener. Send synthetic IDRs in two sizes.
    let picture = |tx: &mut crate::transport::Sender, width, height| -> Result<()> {
        let surface = crate::frame::Surface {
            width,
            height,
            rotation: 1,
        };
        let image = crate::frame::Frame::new(&surface, None, None)?;
        let mut encoder =
            crate::encoder::Encoder::new(&image, true, crate::Config::default().rate, &session);
        encoder.encode(&image)?;
        tx.send(1, &encoder.stream.config)?;
        tx.send(2, &encoder.stream.frame)?;
        thread::sleep(Duration::from_secs(3));
        Ok(())
    };
    let (video, _) = authority.video(socket, &session)?;
    let mut tx = crate::transport::Sender::new(video)?;
    picture(&mut tx, 640, 400)?;
    picture(&mut tx, 640, 480)?;
    // Missing PPS. Keep the old connection open so only viewer recovery can trigger a retry.
    tx.send(1, &[2, 128, 1, 224, 0, 0, 0, 1, 103])?;
    let (retry, _) = authority.video(accept()?, &session)?;
    drop(tx);
    picture(&mut crate::transport::Sender::new(retry)?, 640, 400)?;
    Ok(())
}
