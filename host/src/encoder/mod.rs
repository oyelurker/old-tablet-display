mod media_foundation;

use crate::{Result, frame::Frame, h264::Stream};

#[derive(Clone, Copy, Debug)]
pub struct Rate {
    pub bps: u32,
    pub fps: u32,
}

pub struct Encoder {
    session: crate::Session,
    rate: Rate,
    hardware: Option<media_foundation::Transform>,
    software: Option<media_foundation::Transform>,
    pub stream: Stream,
}
impl Encoder {
    pub fn new(frame: &Frame, software: bool, rate: Rate, session: &crate::Session) -> Self {
        let hardware = if software {
            None
        } else {
            media_foundation::Transform::open(frame, rate, session)
                .map_err(|e| session.log(format!("Hardware unavailable: {e}")))
                .ok()
        };
        Self {
            session: session.clone(),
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
                Ok(()) => self.session.log("Hardware returned no picture"),
                Err(e) => self.session.log(format!("Hardware encode failed: {e}")),
            }
            self.hardware = None;
            self.stream = Stream::default();
        }
        if self.software.is_none() {
            self.software = Some(media_foundation::Transform::software(
                f,
                self.rate,
                &self.session,
            )?);
            self.session.encoder("Media Foundation software");
        }
        let bytes = self.software.as_mut().unwrap().encode(f)?;
        self.stream.parse(&bytes, w, h)
    }
}
