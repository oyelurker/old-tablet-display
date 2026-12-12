use crate::{Result, frame::Surface};
use windows::{
    Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::*},
    core::Interface,
};

pub struct Capture {
    duplication: IDXGIOutputDuplication,
    context: ID3D11DeviceContext,
    staging: ID3D11Texture2D,
    pub surface: Surface,
    staged: bool,
    pointer: DXGI_OUTDUPL_POINTER_POSITION,
    shape: DXGI_OUTDUPL_POINTER_SHAPE_INFO,
    bitmap: Vec<u8>,
}
impl Capture {
    pub fn open(request: Option<u32>) -> Result<Self> {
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
                    let name = String::from_utf16_lossy(&desc.DeviceName);
                    let number = name
                        .trim_end_matches('\0')
                        .trim_start_matches(r"\\.\DISPLAY")
                        .parse::<u32>()?;
                    outputs.push((number, adapter.clone(), output));
                }
            }
            outputs.sort_by_key(|v| match v.0 {
                2 => 0,
                1 => 1,
                n => n,
            });
            let (number, adapter, output) = outputs
                .into_iter()
                .find(|v| request.is_none_or(|n| n == v.0))
                .ok_or("monitor unavailable")?;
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
            eprintln!("DISPLAY{number}: {}x{}", mode.Width, mode.Height);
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
