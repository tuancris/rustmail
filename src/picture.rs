//! Bounded native image decoding: PNG, JPEG, GIF (first frame) and WebP.
use std::{collections::HashMap, sync::Arc};
#[derive(Debug)]
pub struct Picture {
    pub w: u32,
    pub h: u32,
    /// Premultiplied BGRA.
    pub pixels: Vec<u8>,
}
pub type Pictures = HashMap<String, Arc<Picture>>;
fn finish(w: u32, h: u32, mut pixels: Vec<u8>) -> Option<Picture> {
    if pixels.len() != w as usize * h as usize * 4 {
        return None;
    }
    for p in pixels.chunks_exact_mut(4) {
        p.swap(0, 2);
        let a = p[3] as u16;
        if a != 255 {
            for b in &mut p[..3] {
                *b = ((*b as u16 * a + 127) / 255) as u8
            }
        }
    }
    Some(Picture { w, h, pixels })
}
pub fn decode(data: &[u8], budget: usize) -> Option<Picture> {
    if data.len() > 8 * 1024 * 1024 {
        return None;
    }
    let check = |w: u32, h: u32| {
        w > 0 && h > 0 && w <= 4096 && h <= 4096 && w as usize * h as usize <= budget.min(8_388_608)
    };
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        let mut dec = png::Decoder::new(std::io::Cursor::new(data));
        dec.set_transformations(png::Transformations::normalize_to_color8());
        let mut r = dec.read_info().ok()?;
        let (w, h) = r.info().size();
        if !check(w, h) {
            return None;
        }
        let mut raw = vec![0; r.output_buffer_size()?];
        let info = r.next_frame(&mut raw).ok()?;
        use png::ColorType::*;
        let mut v = Vec::with_capacity(w as usize * h as usize * 4);
        for c in raw[..info.buffer_size()].chunks_exact(info.color_type.samples()) {
            v.extend_from_slice(&match info.color_type {
                Rgba => [c[0], c[1], c[2], c[3]],
                Rgb => [c[0], c[1], c[2], 255],
                Grayscale => [c[0], c[0], c[0], 255],
                GrayscaleAlpha => [c[0], c[0], c[0], c[1]],
                _ => return None,
            })
        }
        finish(w, h, v)
    } else if data.starts_with(&[255, 216, 255]) {
        use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
        let mut d = zune_jpeg::JpegDecoder::new_with_options(
            ZCursor::new(data),
            DecoderOptions::default()
                .set_max_width(4096)
                .set_max_height(4096)
                .jpeg_set_out_colorspace(ColorSpace::RGBA),
        );
        d.decode_headers().ok()?;
        let (w, h) = d.dimensions()?;
        if !check(w as _, h as _) {
            return None;
        }
        finish(w as _, h as _, d.decode().ok()?)
    } else if data.starts_with(b"GIF8") {
        let mut opts = gif::DecodeOptions::new();
        opts.set_color_output(gif::ColorOutput::RGBA);
        let mut d = opts.read_info(std::io::Cursor::new(data)).ok()?;
        let (w, h) = (d.width() as u32, d.height() as u32);
        if !check(w, h) {
            return None;
        }
        let mut canvas = vec![0u8; w as usize * h as usize * 4];
        let f = d.read_next_frame().ok()??;
        for y in 0..f.height as usize {
            let ty = y + f.top as usize;
            if ty >= h as usize {
                break;
            }
            for x in 0..f.width as usize {
                let tx = x + f.left as usize;
                if tx >= w as usize {
                    break;
                }
                let s = (y * f.width as usize + x) * 4;
                let t = (ty * w as usize + tx) * 4;
                if f.buffer.len() >= s + 4 && f.buffer[s + 3] > 0 {
                    canvas[t..t + 4].copy_from_slice(&f.buffer[s..s + 4])
                }
            }
        }
        finish(w, h, canvas)
    } else if data.len() > 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(data)).ok()?;
        let (w, h) = d.dimensions();
        if !check(w, h) {
            return None;
        }
        let alpha = d.has_alpha();
        let mut buf = vec![0; d.output_buffer_size()?];
        d.read_image(&mut buf).ok()?;
        let v = if alpha {
            buf
        } else {
            buf.chunks_exact(3)
                .flat_map(|c| [c[0], c[1], c[2], 255])
                .collect()
        };
        finish(w, h, v)
    } else {
        None
    }
}
pub fn images(parts: &[(String, Arc<[u8]>)]) -> Pictures {
    let mut out = Pictures::new();
    let mut budget = 12_000_000;
    for (id, bytes) in parts.iter().take(32) {
        if let Some(p) = decode(bytes, budget) {
            budget = budget.saturating_sub(p.w as usize * p.h as usize);
            out.insert(
                format!("cid:{}", id.trim().trim_matches(['<', '>'])).to_lowercase(),
                Arc::new(p),
            );
        }
    }
    out
}
pub const GOOGLE: &[u8] = include_bytes!("../packaging/icons/google.png");
pub const LOGO: &[u8] = include_bytes!("../packaging/icons/rustmail.png");
#[test]
fn bounds() {
    assert!(decode(GOOGLE, 100000).is_some());
    assert!(decode(GOOGLE, 100).is_none());
    assert!(decode(&GOOGLE[..24], 100000).is_none());
    assert!(decode(LOGO, 1_000_000).is_some());
}
#[test]
fn gif_and_webp() {
    // 1x1 transparent GIF
    let gif = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff\x21\xf9\x04\x01\x00\x00\x00\x00\x2c\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02\x44\x01\x00\x3b";
    let p = decode(gif, 100).unwrap();
    assert_eq!((p.w, p.h), (1, 1));
}
