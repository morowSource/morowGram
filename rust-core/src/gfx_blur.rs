//! gfx_blur: fast separable box-blur (3 passes ≈ Gaussian), Kawase blur, bilinear resize and
//! waveform extraction. Operates on tightly packed RGBA8888 byte buffers.

fn clamp_index(i: isize, len: usize) -> usize {
    if i < 0 {
        0
    } else if i as usize >= len {
        len - 1
    } else {
        i as usize
    }
}

fn box_blur_pass(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize, horizontal: bool) {
    if r == 0 || w == 0 || h == 0 {
        dst.copy_from_slice(src);
        return;
    }
    let line = if horizontal { w } else { h };
    let lines = if horizontal { h } else { w };
    let win = (2 * r + 1) as u32;
    let stride = if horizontal { 4 } else { w * 4 };

    for l in 0..lines {
        let base = if horizontal { l * w } else { l };
        let pos_of = |x: usize| -> usize {
            if horizontal {
                (base + x) * 4
            } else {
                (x * w + l) * 4
            }
        };
        let mut acc = [0u32; 4];
        for k in 0..=(2 * r) {
            let idx = clamp_index(k as isize - r as isize, line);
            let p = pos_of(idx);
            for c in 0..4 {
                acc[c] += src[p + c] as u32;
            }
        }
        for x in 0..line {
            let p = pos_of(x);
            for c in 0..4 {
                dst[p + c] = (acc[c] / win) as u8;
            }
            let out_idx = clamp_index(x as isize - r as isize, line);
            let in_idx = clamp_index(x as isize + r as isize + 1, line);
            let op = pos_of(out_idx);
            let ip = pos_of(in_idx);
            for c in 0..4 {
                acc[c] = acc[c] - src[op + c] as u32 + src[ip + c] as u32;
            }
        }
        let _ = stride;
    }
}

/// In-place box blur applied `passes` times (3 gives a good Gaussian approximation).
/// `radius` is clamped to keep the window inside sane bounds.
pub fn box_blur(pixels: &mut [u8], w: usize, h: usize, radius: usize, passes: usize) {
    if w == 0 || h == 0 || radius == 0 || passes == 0 {
        return;
    }
    let expected = w * h * 4;
    assert_eq!(pixels.len(), expected, "pixels length must be w*h*4");
    let r = radius.min(w.max(h));
    let mut tmp = vec![0u8; expected];
    for _ in 0..passes {
        box_blur_pass(pixels, &mut tmp, w, h, r, true);
        box_blur_pass(&tmp, pixels, w, h, r, false);
    }
}

/// Kawase dual-filter blur. Cheaper than box blur for large radii.
pub fn kawase_blur(pixels: &mut [u8], w: usize, h: usize, radius: usize) {
    if w == 0 || h == 0 || radius == 0 {
        return;
    }
    let expected = w * h * 4;
    assert_eq!(pixels.len(), expected, "pixels length must be w*h*4");
    let passes = 3usize;
    let step = (radius / passes).max(1);
    let mut tmp = vec![0u8; expected];
    for _ in 0..passes {
        for y in 0..h {
            for x in 0..w {
                let mut acc = [0u32; 4];
                let mut count = 0u32;
                for (dx, dy) in [
                    (-(step as isize), -(step as isize)),
                    (step as isize, -(step as isize)),
                    (-(step as isize), step as isize),
                    (step as isize, step as isize),
                ] {
                    let sx = clamp_index(x as isize + dx, w);
                    let sy = clamp_index(y as isize + dy, h);
                    let p = (sy * w + sx) * 4;
                    for c in 0..4 {
                        acc[c] += pixels[p + c] as u32;
                    }
                    count += 1;
                }
                let p = (y * w + x) * 4;
                for c in 0..4 {
                    tmp[p + c] = (acc[c] / count) as u8;
                }
            }
        }
        pixels.copy_from_slice(&tmp);
    }
}

