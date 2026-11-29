//! High-performance image and preview pixel manipulation helpers for RGBA8888 buffers.
//!
//! Designed with cache-friendly sequential memory access patterns and fixed-point
//! integer arithmetic so LLVM can auto-vectorize loops cleanly to ARM NEON / x86 SIMD
//! without requiring `unsafe` intrinsics.

/// Applies a two-pass separable box blur (horizontal then vertical) in-place on an
/// RGBA8888 pixel buffer.
///
/// Uses a `O(width * height)` sliding accumulator in both passes. The vertical pass
/// iterates in row-major order over a single-row `u32` accumulator buffer to preserve
/// sequential cache locality.
///
/// If `width == 0`, `height == 0`, `radius == 0`, or `pixels.len() < width * height * 4`
/// (including arithmetic overflow), the function returns without modifying `pixels`.
/// Any trailing bytes beyond `width * height * 4` are left untouched.
pub fn fast_box_blur_rgba(pixels: &mut [u8], width: usize, height: usize, radius: usize) {
    if width == 0 || height == 0 || radius == 0 {
        return;
    }

    let Some(total_pixels) = width.checked_mul(height) else {
        return;
    };
    let Some(byte_len) = total_pixels.checked_mul(4) else {
        return;
    };
    if pixels.len() < byte_len {
        return;
    }

    let buf = &mut pixels[..byte_len];
    let row_bytes = width * 4;
    let mut temp = vec![0u8; byte_len];

    blur_horizontal(buf, &mut temp, width, row_bytes, radius);
    blur_vertical(&temp, buf, height, row_bytes, radius);
}

/// Horizontal sliding-accumulator box blur pass (`src` -> `dst`).
fn blur_horizontal(src: &[u8], dst: &mut [u8], width: usize, row_bytes: usize, radius: usize) {
    let init_end = radius.min(width - 1);
    let init_count = (init_end + 1) as u32;

    for (in_row, out_row) in src
        .chunks_exact(row_bytes)
        .zip(dst.chunks_exact_mut(row_bytes))
    {
        let mut sr = 0u32;
        let mut sg = 0u32;
        let mut sb = 0u32;
        let mut sa = 0u32;

        for px in in_row[..(init_end + 1) * 4].chunks_exact(4) {
            sr += px[0] as u32;
            sg += px[1] as u32;
            sb += px[2] as u32;
            sa += px[3] as u32;
        }

        let mut count = init_count;
        for (x, out_px) in out_row.chunks_exact_mut(4).enumerate() {
            let half = count >> 1;
            out_px[0] = ((sr + half) / count) as u8;
            out_px[1] = ((sg + half) / count) as u8;
            out_px[2] = ((sb + half) / count) as u8;
            out_px[3] = ((sa + half) / count) as u8;

            if x + 1 < width {
                if x >= radius {
                    let sub_off = (x - radius) * 4;
                    sr -= in_row[sub_off] as u32;
                    sg -= in_row[sub_off + 1] as u32;
                    sb -= in_row[sub_off + 2] as u32;
                    sa -= in_row[sub_off + 3] as u32;
                    count -= 1;
                }
                if let Some(add_x) = x.checked_add(radius).and_then(|v| v.checked_add(1)) {
                    if add_x < width {
                        let add_off = add_x * 4;
                        sr += in_row[add_off] as u32;
                        sg += in_row[add_off + 1] as u32;
                        sb += in_row[add_off + 2] as u32;
                        sa += in_row[add_off + 3] as u32;
                        count += 1;
                    }
                }
            }
        }
    }
}

/// Vertical sliding-accumulator box blur pass (`src` -> `dst`) in row-major order.
fn blur_vertical(src: &[u8], dst: &mut [u8], height: usize, row_bytes: usize, radius: usize) {
    let mut acc = vec![0u32; row_bytes];
    let init_rows = radius.min(height - 1) + 1;

    for row in src[..init_rows * row_bytes].chunks_exact(row_bytes) {
        for (a, &p) in acc.iter_mut().zip(row.iter()) {
            *a += p as u32;
        }
    }

    let mut count = init_rows as u32;
    for (y, out_row) in dst.chunks_exact_mut(row_bytes).enumerate() {
        let half = count >> 1;
        for (out, &sum) in out_row.iter_mut().zip(acc.iter()) {
            *out = ((sum + half) / count) as u8;
        }

        if y + 1 < height {
            if y >= radius {
                let sub_y = y - radius;
                let sub_row = &src[sub_y * row_bytes..(sub_y + 1) * row_bytes];
                for (a, &p) in acc.iter_mut().zip(sub_row.iter()) {
                    *a -= p as u32;
                }
                count -= 1;
            }
            if let Some(add_y) = y.checked_add(radius).and_then(|v| v.checked_add(1)) {
                if add_y < height {
                    let add_row = &src[add_y * row_bytes..(add_y + 1) * row_bytes];
                    for (a, &p) in acc.iter_mut().zip(add_row.iter()) {
                        *a += p as u32;
                    }
                    count += 1;
                }
            }
        }
    }
}

