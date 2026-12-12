use crate::Result;
use windows::{
    Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::*},
    core::Interface,
};

pub struct Capture {
    duplication: IDXGIOutputDuplication,
    context: ID3D11DeviceContext,
    staging: ID3D11Texture2D,
    pub width: usize,
    pub height: usize,
    pub rotation: i32,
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
                width: mode.Width as usize,
                height: mode.Height as usize,
                rotation: desc.Rotation.0,
            })
        }
    }

    pub fn grab(&self, pixels: &mut Vec<u8>) -> Result<bool> {
        unsafe {
            let mut resource = None;
            let mut info = Default::default();
            if let Err(e) = self
                .duplication
                .AcquireNextFrame(100, &mut info, &mut resource)
            {
                if e.code() == DXGI_ERROR_WAIT_TIMEOUT {
                    return Ok(false);
                }
                return Err(e.into());
            }
            let texture = resource.unwrap().cast::<ID3D11Texture2D>();
            if let Ok(source) = &texture {
                self.context.CopyResource(&self.staging, source);
            }
            self.duplication.ReleaseFrame()?;
            texture?;
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let stride = mapped.RowPitch as usize;
            pixels.resize(self.width * self.height * 4, 0);
            for (row, dst) in pixels.chunks_exact_mut(self.width * 4).enumerate() {
                std::ptr::copy_nonoverlapping(
                    mapped.pData.cast::<u8>().add(row * stride),
                    dst.as_mut_ptr(),
                    dst.len(),
                );
            }
            self.context.Unmap(&self.staging, 0);
            Ok(true)
        }
    }
}