/// Bilinear resize of an RGBA buffer.
pub fn resize_bilinear(src: &[u8], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u8> {
    assert_eq!(src.len(), sw * sh * 4, "src length must be sw*sh*4");
    if dw == 0 || dh == 0 {
        return Vec::new();
    }
    let mut out = vec![0u8; dw * dh * 4];
    let x_ratio = if dw > 1 {
        (sw as f32 - 1.0) / (dw as f32 - 1.0)
    } else {
        0.0
    };
    let y_ratio = if dh > 1 {
        (sh as f32 - 1.0) / (dh as f32 - 1.0)
    } else {
        0.0
    };
    for y in 0..dh {
        let sy = y as f32 * y_ratio;
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(sh - 1);
        let fy = sy - y0 as f32;
        for x in 0..dw {
            let sx = x as f32 * x_ratio;
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let fx = sx - x0 as f32;
            let p00 = (y0 * sw + x0) * 4;
            let p10 = (y0 * sw + x1) * 4;
            let p01 = (y1 * sw + x0) * 4;
            let p11 = (y1 * sw + x1) * 4;
            let o = (y * dw + x) * 4;
            for c in 0..4 {
                let top = src[p00 + c] as f32 * (1.0 - fx) + src[p10 + c] as f32 * fx;
                let bot = src[p01 + c] as f32 * (1.0 - fx) + src[p11 + c] as f32 * fx;
                out[o + c] = (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// Downsample PCM into `buckets` peak-amplitude bytes (0..=255), normalized to the loudest bucket.
pub fn waveform(samples: &[i16], buckets: usize) -> Vec<u8> {
    if buckets == 0 || samples.is_empty() {
        return Vec::new();
    }
    let per = (samples.len() + buckets - 1) / buckets;
    let mut peaks = vec![0i32; buckets];
    let mut global = 0i32;
    for (b, slot) in peaks.iter_mut().enumerate() {
        let start = b * per;
        let end = (start + per).min(samples.len());
        let mut local = 0i32;
        for &s in &samples[start..end] {
            let v = (s as i32).abs();
            if v > local {
                local = v;
            }
        }
        *slot = local;
        if local > global {
            global = local;
        }
    }
    let mut out = vec![0u8; buckets];
    if global > 0 {
        for (o, p) in out.iter_mut().zip(peaks.iter()) {
            *o = ((*p as i64 * 255) / global as i64) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uniform(w: usize, h: usize, v: u8) -> Vec<u8> {
        vec![v; w * h * 4]
    }

    #[test]
    fn uniform_stays_uniform_after_blur() {
        let mut img = uniform(16, 16, 100);
        box_blur(&mut img, 16, 16, 4, 3);
        assert!(img.iter().all(|&p| p == 100));
    }

    #[test]
    fn impulse_spreads() {
        let (w, h) = (9, 9);
        let mut img = vec![0u8; w * h * 4];
        let center = ((h / 2) * w + w / 2) * 4;
        for c in 0..4 {
            img[center + c] = 255;
        }
        box_blur(&mut img, w, h, 2, 3);
        assert!(img[center] < 255, "center should be softened");
        // Neighbouring pixels picked up energy.
        let neigh = ((h / 2) * w + w / 2 - 1) * 4;
        assert!(img[neigh] > 0);
    }

    #[test]
    fn kawase_uniform() {
        let mut img = uniform(8, 8, 50);
        kawase_blur(&mut img, 8, 8, 4);
        assert!(img.iter().all(|&p| p == 50));
    }

    #[test]
    fn resize_dimensions() {
        let src = uniform(10, 10, 200);
        let out = resize_bilinear(&src, 10, 10, 4, 6);
        assert_eq!(out.len(), 4 * 6 * 4);
        assert!(out.iter().all(|&p| p == 200));
    }

    #[test]
    fn waveform_shape() {
        let samples: Vec<i16> = (0..1000).map(|i| ((i % 100) as i16 - 50) * 10).collect();
        let wf = waveform(&samples, 50);
        assert_eq!(wf.len(), 50);
        assert_eq!(*wf.iter().max().unwrap(), 255);
    }

    #[test]
    fn waveform_empty() {
        assert!(waveform(&[], 10).is_empty());
        assert!(waveform(&[1, 2, 3], 0).is_empty());
    }
}
