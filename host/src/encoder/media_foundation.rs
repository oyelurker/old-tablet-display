use crate::{Result, frame::Frame};
use std::{
    mem::ManuallyDrop,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Media::MediaFoundation::*,
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree},
            Variant::VARIANT,
        },
    },
    core::Interface,
};

pub struct Transform {
    session: crate::Session,
    transform: IMFTransform,
    activation: Option<IMFActivate>,
    events: Option<IMFMediaEventGenerator>,
    input_ready: bool,
    index: i64,
    fps: i64,
}

impl Drop for Transform {
    fn drop(&mut self) {
        unsafe {
            if let Some(activation) = &self.activation
                && let Err(e) = activation.ShutdownObject()
            {
                self.session
                    .failure(format!("Encoder shutdown failed: {e}"));
            }
        }
    }
}

impl Transform {
    pub fn open(f: &Frame, rate: super::Rate, session: &crate::Session) -> Result<Self> {
        unsafe {
            let mut ptr = std::ptr::null_mut();
            let mut count = 0;
            let video = |subtype| MFT_REGISTER_TYPE_INFO {
                guidMajorType: MFMediaType_Video,
                guidSubtype: subtype,
            };
            MFTEnumEx(
                MFT_CATEGORY_VIDEO_ENCODER,
                MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER,
                Some(&video(MFVideoFormat_NV12)),
                Some(&video(MFVideoFormat_H264)),
                &mut ptr,
                &mut count,
            )?;
            if count == 0 {
                return Err("no hardware H.264 MFT".into());
            }
            let candidates: Vec<_> = std::slice::from_raw_parts_mut(ptr, count as usize)
                .iter_mut()
                .filter_map(Option::take)
                .collect();
            CoTaskMemFree(Some(ptr.cast()));
            for activation in candidates {
                match activation
                    .ActivateObject::<IMFTransform>()
                    .map_err(Into::into)
                    .and_then(|transform| {
                        Self::configure(transform, Some(activation.clone()), f, rate, session)
                    }) {
                    Ok(hw) => {
                        session.encoder("Media Foundation hardware");
                        return Ok(hw);
                    }
                    Err(e) => {
                        session.log(format!("MFT rejected: {e}"));
                        if let Err(e) = activation.ShutdownObject() {
                            session.log(format!("Rejected encoder shutdown failed: {e}"));
                        }
                    }
                }
            }
            Err("no compatible encoder".into())
        }
    }
    pub fn software(f: &Frame, rate: super::Rate, session: &crate::Session) -> Result<Self> {
        let transform =
            unsafe { CoCreateInstance(&CLSID_MSH264EncoderMFT, None, CLSCTX_INPROC_SERVER)? };
        Self::configure(transform, None, f, rate, session)
    }

