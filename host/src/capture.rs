use crate::{Result, frame::Surface};
use windows::Win32::Foundation::RECT;
use windows::{
    Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::*},
    core::Interface,
};

pub struct Capture {
    duplication: IDXGIOutputDuplication,
    context: ID3D11DeviceContext,
    staging: ID3D11Texture2D,
    pub bounds: RECT,
    pub surface: Surface,
    staged: bool,
    pointer: DXGI_OUTDUPL_POINTER_POSITION,
    shape: DXGI_OUTDUPL_POINTER_SHAPE_INFO,
    bitmap: Vec<u8>,
}

#[derive(Clone, Copy, Debug)]
pub struct Monitor {
    pub number: u32,
    pub bounds: RECT,
}

impl Monitor {
    pub fn primary(self) -> bool {
        self.bounds.left == 0 && self.bounds.top == 0
    }
}

fn select(monitors: &[Monitor], request: Option<u32>) -> Result<usize> {
    let index = match request {
        Some(n) => n
            .checked_sub(1)
            .map(|i| i as usize)
            .filter(|&i| i < monitors.len())
            .or_else(|| monitors.iter().position(|m| m.number == n)),
        None => monitors
            .iter()
            .position(|m| !m.primary())
            .or_else(|| monitors.first().map(|_| 0)),
    };
    index.ok_or_else(|| "monitor unavailable".into())
}

pub struct Output {
    monitor: Monitor,
    adapter: IDXGIAdapter1,
    output: IDXGIOutput,
}

fn enumerate() -> Result<Vec<Output>> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut outputs = Vec::new();
        let mut i = 0;
        while let Ok(adapter) = factory.EnumAdapters1(i) {
            i += 1;
            let mut j = 0;
            while let Ok(output) = adapter.EnumOutputs(j) {
                j += 1;
                let desc = output.GetDesc()?;
                if !desc.AttachedToDesktop.as_bool() {
                    continue;
                }
                let bounds = desc.DesktopCoordinates;
                if bounds.right <= bounds.left || bounds.bottom <= bounds.top {
                    continue;
                }
                let name = String::from_utf16_lossy(&desc.DeviceName);
                let number = name
                    .split('\0')
                    .next()
                    .unwrap()
                    .strip_prefix(r"\\.\DISPLAY")
                    .ok_or("unexpected DXGI display name")?
                    .parse()?;
                outputs.push(Output {
                    monitor: Monitor { number, bounds },
                    adapter: adapter.clone(),
                    output,
                });
            }
        }
        outputs.sort_by_key(|o| (!o.monitor.primary(), o.monitor.number));
        Ok(outputs)
    }
}

pub fn displays() -> Result<Vec<Monitor>> {
    std::thread::Builder::new()
        .spawn(|| -> std::result::Result<Vec<Monitor>, String> {
            crate::display::set_thread_dpi_awareness().map_err(|e| e.to_string())?;
            enumerate()
                .map(|v| v.into_iter().map(|o| o.monitor).collect())
                .map_err(|e| e.to_string())
        })?
        .join()
        .map_err(|_| "Display enumeration panicked")?
        .map_err(Into::into)
}

pub fn discover(
    request: Option<u32>,
    exact: Option<u32>,
    session: &crate::Session,
) -> Result<Output> {
    let mut outputs = enumerate()?;
    let monitors: Vec<_> = outputs.iter().map(|o| o.monitor).collect();
    for (i, m) in monitors.iter().enumerate() {
        let r = m.bounds;
        session.log(format!(
            "[{}] DISPLAY{}: {}x{} at ({}, {}){}",
            i + 1,
            m.number,
            r.right - r.left,
            r.bottom - r.top,
            r.left,
            r.top,
            if m.primary() { " primary" } else { "" }
        ));
    }
    let index = match exact {
        Some(n) => monitors
            .iter()
            .position(|m| m.number == n)
            .ok_or_else(|| format!("DISPLAY{n} is no longer active"))?,
        None => select(&monitors, request)?,
    };
    session.log(format!(
        "Selected [{}] DISPLAY{}",
        index + 1,
        monitors[index].number
    ));
    session.selected(monitors[index]);
    Ok(outputs.remove(index))
}

