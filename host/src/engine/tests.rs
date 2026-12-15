use super::*;
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    time::Instant,
};

fn ports() -> Result<[u16; 2]> {
    let first = TcpListener::bind(("127.0.0.1", 0))?;
    let second = TcpListener::bind(("127.0.0.1", 0))?;
    Ok([first.local_addr()?.port(), second.local_addr()?.port()])
}

fn until(engine: &Engine, predicate: impl Fn(&Snapshot) -> bool) {
    let start = Instant::now();
    loop {
        let view = engine.snapshot();
        if predicate(&view) {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "{view:?}");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn failed_second_bind_releases_first_port() -> Result<()> {
    let mut engine = Engine::default();
    let ports = ports()?;
    let _occupied = TcpListener::bind(("127.0.0.1", ports[1]))?;
    engine.start_on(Config::default(), ports)?;
    until(&engine, |s| s.status == Status::RecoverableError);
    assert!(
        engine
            .stop()
            .unwrap_err()
            .to_string()
            .contains(&ports[1].to_string())
    );
    let _free = TcpListener::bind(("127.0.0.1", ports[0]))?;
    Ok(())
}

#[test]
fn cancel_usb_wait_and_ignore_late_updates() {
    let session = Session::default();
    session.usb(Status::WaitingForUsb);
    let worker = session.clone();
    let handle = thread::spawn(move || worker.wait(Duration::from_secs(10)));
    session.cancel();
    session.usb(Status::WaitingForViewer);
    assert!(handle.join().unwrap());
    assert_eq!(
        session.0.state.lock().unwrap().view.status,
        Status::Stopping
    );
}

#[test]
fn invalid_config_and_early_stop() -> Result<()> {
    let mut engine = Engine::default();
    assert!(
        engine
            .start(Config {
                width: Some(0),
                ..Default::default()
            })
            .is_err()
    );
    assert!(!engine.running());
    engine.start_on(
        Config {
            skip_adb: true,
            ..Default::default()
        },
        ports()?,
    )?;
    engine.request_stop();
    engine.stop()?;
    engine.stop()?;
    assert_eq!(engine.snapshot().status, Status::Idle);
    Ok(())
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn restart_twenty_times() -> Result<()> {
    let mut engine = Engine::default();
    let _slow = engine.subscribe();
    let ports = ports()?;
    for id in 1..=20 {
        let config = Config {
            skip_adb: true,
            ..Default::default()
        };
        assert_eq!(engine.start_on(config.clone(), ports)?, id);
        until(&engine, |s| s.status == Status::WaitingForViewer);
        assert!(engine.start_on(config, ports).is_err());
        let mut touch = TcpStream::connect(("127.0.0.1", ports[1]))?;
        touch.set_read_timeout(Some(Duration::from_secs(2)))?;
        match touch.read(&mut [0]) {
            Ok(0) => {}
            Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => {}
            other => panic!("Expected unauthenticated touch to close, got {other:?}"),
        }
        assert!(!engine.snapshot().touch_connected);
        let start = Instant::now();
        engine.stop()?;
        assert!(start.elapsed() < Duration::from_secs(3));
        assert_eq!(engine.snapshot().status, Status::Idle);
        assert_eq!(Arc::strong_count(&engine.session.0), 1);
        for port in ports {
            TcpListener::bind(("127.0.0.1", port))?;
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires an interactive Windows desktop with DXGI capture"]
fn stop_during_stream_and_drag() -> Result<()> {
    let mut engine = Engine::default();
    let ports = ports()?;
    engine.start_on(
        Config {
            skip_adb: true,
            width: Some(640),
            ..Default::default()
        },
        ports,
    )?;
    until(&engine, |s| s.status == Status::WaitingForViewer);
    let (mut client, _, grant) = crate::pairing::tests::pair(&engine.session, ports[0])?;
    let mut header = [0; 4];
    client.read_exact(&mut header)?;
    assert_eq!(header[0], 1);
    until(&engine, |s| s.status == Status::Streaming);
    let reader = thread::spawn(move || std::io::copy(&mut client, &mut std::io::sink()));
    let mut touch = crate::pairing::tests::connect(&engine.session, ports[1], b'T')?;
    touch.write_all(&grant)?;
    let mut reply = [0];
    touch.read_exact(&mut reply)?;
    assert_eq!(reply, [b'Y']);
    touch.write_all(&[0, 0, 0, 0, 0, 0, 1, 0, 128, 0, 128, 0])?;
    let pressed = || crate::touch::TEST_BUTTON.load(std::sync::atomic::Ordering::SeqCst);
    until(&engine, |_| pressed());
    engine.set_touch_enabled(false);
    assert!(!pressed());
    drop(touch);
    until(&engine, |s| !s.touch_connected);
    let mut touch = crate::pairing::tests::connect(&engine.session, ports[1], b'T')?;
    touch.write_all(&grant)?;
    touch.read_exact(&mut reply)?;
    assert_eq!(reply, [b'Y']);
    engine.set_touch_enabled(true);
    touch.write_all(&[0, 0, 0, 0, 0, 0])?;
    until(&engine, |_| pressed());
    assert_eq!(engine.snapshot().status, Status::Streaming);
    engine.request_stop();
    assert!(!pressed());
    engine.stop()?;
    assert!(!pressed());
    let _ = reader.join().unwrap();
    assert_eq!(Arc::strong_count(&engine.session.0), 1);
    for port in ports {
        TcpListener::bind(("127.0.0.1", port))?;
    }
    Ok(())
}

#[test]
fn recover_after_failed_start_and_ignore_stale_session() -> Result<()> {
    let mut engine = Engine::default();
    let ports = ports()?;
    let occupied = TcpListener::bind(("127.0.0.1", ports[1]))?;
    let first = engine.start_on(Config::default(), ports)?;
    until(&engine, |s| s.status == Status::RecoverableError);
    let stale = engine.session.clone();
    assert!(engine.stop().is_err());
    drop(occupied);
    let next = engine.start_on(
        Config {
            skip_adb: true,
            ..Default::default()
        },
        ports,
    )?;
    assert_ne!(first, next);
    stale.failure("stale error".into());
    engine.stop()?;
    assert_eq!(engine.snapshot().session, next);
    assert_eq!(engine.snapshot().status, Status::Idle);
    Ok(())
}