/// Desaturates an RGBA8888 buffer in-place by `amount` (clamped to `[0.0, 1.0]`,
/// with `NaN` treated as `0.0`).
///
/// Uses the WCAG / BT.709 luminance weights (`0.2126 * R + 0.7152 * G + 0.0722 * B`)
/// in Q16 fixed-point arithmetic (`13933 + 46871 + 4732 = 65536`) so neutral grays are
/// preserved identically. The alpha channel and any trailing `< 4` bytes are preserved.
pub fn fast_desaturate_rgba(pixels: &mut [u8], amount: f32) {
    let t = if amount.is_nan() {
        0.0
    } else {
        amount.clamp(0.0, 1.0)
    };
    if t == 0.0 {
        return;
    }

    let t_q16 = ((t * 65536.0 + 0.5) as u32).min(65536);
    let inv_q16 = 65536 - t_q16;

    for px in pixels.chunks_exact_mut(4) {
        let r = px[0] as u32;
        let g = px[1] as u32;
        let b = px[2] as u32;

        // WCAG / BT.709 coefficients in Q16: 0.2126*65536, 0.7152*65536, 0.0722*65536
        let lum = (13_933 * r + 46_871 * g + 4_732 * b + 32_768) >> 16;

        px[0] = ((r * inv_q16 + lum * t_q16 + 32_768) >> 16) as u8;
        px[1] = ((g * inv_q16 + lum * t_q16 + 32_768) >> 16) as u8;
        px[2] = ((b * inv_q16 + lum * t_q16 + 32_768) >> 16) as u8;
    }
}

/// Computes `(c * a + 127) / 255` without integer division, exact for all `u8` inputs.
#[inline(always)]
fn mul_div255_round(c: u8, a: u8) -> u8 {
    let tmp = c as u32 * a as u32 + 128;
    ((tmp + (tmp >> 8)) >> 8) as u8
}

