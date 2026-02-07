use super::decoder::{DecoderError, RgbFrame, VideoDecoder};
use base64::{engine::general_purpose::STANDARD, Engine};

/// Generate thumbnail at given timestamp
pub fn generate_thumbnail(
    decoder: &VideoDecoder,
    timestamp_ms: f64,
    max_width: u32,
    max_height: u32,
) -> Result<RgbFrame, DecoderError> {
    let frame = decoder.get_frame_at(timestamp_ms)?;

    // Calculate thumbnail dimensions maintaining aspect ratio
    let aspect = frame.width as f32 / frame.height as f32;
    let (thumb_width, thumb_height) = if frame.width > max_width || frame.height > max_height {
        if aspect > (max_width as f32 / max_height as f32) {
            let w = max_width;
            let h = (max_width as f32 / aspect) as u32;
            (w, h)
        } else {
            let h = max_height;
            let w = (max_height as f32 * aspect) as u32;
            (w, h)
        }
    } else {
        (frame.width, frame.height)
    };

    // Simple bilinear resize
    let mut thumbnail = RgbFrame::new(thumb_width, thumb_height);
    thumbnail.timestamp_ms = frame.timestamp_ms;

    let x_ratio = frame.width as f32 / thumb_width as f32;
    let y_ratio = frame.height as f32 / thumb_height as f32;

    for y in 0..thumb_height {
        for x in 0..thumb_width {
            let src_x = (x as f32 * x_ratio) as u32;
            let src_y = (y as f32 * y_ratio) as u32;

            let src_idx = ((src_y * frame.width + src_x) * 3) as usize;
            let dst_idx = ((y * thumb_width + x) * 3) as usize;

            if src_idx + 2 < frame.data.len() && dst_idx + 2 < thumbnail.data.len() {
                thumbnail.data[dst_idx] = frame.data[src_idx];
                thumbnail.data[dst_idx + 1] = frame.data[src_idx + 1];
                thumbnail.data[dst_idx + 2] = frame.data[src_idx + 2];
            }
        }
    }

    Ok(thumbnail)
}

/// Generate thumbnails for all grains
pub fn generate_grain_thumbnails(
    decoder: &VideoDecoder,
    timestamps: &[f64],
    max_width: u32,
    max_height: u32,
) -> Vec<Option<RgbFrame>> {
    timestamps
        .iter()
        .map(|&ts| generate_thumbnail(decoder, ts, max_width, max_height).ok())
        .collect()
}

/// Encode frame to base64 PNG data URL
pub fn frame_to_data_url(frame: &RgbFrame) -> String {
    let mut png_buf = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_buf, frame.width, frame.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("PNG header");
        writer.write_image_data(&frame.data).expect("PNG data");
    }
    format!("data:image/png;base64,{}", STANDARD.encode(&png_buf))
}

/// Encode frame to PNG data URL (alias for frame_to_data_url)
pub fn frame_to_png_data_url(frame: &RgbFrame) -> String {
    frame_to_data_url(frame)
}