impl Capture {
    pub fn open(selected: Output) -> Result<Self> {
        let Output {
            monitor: Monitor { bounds, .. },
            adapter,
            output,
        } = selected;
        unsafe {
            let mut device = None;
            let mut context = None;
            D3D11CreateDevice(
                &adapter.cast::<IDXGIAdapter>()?,
                D3D_DRIVER_TYPE_UNKNOWN,
                Default::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
            let device = device.unwrap();
            let duplication = output.cast::<IDXGIOutput1>()?.DuplicateOutput(&device)?;
            let desc = duplication.GetDesc();
            let mode = desc.ModeDesc;

            let mut staging = None;
            device.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: mode.Width,
                    Height: mode.Height,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: mode.Format,
                    SampleDesc: Common::DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Usage: D3D11_USAGE_STAGING,
                    CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut staging),
            )?;
            Ok(Self {
                bounds,
                duplication,
                context: context.unwrap(),
                staging: staging.unwrap(),
                surface: Surface {
                    width: mode.Width as usize,
                    height: mode.Height as usize,
                    rotation: desc.Rotation.0,
                },
                staged: false,
                pointer: Default::default(),
                shape: Default::default(),
                bitmap: Vec::new(),
            })
        }
    }

    fn update(
        &mut self,
        info: &DXGI_OUTDUPL_FRAME_INFO,
        resource: Option<IDXGIResource>,
    ) -> Result<()> {
        if info.LastMouseUpdateTime != 0 {
            self.pointer = info.PointerPosition;
        }
        unsafe {
            if info.PointerShapeBufferSize > 0 {
                self.bitmap.resize(info.PointerShapeBufferSize as usize, 0);
                let mut size = 0;
                self.duplication.GetFramePointerShape(
                    info.PointerShapeBufferSize,
                    self.bitmap.as_mut_ptr().cast(),
                    &mut size,
                    &mut self.shape,
                )?;
                self.bitmap.truncate(size as usize);
            }
            // Keep the staging texture cursor-free, even on move-only acquisitions.
            if !self.staged || info.LastPresentTime != 0 {
                let texture = resource
                    .ok_or("missing desktop texture")?
                    .cast::<ID3D11Texture2D>()?;
                self.context.CopyResource(&self.staging, &texture);
                self.staged = true;
            }
        }
        Ok(())
    }

    pub fn grab(&mut self, pixels: &mut Vec<u8>, timeout_ms: u32) -> Result<bool> {
        unsafe {
            let mut resource = None;
            let mut info = Default::default();
            if let Err(e) = self
                .duplication
                .AcquireNextFrame(timeout_ms, &mut info, &mut resource)
            {
                if e.code() == DXGI_ERROR_WAIT_TIMEOUT {
                    return Ok(false);
                }
                return Err(e.into());
            }
            let update = self.update(&info, resource);
            self.duplication.ReleaseFrame()?;
            update?;
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let stride = mapped.RowPitch as usize;
            let row_bytes = self.surface.width * 4;
            pixels.resize(row_bytes * self.surface.height, 0);
            for (row, dst) in pixels.chunks_exact_mut(row_bytes).enumerate() {
                std::ptr::copy_nonoverlapping(
                    mapped.pData.cast::<u8>().add(row * stride),
                    dst.as_mut_ptr(),
                    dst.len(),
                );
            }
            self.context.Unmap(&self.staging, 0);
            if self.pointer.Visible.as_bool() {
                self.surface
                    .draw_pointer(pixels, self.pointer.Position, &self.shape, &self.bitmap);
            }
            Ok(true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn desktop_discovery() -> Result<()> {
        crate::display::set_thread_dpi_awareness()?;
        let selected = discover(None, None, &crate::Session::default())?.monitor;
        let index = if selected.primary() { 1 } else { 2 };
        assert_eq!(
            discover(Some(index), None, &crate::Session::default())?
                .monitor
                .number,
            selected.number
        );
        Ok(())
    }

    #[test]
    fn monitor_selection() {
        let primary = Monitor {
            number: 7,
            bounds: RECT::default(),
        };
        let secondary = Monitor {
            number: 38,
            bounds: RECT {
                left: -1920,
                ..Default::default()
            },
        };
        let monitors = [primary, secondary];
        assert_eq!(select(&monitors, None).unwrap(), 1);
        assert_eq!(select(&monitors, Some(1)).unwrap(), 0);
        assert_eq!(select(&monitors, Some(2)).unwrap(), 1);
        assert_eq!(select(&monitors, Some(38)).unwrap(), 1);
        assert_eq!(select(&[primary], None).unwrap(), 0);
        assert!(select(&monitors, Some(3)).is_err());
        assert!(select(&[], None).is_err());
    }
}
