use crate::capture::Capture;
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub yuv: Vec<u8>,
    offsets: Vec<usize>,
}
impl Frame {
    pub fn new(source: &Capture) -> Self {
        let (w, h) = (source.width, source.height);
        let (sw, sh) = if matches!(source.rotation, 2 | 4) {
            (h, w)
        } else {
            (w, h)
        };
        let factor = (1280.0 / sw as f64).min(720.0 / sh as f64).min(1.0);
        let width = ((sw as f64 * factor) as usize & !1).max(2);
        let height = ((sh as f64 * factor) as usize & !1).max(2);
        let mut offsets = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let (u, v) = (x * sw / width, y * sh / height);
                let (sx, sy) = match source.rotation {
                    2 => (v, h - 1 - u),
                    3 => (w - 1 - u, h - 1 - v),
                    4 => (w - 1 - v, u),
                    _ => (u, v),
                };
                offsets.push(4 * (sy * w + sx));
            }
        }
        Self {
            width,
            height,
            yuv: vec![0; width * height * 3 / 2],
            offsets,
        }
    }
    // BT.601 limited range I420. Average each 2x2 block for chroma.
    pub fn convert(&mut self, bgra: &[u8]) {
        let w = self.width;
        let n = w * self.height;
        let mut chroma = n;
        for y in (0..self.height).step_by(2) {
            for x in (0..w).step_by(2) {
                let i = y * w + x;
                let (mut red, mut green, mut blue) = (0, 0, 0);
                for p in [i, i + 1, i + w, i + w + 1] {
                    let k = self.offsets[p];
                    let (r, g, b) = (bgra[k + 2] as i32, bgra[k + 1] as i32, bgra[k] as i32);
                    self.yuv[p] = (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16) as u8;
                    red += r;
                    green += g;
                    blue += b;
                }
                self.yuv[chroma] =
                    (((-38 * red - 74 * green + 112 * blue + 512) >> 10) + 128) as u8;
                self.yuv[chroma + n / 4] =
                    (((112 * red - 94 * green - 18 * blue + 512) >> 10) + 128) as u8;
                chroma += 1;
            }
        }
    }
}