    fn configure(
        transform: IMFTransform,
        activation: Option<IMFActivate>,
        f: &Frame,
        rate: super::Rate,
        session: &crate::Session,
    ) -> Result<Self> {
        unsafe {
            // Hardware transforms are asynchronous. The Windows software MFT
            // accepts synchronous ProcessInput/ProcessOutput calls.
            let events = if activation.is_some() {
                transform
                    .GetAttributes()?
                    .SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;
                Some(transform.cast()?)
            } else {
                None
            };
            let codec: ICodecAPI = transform.cast()?;
            codec.SetValue(&CODECAPI_AVLowLatencyMode, &VARIANT::from(true))?;
            // Baseline also forbids B slices on devices without a B-count control.
            let _ = codec.SetValue(&CODECAPI_AVEncMPVDefaultBPictureCount, &VARIANT::from(0u32));
            let _ = codec.SetValue(&CODECAPI_AVEncMPVGOPSize, &VARIANT::from(rate.fps));
            let video = |subtype| -> Result<IMFMediaType> {
                let media = MFCreateMediaType()?;
                media.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                media.SetGUID(&MF_MT_SUBTYPE, &subtype)?;
                media.SetUINT64(&MF_MT_FRAME_SIZE, (f.width as u64) << 32 | f.height as u64)?;
                media.SetUINT64(&MF_MT_FRAME_RATE, (rate.fps as u64) << 32 | 1)?;
                media.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1)?;
                media.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                Ok(media)
            };
            let output = video(MFVideoFormat_H264)?;
            output.SetUINT32(&MF_MT_AVG_BITRATE, rate.bps)?;
            output.SetUINT32(
                &MF_MT_MPEG2_PROFILE,
                eAVEncH264VProfile_ConstrainedBase.0 as u32,
            )?;
            transform.SetOutputType(0, &output, 0)?;
            transform.SetInputType(0, &video(MFVideoFormat_NV12)?, 0)?;
            transform.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            transform.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
            Ok(Self {
                session: session.clone(),
                transform,
                activation,
                events,
                input_ready: false,
                index: 0,
                fps: rate.fps as i64,
            })
        }
    }
    fn wait(&mut self, need_input: bool) -> Result<()> {
        let Some(events) = &self.events else {
            return Ok(());
        };
        let deadline = Instant::now() + Duration::from_millis(500);
        unsafe {
            while Instant::now() < deadline {
                if need_input && self.input_ready {
                    self.input_ready = false;
                    return Ok(());
                }
                match events.GetEvent(MF_EVENT_FLAG_NO_WAIT) {
                    Ok(event) => {
                        event.GetStatus()?.ok()?;
                        let kind = event.GetType()? as i32;
                        if kind == METransformNeedInput.0 {
                            self.input_ready = true
                        }
                        if kind == METransformHaveOutput.0 && !need_input {
                            return Ok(());
                        }
                    }
                    Err(e) if e.code() == MF_E_NO_EVENTS_AVAILABLE => {
                        std::thread::sleep(Duration::from_millis(1))
                    }
                    Err(e) => return Err(e.into()),
                }
            }
        }
        Err("hardware latency timeout".into())
    }
    pub fn encode(&mut self, f: &Frame) -> Result<Vec<u8>> {
        self.wait(true)?;
        unsafe {
            let size = f.yuv.len() as u32;
            let buffer = MFCreateMemoryBuffer(size)?;
            let mut ptr = std::ptr::null_mut();
            buffer.Lock(&mut ptr, None, None)?;
            let dst = std::slice::from_raw_parts_mut(ptr, size as usize);
            let n = f.width * f.height;
            dst[..n].copy_from_slice(&f.yuv[..n]);
            for i in 0..n / 4 {
                dst[n + 2 * i] = f.yuv[n + i];
                dst[n + 2 * i + 1] = f.yuv[n + n / 4 + i];
            }
            buffer.Unlock()?;
            buffer.SetCurrentLength(size)?;
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buffer)?;
            let start = self.index * 10_000_000 / self.fps;
            self.index += 1;
            sample.SetSampleTime(start)?;
            sample.SetSampleDuration(self.index * 10_000_000 / self.fps - start)?;
            self.transform.ProcessInput(0, &sample, 0)?;
            self.wait(false)?;
            let info = self.transform.GetOutputStreamInfo(0)?;
            let mut output = MFT_OUTPUT_DATA_BUFFER::default();
            if info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 == 0 {
                let sample = MFCreateSample()?;
                sample.AddBuffer(&MFCreateMemoryBuffer(info.cbSize.max(size))?)?;
                output.pSample = ManuallyDrop::new(Some(sample));
            }
            let result = self
                .transform
                .ProcessOutput(0, std::slice::from_mut(&mut output), &mut 0);
            let sample = ManuallyDrop::take(&mut output.pSample);
            ManuallyDrop::drop(&mut output.pEvents);
            result?;
            let buffer = sample
                .ok_or("missing encoded sample")?
                .ConvertToContiguousBuffer()?;
            let mut bytes = Vec::new();
            if self.index == 1 {
                let ty = self.transform.GetOutputCurrentType(0)?;
                if let Ok(len) = ty.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER) {
                    bytes.resize(len as usize, 0);
                    ty.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut bytes, None)?;
                }
            }
            let mut len = 0;
            buffer.Lock(&mut ptr, None, Some(&mut len))?;
            bytes.extend_from_slice(std::slice::from_raw_parts(ptr, len as usize));
            buffer.Unlock()?;
            Ok(bytes)
        }
    }
}
