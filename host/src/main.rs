mod capture;
mod encoder;
mod frame;
mod h264;
mod transport;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn software_loopback() -> Result<()> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let mut client = TcpStream::connect(listener.local_addr()?)?;
        client.set_read_timeout(Some(Duration::from_secs(2)))?;
        let mut sender = transport::Sender::new(listener.accept()?.0)?;
        let mut encoder = openh264::encoder::Encoder::new()?;
        let image = openh264::formats::YUVBuffer::new(320, 240);
        let bytes = encoder.encode(&image)?.to_vec();
        let mut stream = h264::Stream::default();
        stream.parse(&bytes, 320, 240)?;
        assert_eq!(&stream.config[..9], &[1, 64, 0, 240, 0, 0, 0, 1, 103]);
        assert!(
            stream
                .frame
                .windows(5)
                .any(|s| s[..4] == [0, 0, 0, 1] && s[4] & 31 == 5)
        );
        for (kind, data) in [(1, stream.config), (2, stream.frame), (2, vec![42; 65537])] {
            let reader = std::thread::spawn(move || {
                let mut header = [0; 4];
                client.read_exact(&mut header).unwrap();
                assert_eq!(header[0], kind);
                header[0] = 0;
                let mut received = vec![0; u32::from_be_bytes(header) as usize];
                client.read_exact(&mut received).unwrap();
                (client, received)
            });
            sender.send(kind, &data)?;
            let (next, received) = reader.join().unwrap();
            assert_eq!(received, data);
            client = next;
        }
        Ok(())
    }
}

use std::{
    net::{TcpListener, TcpStream},
    process::Command,
    time::{Duration, Instant},
};
use windows::Win32::{Media::MediaFoundation::*, System::Com::*};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn session(socket: TcpStream, monitor: Option<u32>, software: bool) -> Result<()> {
    socket.set_read_timeout(Some(Duration::from_millis(1)))?;
    let probe = socket.try_clone()?;
    let mut tx = transport::Sender::new(socket)?;
    let source = capture::Capture::open(monitor)?;
    let mut frame = frame::Frame::new(&source);
    let mut encoder = encoder::Encoder::new(&frame, software);
    let mut pixels = Vec::new();
    let mut config = Vec::new();
    loop {
        let start = Instant::now();
        if !source.grab(&mut pixels)? {
            match probe.peek(&mut [0]) {
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    continue;
                }
                _ => return Ok(()),
            }
        }
        frame.convert(&pixels);
        encoder.encode(&frame)?;
        let stream = &encoder.stream;
        if config != stream.config {
            tx.send(1, &stream.config)?;
            config.clone_from(&stream.config);
        }
        if !stream.frame.is_empty() {
            tx.send(2, &stream.frame)?;
        }
        std::thread::sleep(Duration::from_secs_f64(1.0 / 30.0).saturating_sub(start.elapsed()));
    }
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let mut monitor = None;
    let mut skip = false;
    let mut software = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--skip-adb" => skip = true,
            "--software" => software = true,
            "--monitor" => monitor = Some(args.next().ok_or("missing monitor")?.parse()?),
            _ => {
                return Err(
                    "Usage: old-tablet-display [--monitor N] [--skip-adb] [--software]".into(),
                );
            }
        }
    }
    let listener = TcpListener::bind("127.0.0.1:7000")?;
    if !skip
        && !Command::new("adb")
            .args(["reverse", "tcp:7000", "tcp:7000"])
            .status()?
            .success()
    {
        return Err("adb reverse failed".into());
    }
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        if MFStartup(MF_VERSION, MFSTARTUP_FULL).is_err() {
            software = true;
        }
    }
    eprintln!("Listening on 127.0.0.1:7000");
    for connection in listener.incoming() {
        if let Err(e) = session(connection?, monitor, software) {
            eprintln!("Session ended: {e}");
        }
    }
    Ok(())
}
