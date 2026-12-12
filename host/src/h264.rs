use crate::Result;

fn start(data: &[u8]) -> Option<usize> {
    data.windows(3).position(|w| w == [0, 0, 1])
}

// Media Foundation can deliver length-prefixed samples. Normalize both forms.
fn units(mut data: &[u8]) -> Result<Vec<&[u8]>> {
    let mut out = Vec::new();
    if data.starts_with(&[0, 0, 1]) || data.starts_with(&[0, 0, 0, 1]) {
        while let Some(i) = start(data) {
            data = &data[i + 3..];
            let mut end = start(data).unwrap_or(data.len());
            while end > 0 && data[end - 1] == 0 {
                end -= 1;
            }
            if end > 0 {
                out.push(&data[..end]);
            }
            data = &data[end..];
        }
    } else {
        while !data.is_empty() {
            let n =
                u32::from_be_bytes(data.get(..4).ok_or("short NAL length")?.try_into()?) as usize;
            data = &data[4..];
            if n == 0 || n > data.len() {
                return Err("invalid NAL length".into());
            }
            out.push(&data[..n]);
            data = &data[n..];
        }
    }
    Ok(out)
}

#[derive(Default)]
pub struct Stream {
    sps: Vec<u8>,
    pps: Vec<u8>,
    pub config: Vec<u8>,
    pub frame: Vec<u8>,
}

impl Stream {
    pub fn parse(&mut self, data: &[u8], width: u16, height: u16) -> Result<()> {
        self.frame.clear();
        let mut idr = false;
        let mut picture = false;
        for nal in units(data)? {
            match nal[0] & 31 {
                7 => {
                    if nal.len() < 4 || nal[1] != 66 || nal[2] & 0x40 == 0 {
                        return Err("encoder did not emit Constrained Baseline".into());
                    }
                    self.sps = nal.to_vec();
                }
                8 => self.pps = nal.to_vec(),
                kind => {
                    idr |= kind == 5;
                    picture |= matches!(kind, 1 | 5);
                    self.frame.extend_from_slice(&[0, 0, 0, 1]);
                    self.frame.extend_from_slice(nal);
                }
            }
        }
        if !picture {
            self.frame.clear();
            return Ok(());
        }
        if self.config.is_empty() && !idr {
            return Err("expected initial IDR".into());
        }
        if idr {
            if self.sps.is_empty() || self.pps.is_empty() {
                return Err("missing SPS/PPS".into());
            }
            self.config.clear();
            self.config.extend_from_slice(&width.to_be_bytes());
            self.config.extend_from_slice(&height.to_be_bytes());
            for nal in [&self.sps, &self.pps] {
                self.config.extend_from_slice(&[0, 0, 0, 1]);
                self.config.extend_from_slice(nal);
            }
        }
        Ok(())
    }
}
