mod media_foundation;
mod openh264;
use crate::{Result, frame::Frame, h264::Stream};

#[derive(Clone, Copy)]
pub struct Rate {
    pub bps: u32,
    pub fps: u32,
}

pub struct Encoder {
    rate: Rate,
    hardware: Option<media_foundation::Hardware>,
    software: Option<::openh264::encoder::Encoder>,
    pub stream: Stream,
}
impl Encoder {
    pub fn new(frame: &Frame, software: bool, rate: Rate) -> Self {
        let hardware = if software {
            None
        } else {
            media_foundation::Hardware::open(frame, rate)
                .map_err(|e| eprintln!("Hardware unavailable: {e}"))
                .ok()
        };
        Self {
            rate,
            hardware,
            software: None,
            stream: Stream::default(),
        }
    }
    pub fn encode(&mut self, f: &Frame) -> Result<()> {
        let (w, h) = (f.width as u16, f.height as u16);
        if let Some(hw) = &mut self.hardware {
            match hw
                .encode(f)
                .and_then(|bytes| self.stream.parse(&bytes, w, h))
            {
                Ok(()) if !self.stream.frame.is_empty() => return Ok(()),
                Ok(()) => eprintln!("Hardware returned no picture"),
                Err(e) => eprintln!("Hardware encode failed: {e}"),
            }
            self.hardware = None;
            self.stream = Stream::default();
        }
        if self.software.is_none() {
            eprintln!("Using OpenH264 software encoder");
            self.software = Some(openh264::open(self.rate)?);
        }
        let bytes = openh264::encode(self.software.as_mut().unwrap(), f)?;
        self.stream.parse(&bytes, w, h)
    }
}
