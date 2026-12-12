use crate::Result;
use socket2::SockRef;
use std::{
    io::Write,
    net::TcpStream,
    time::{Duration, Instant},
};

pub struct Sender {
    socket: TcpStream,
    packet: Vec<u8>,
}

impl Sender {
    pub fn new(socket: TcpStream) -> Result<Self> {
        socket.set_nodelay(true)?;
        SockRef::from(&socket).set_send_buffer_size(32 * 1024)?;
        Ok(Self {
            socket,
            packet: Vec::new(),
        })
    }

    pub fn send(&mut self, kind: u8, payload: &[u8]) -> Result<()> {
        let len = payload.len();
        if !(1..=0xffffff).contains(&len) {
            return Err("invalid packet size".into());
        }
        self.packet.clear();
        self.packet
            .extend_from_slice(&[kind, (len >> 16) as u8, (len >> 8) as u8, len as u8]);
        self.packet.extend_from_slice(payload);
        let deadline = Instant::now() + Duration::from_millis(200);
        let mut remaining = &self.packet[..];
        while !remaining.is_empty() {
            let timeout = deadline
                .checked_duration_since(Instant::now())
                .ok_or("TCP write deadline exceeded")?;
            self.socket.set_write_timeout(Some(timeout))?;
            let written = self.socket.write(remaining)?;
            if written == 0 {
                return Err("socket closed".into());
            }
            remaining = &remaining[written..];
        }
        Ok(())
    }
}