/// Premultiplies the R, G, and B channels of an RGBA8888 buffer by each pixel's alpha
/// channel in-place (`channel = round(channel * alpha / 255)`).
///
/// The alpha channel and any trailing `< 4` bytes are left unchanged.
pub fn fast_premultiply_alpha(pixels: &mut [u8]) {
    for px in pixels.chunks_exact_mut(4) {
        let a = px[3];
        px[0] = mul_div255_round(px[0], a);
        px[1] = mul_div255_round(px[1], a);
        px[2] = mul_div255_round(px[2], a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference_box_blur(pixels: &[u8], width: usize, height: usize, radius: usize) -> Vec<u8> {
        let mut temp = vec![0u8; width * height * 4];
        for y in 0..height {
            for x in 0..width {
                let x0 = x.saturating_sub(radius);
                let x1 = x.saturating_add(radius).min(width - 1);
                let count = (x1 - x0 + 1) as u32;
                let half = count >> 1;
                let mut sums = [0u32; 4];
                for ix in x0..=x1 {
                    let off = (y * width + ix) * 4;
                    for c in 0..4 {
                        sums[c] += pixels[off + c] as u32;
                    }
                }
                let out = (y * width + x) * 4;
                for c in 0..4 {
                    temp[out + c] = ((sums[c] + half) / count) as u8;
                }
            }
        }

        let mut out_buf = vec![0u8; width * height * 4];
        for y in 0..height {
            for x in 0..width {
                let y0 = y.saturating_sub(radius);
                let y1 = y.saturating_add(radius).min(height - 1);
                let count = (y1 - y0 + 1) as u32;
                let half = count >> 1;
                let mut sums = [0u32; 4];
                for iy in y0..=y1 {
                    let off = (iy * width + x) * 4;
                    for c in 0..4 {
                        sums[c] += temp[off + c] as u32;
                    }
                }
                let out = (y * width + x) * 4;
                for c in 0..4 {
                    out_buf[out + c] = ((sums[c] + half) / count) as u8;
                }
            }
        }
        out_buf
    }

    fn total_variation_l1(pixels: &[u8], width: usize, height: usize) -> u64 {
        let mut tv = 0u64;
        for y in 0..height {
            for x in 0..width {
                let idx = (y * width + x) * 4;
                if x + 1 < width {
                    let right = (y * width + x + 1) * 4;
                    for c in 0..3 {
                        tv += pixels[idx + c].abs_diff(pixels[right + c]) as u64;
                    }
                }
                if y + 1 < height {
                    let down = ((y + 1) * width + x) * 4;
                    for c in 0..3 {
                        tv += pixels[idx + c].abs_diff(pixels[down + c]) as u64;
                    }
                }
            }
        }
        tv
    }

    #[test]
    fn test_box_blur_bounds_and_invalid_inputs() {
        let mut empty: Vec<u8> = Vec::new();
        fast_box_blur_rgba(&mut empty, 0, 0, 2);
        fast_box_blur_rgba(&mut empty, 4, 4, 2);

        let mut data = vec![10u8, 20, 30, 40, 50, 60, 70, 80];
        let original = data.clone();

        // Zero dimensions or zero radius -> no-op.
        fast_box_blur_rgba(&mut data, 0, 2, 1);
        assert_eq!(data, original);
        fast_box_blur_rgba(&mut data, 2, 0, 1);
        assert_eq!(data, original);
        fast_box_blur_rgba(&mut data, 2, 1, 0);
        assert_eq!(data, original);

        // Undersized buffer -> no-op, no panic.
        fast_box_blur_rgba(&mut data, 2, 2, 1);
        assert_eq!(data, original);

        // Overflowing dimensions -> no-op, no panic.
        fast_box_blur_rgba(&mut data, usize::MAX, 2, 1);
        assert_eq!(data, original);

        // Oversized buffer: trailing bytes beyond width*height*4 must remain untouched.
        let mut padded = vec![0, 0, 0, 255, 200, 100, 50, 255, 0xAA, 0xBB, 0xCC];
        fast_box_blur_rgba(&mut padded, 2, 1, 1);
        assert_eq!(&padded[8..], &[0xAA, 0xBB, 0xCC]);

        // 1x1 image and huge radius -> unchanged.
        let mut single = vec![12, 34, 56, 78];
        fast_box_blur_rgba(&mut single, 1, 1, usize::MAX);
        assert_eq!(single, vec![12, 34, 56, 78]);
    }

    #[test]
    fn test_box_blur_matches_reference_various_shapes() {
        for &(w, h) in &[(1, 7), (7, 1), (5, 5), (13, 9), (16, 12)] {
            let mut base = vec![0u8; w * h * 4];
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) * 4;
                    base[i] = ((x * 37 + y * 53) % 256) as u8;
                    base[i + 1] = ((x * 91 + y * 19 + 40) % 256) as u8;
                    base[i + 2] = ((x * 13 + y * 77 + 120) % 256) as u8;
                    base[i + 3] = ((x * 29 + y * 61 + 7) % 256) as u8;
                }
            }

            for &radius in &[1, 2, 3, 10, 50] {
                let mut actual = base.clone();
                fast_box_blur_rgba(&mut actual, w, h, radius);
                let expected = reference_box_blur(&base, w, h, radius);
                assert_eq!(actual, expected, "mismatch for {w}x{h} radius={radius}");
            }
        }
    }

    #[test]
    fn test_box_blur_uniform_alpha_preservation() {
        let (w, h) = (11, 9);
        let alpha = 173u8;
        let mut pixels = vec![0u8; w * h * 4];
        for i in 0..w * h {
            pixels[i * 4] = ((i * 23) % 256) as u8;
            pixels[i * 4 + 1] = ((i * 59) % 256) as u8;
            pixels[i * 4 + 2] = ((i * 97) % 256) as u8;
            pixels[i * 4 + 3] = alpha;
        }

        fast_box_blur_rgba(&mut pixels, w, h, 3);
        for px in pixels.chunks_exact(4) {
            assert_eq!(px[3], alpha);
        }
    }

    #[test]
    fn test_box_blur_monotonicity() {
        // 1. Impulse response peak decreases monotonically with larger radius.
        let (w, h) = (17, 17);
        let mut impulse = vec![0u8; w * h * 4];
        let center = (8 * w + 8) * 4;
        impulse[center] = 255;
        impulse[center + 1] = 255;
        impulse[center + 2] = 255;
        for px in impulse.chunks_exact_mut(4) {
            px[3] = 255;
        }

        let mut prev_peak = 255u8;
        for r in [1, 2, 3, 4, 6] {
            let mut img = impulse.clone();
            fast_box_blur_rgba(&mut img, w, h, r);
            let peak = img[center];
            assert!(
                peak <= prev_peak && peak < 255,
                "expected peak to decrease monotonically: r={r}, peak={peak}, prev={prev_peak}"
            );
            prev_peak = peak;
        }

        // 2. Step edge + checkerboard total variation decreases monotonically with radius.
        let (sw, sh) = (20, 20);
        let mut pattern = vec![0u8; sw * sh * 4];
        for y in 0..sh {
            for x in 0..sw {
                let i = (y * sw + x) * 4;
                let v = if x < sw / 2 {
                    if (x + y) % 2 == 0 {
                        240
                    } else {
                        20
                    }
                } else {
                    255
                };
                pattern[i] = v;
                pattern[i + 1] = v;
                pattern[i + 2] = v;
                pattern[i + 3] = 255;
            }
        }

        let mut prev_tv = total_variation_l1(&pattern, sw, sh);
        for r in [1, 2, 4, 8] {
            let mut img = pattern.clone();
            fast_box_blur_rgba(&mut img, sw, sh, r);
            let tv = total_variation_l1(&img, sw, sh);
            assert!(
                tv <= prev_tv,
                "expected total variation to decrease monotonically: r={r}, tv={tv}, prev={prev_tv}"
            );
            prev_tv = tv;
        }
    }

    #[test]
    fn test_desaturate_bounds_alpha_and_luminance() {
        // Empty and trailing bytes untouched.
        let mut empty: Vec<u8> = Vec::new();
        fast_desaturate_rgba(&mut empty, 1.0);

        let mut trailing = vec![200, 100, 50, 77, 0xDE, 0xAD];
        fast_desaturate_rgba(&mut trailing, 1.0);
        assert_eq!(&trailing[4..], &[0xDE, 0xAD]);
        assert_eq!(trailing[3], 77);

        // NaN, <= 0.0, and >= 1.0 clamping + alpha preservation.
        let src = vec![
            255, 0, 0, 10, // pure red
            0, 255, 0, 128, // pure green
            0, 0, 255, 255, // pure blue
            123, 123, 123, 42, // neutral gray
        ];

        for &amt in &[0.0, -1.0, f32::NAN] {
            let mut buf = src.clone();
            fast_desaturate_rgba(&mut buf, amt);
            assert_eq!(buf, src);
        }

        let mut full = src.clone();
        fast_desaturate_rgba(&mut full, 1.0);
        let mut clamped = src.clone();
        fast_desaturate_rgba(&mut clamped, 2.5);
        assert_eq!(full, clamped);

        // Alpha preserved for every pixel.
        for (a, b) in src.chunks_exact(4).zip(full.chunks_exact(4)) {
            assert_eq!(a[3], b[3]);
        }

        // At amount = 1.0, R == G == B for every pixel, and WCAG order G > R > B holds.
        for px in full.chunks_exact(4) {
            assert_eq!(px[0], px[1]);
            assert_eq!(px[1], px[2]);
        }
        let lum_r = full[0];
        let lum_g = full[4];
        let lum_b = full[8];
        assert!(lum_g > lum_r && lum_r > lum_b);
        assert!(lum_r.abs_diff(54) <= 1);
        assert!(lum_g.abs_diff(182) <= 1);
        assert!(lum_b.abs_diff(18) <= 1);

        // Neutral gray is invariant.
        assert_eq!(&full[12..16], &[123, 123, 123, 42]);

        // Partial desaturation reduces chroma spread monotonically.
        let mut mid = src.clone();
        fast_desaturate_rgba(&mut mid, 0.5);
        let spread = |px: &[u8]| px[0].max(px[1]).max(px[2]) - px[0].min(px[1]).min(px[2]);
        for i in 0..4 {
            let off = i * 4;
            assert!(spread(&mid[off..off + 4]) <= spread(&src[off..off + 4]));
            assert!(spread(&full[off..off + 4]) <= spread(&mid[off..off + 4]));
            assert_eq!(mid[off + 3], src[off + 3]);
        }
    }

    #[test]
    fn test_premultiply_alpha_exact_and_bounds() {
        let mut empty: Vec<u8> = Vec::new();
        fast_premultiply_alpha(&mut empty);

        let mut buf = vec![
            200, 150, 100, 0, // alpha = 0 -> RGB become 0, alpha stays 0
            200, 150, 100, 255, // alpha = 255 -> unchanged
            255, 128, 64, 128, // semi-transparent
            0xFE, 0xED, // trailing incomplete pixel untouched
        ];
        fast_premultiply_alpha(&mut buf);

        assert_eq!(&buf[0..4], &[0, 0, 0, 0]);
        assert_eq!(&buf[4..8], &[200, 150, 100, 255]);
        assert_eq!(buf[11], 128);
        assert!(buf[8] <= buf[11] && buf[9] <= buf[11] && buf[10] <= buf[11]);
        assert_eq!(&buf[12..], &[0xFE, 0xED]);

        // Exhaustive verification of mul_div255_round against (c * a + 127) / 255.
        for a in 0u8..=255 {
            for c in 0u8..=255 {
                let mut px = [c, c, c, a];
                fast_premultiply_alpha(&mut px);
                let expected = ((c as u32 * a as u32 + 127) / 255) as u8;
                assert_eq!(px[0], expected, "c={c}, a={a}");
                assert_eq!(px[1], expected, "c={c}, a={a}");
                assert_eq!(px[2], expected, "c={c}, a={a}");
                assert_eq!(px[3], a);
            }
        }
    }
}
