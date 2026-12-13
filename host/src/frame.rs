use windows::Win32::{Foundation::POINT, Graphics::Dxgi::*};

pub struct Surface {
    pub width: usize,
    pub height: usize,
    pub rotation: i32,
}

impl Surface {
    pub(crate) fn dimensions(&self) -> (usize, usize) {
        if matches!(self.rotation, 2 | 4) {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        }
    }

    // Map an upright desktop coordinate into the unrotated DXGI texture.
    fn offset(&self, x: usize, y: usize) -> usize {
        let (w, h) = (self.width, self.height);
        let (sx, sy) = match self.rotation {
            2 => (y, h - 1 - x),
            3 => (w - 1 - x, h - 1 - y),
            4 => (w - 1 - y, x),
            _ => (x, y),
        };
        4 * (sy * w + sx)
    }

    pub fn draw_pointer(
        &self,
        pixels: &mut [u8],
        pos: POINT,
        shape: &DXGI_OUTDUPL_POINTER_SHAPE_INFO,
        data: &[u8],
    ) {
        let kind = DXGI_OUTDUPL_POINTER_SHAPE_TYPE(shape.Type as i32);
        let mono = kind == DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MONOCHROME;
        let pitch = shape.Pitch as usize;
        let width = shape.Width as usize;
        let rows = shape.Height as usize;
        let height = if mono { rows / 2 } else { rows };
        let row_bytes = if mono { width.div_ceil(8) } else { width * 4 };
        if pitch < row_bytes || data.len() < pitch * rows {
            return;
        }
        // DXGI reports the top left, with the hotspot already accounted for.
        let (sw, sh) = self.dimensions();
        for y in 0..height {
            let dy = (pos.y as i64 + y as i64) as usize;
            if dy >= sh {
                continue;
            }
            for x in 0..width {
                let dx = (pos.x as i64 + x as i64) as usize;
                if dx >= sw {
                    continue;
                }
                let i = self.offset(dx, dy);
                let dst = &mut pixels[i..i + 3];
                if mono {
                    let k = y * pitch + x / 8;
                    let bit = 0x80 >> (x % 8);
                    let and = if data[k] & bit != 0 { 255 } else { 0 };
                    let xor = if data[k + height * pitch] & bit != 0 {
                        255
                    } else {
                        0
                    };
                    for c in dst {
                        *c = (*c & and) ^ xor;
                    }
                } else {
                    let k = y * pitch + x * 4;
                    let alpha = data[k + 3] as u16;
                    for (c, &src) in dst.iter_mut().zip(&data[k..]) {
                        match kind {
                            DXGI_OUTDUPL_POINTER_SHAPE_TYPE_COLOR => {
                                *c = ((src as u16 * alpha + *c as u16 * (255 - alpha) + 127) / 255)
                                    as u8;
                            }
                            DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MASKED_COLOR if alpha == 0 => *c = src,
                            DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MASKED_COLOR if alpha == 255 => {
                                *c ^= src
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }
}
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub yuv: Vec<u8>,
    offsets: Vec<usize>,
}
impl Frame {
    pub fn new(
        source: &Surface,
        width: Option<usize>,
        height: Option<usize>,
    ) -> crate::Result<Self> {
        let (sw, sh) = source.dimensions();
        let (width, height) = match (width, height) {
            (None, None) => (sw, sh),
            (Some(w), None) => (w, w * sh / sw),
            (None, Some(h)) => (h * sw / sh, h),
            (Some(w), Some(h)) => (w, h),
        };
        let (width, height) = ((width & !1).max(2), (height & !1).max(2));
        if width > 16384 || height > 16384 {
            return Err("output exceeds D3D11 texture dimensions".into());
        }
        let mut offsets = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let (u, v) = (x * sw / width, y * sh / height);
                offsets.push(source.offset(u, v));
            }
        }
        Ok(Self {
            width,
            height,
            yuv: vec![0; width * height * 3 / 2],
            offsets,
        })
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

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Surface = Surface {
        width: 4,
        height: 2,
        rotation: 1,
    };

    #[test]
    fn monochrome_uses_pitched_and_then_xor_planes() {
        let shape = DXGI_OUTDUPL_POINTER_SHAPE_INFO {
            Type: DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MONOCHROME.0 as u32,
            Width: 4,
            Height: 2,
            Pitch: 4,
            ..Default::default()
        };
        let mut pixels = [42; 32];
        SCREEN.draw_pointer(
            &mut pixels,
            POINT::default(),
            &shape,
            &[0x30, 0, 0, 0, 0x50, 0, 0, 0],
        );
        for (pixel, value) in pixels
            .chunks_exact(4)
            .zip([0, 255, 42, 213, 42, 42, 42, 42])
        {
            assert_eq!(pixel, [value, value, value, 42]);
        }
    }

    #[test]
    fn masked_color_replaces_or_xors() {
        let shape = DXGI_OUTDUPL_POINTER_SHAPE_INFO {
            Type: DXGI_OUTDUPL_POINTER_SHAPE_TYPE_MASKED_COLOR.0 as u32,
            Width: 2,
            Height: 1,
            Pitch: 8,
            ..Default::default()
        };
        let mut pixels = [15; 32];
        SCREEN.draw_pointer(
            &mut pixels,
            POINT::default(),
            &shape,
            &[1, 2, 3, 0, 1, 2, 3, 255],
        );
        assert_eq!(&pixels[..8], &[1, 2, 3, 15, 14, 13, 12, 15]);
    }

    #[test]
    fn color_blends_after_clipping_on_rotated_output() {
        let surface = Surface {
            rotation: 2,
            ..SCREEN
        };
        let shape = DXGI_OUTDUPL_POINTER_SHAPE_INFO {
            Type: DXGI_OUTDUPL_POINTER_SHAPE_TYPE_COLOR.0 as u32,
            Width: 2,
            Height: 1,
            Pitch: 8,
            ..Default::default()
        };
        let mut pixels = [0; 32];
        surface.draw_pointer(
            &mut pixels,
            POINT { x: -1, y: 0 },
            &shape,
            &[255, 255, 255, 255, 255, 128, 0, 128],
        );
        let mut expected = [0; 32];
        expected[16..19].copy_from_slice(&[128, 64, 0]);
        assert_eq!(pixels, expected);
    }

    #[test]
    fn native_and_requested_sizes() -> crate::Result<()> {
        let source = Surface {
            width: 1201,
            height: 1921,
            rotation: 2,
        };
        let native = Frame::new(&source, None, None)?;
        assert_eq!((native.width, native.height), (1920, 1200));
        let scaled = Frame::new(&source, Some(1440), None)?;
        assert_eq!((scaled.width, scaled.height), (1440, 900));
        let explicit = Frame::new(&SCREEN, Some(15), Some(11))?;
        assert_eq!((explicit.width, explicit.height), (14, 10));
        Ok(())
    }
}
