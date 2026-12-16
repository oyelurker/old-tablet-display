//! Restartable Windows streaming host. Enumerate with [displays] and [devices]
//! on a background thread. Subscribe before calling [Engine::start].
//! Startup is asynchronous. Compare each event's session ID with the ID
//! returned by start, and read [Engine::snapshot] for authoritative state.
//! [Engine::request_stop] wakes workers without blocking the caller.
//! [Engine::stop] joins them and reports startup or cleanup failures.
//! Mirror captures an existing output. Extend manages the supported virtual output.
mod adb;
mod capture;
pub mod display;
mod encoder;
mod frame;
mod h264;
mod pairing;
pub use pairing::PairRequest;
mod touch;
mod transport;

mod engine;
pub use adb::{Adb, Device, devices};
pub use capture::{Monitor, displays};
pub use encoder::Rate;
pub use engine::*;
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::Read,
        net::{TcpListener, TcpStream},
        time::Duration,
    };
    #[test]
    fn software_loopback() -> Result<()> {
        let session = Session::default();
        let _media = engine::Media::start(&session)?;
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let mut client = TcpStream::connect(listener.local_addr()?)?;
        client.set_read_timeout(Some(Duration::from_secs(2)))?;
        let mut sender = transport::Sender::plain_test(listener.accept()?.0)?;
        let surface = frame::Surface {
            width: 320,
            height: 240,
            rotation: 1,
        };
        let image = frame::Frame::new(&surface, None, None)?;
        let mut encoder =
            encoder::Encoder::new(&image, true, Config::default().rate, &Session::default());
        encoder.encode(&image)?;
        let stream = encoder.stream;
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
