use crate::{Result, frame::Frame};
use ::openh264::{OpenH264API, encoder::*, formats::YUVSlices};
pub fn open(rate: super::Rate) -> Result<Encoder> {
    let config = EncoderConfig::new()
        .profile(Profile::Baseline)
        .rate_control_mode(RateControlMode::Bitrate)
        .skip_frames(true)
        .bitrate(BitRate::from_bps(rate.bps))
        .max_frame_rate(FrameRate::from_hz(rate.fps as f32))
        .intra_frame_period(IntraFramePeriod::from_num_frames(rate.fps));
    Ok(Encoder::with_api_config(
        OpenH264API::from_source(),
        config,
    )?)
}
pub fn encode(encoder: &mut Encoder, frame: &Frame) -> Result<Vec<u8>> {
    let (w, h) = (frame.width, frame.height);
    let (y, uv) = frame.yuv.split_at(w * h);
    let (u, v) = uv.split_at(w * h / 4);
    Ok(encoder
        .encode(&YUVSlices::new((y, u, v), (w, h), (w, w / 2, w / 2)))?
        .to_vec())
}
