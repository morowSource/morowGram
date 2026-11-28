/// Fast in-place box/stack blur on RGBA8888 buffer (zero-copy ByteBuffer compatible).
pub fn blur_rgba8888(buf: &mut [u8], width: usize, height: usize, radius: usize) {
    if width == 0 || height == 0 || radius == 0 {
        return;
    }
    let expected = width * height * 4;
    if buf.len() < expected {
        return;
    }
    let r = radius.min(32);
    let mut temp = vec![0u8; expected];

    // Horizontal pass
    for y in 0..height {
        let row = y * width * 4;
        for x in 0..width {
            let x0 = x.saturating_sub(r);
            let x1 = (x + r).min(width - 1);
            let count = (x1 - x0 + 1) as u32;
            let (mut sr, mut sg, mut sb, mut sa) = (0u32, 0u32, 0u32, 0u32);
            for ix in x0..=x1 {
                let idx = row + ix * 4;
                sr += buf[idx] as u32;
                sg += buf[idx + 1] as u32;
                sb += buf[idx + 2] as u32;
                sa += buf[idx + 3] as u32;
            }
            let out = row + x * 4;
            temp[out] = (sr / count) as u8;
            temp[out + 1] = (sg / count) as u8;
            temp[out + 2] = (sb / count) as u8;
            temp[out + 3] = (sa / count) as u8;
        }
    }

    // Vertical pass
    for x in 0..width {
        for y in 0..height {
            let y0 = y.saturating_sub(r);
            let y1 = (y + r).min(height - 1);
            let count = (y1 - y0 + 1) as u32;
            let (mut sr, mut sg, mut sb, mut sa) = (0u32, 0u32, 0u32, 0u32);
            for iy in y0..=y1 {
                let idx = (iy * width + x) * 4;
                sr += temp[idx] as u32;
                sg += temp[idx + 1] as u32;
                sb += temp[idx + 2] as u32;
                sa += temp[idx + 3] as u32;
            }
            let out = (y * width + x) * 4;
            buf[out] = (sr / count) as u8;
            buf[out + 1] = (sg / count) as u8;
            buf[out + 2] = (sb / count) as u8;
            buf[out + 3] = (sa / count) as u8;
        }
    }
}

/// Downsample audio waveform bars to `target_bars`.
pub fn downsample_waveform(samples: &[u8], target_bars: usize) -> Vec<u8> {
    if samples.is_empty() || target_bars == 0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(target_bars);
    for i in 0..target_bars {
        let start = i * samples.len() / target_bars;
        let end = ((i + 1) * samples.len() / target_bars).max(start + 1).min(samples.len());
        let sum: u32 = samples[start..end].iter().map(|&v| v as u32).sum();
        out.push((sum / (end - start) as u32) as u8);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_blur_rgba8888() {
        let mut img = vec![0u8; 4 * 4 * 4];
        img[0] = 255;
        img[3] = 255;
        blur_rgba8888(&mut img, 4, 4, 2);
        assert!(img[0] < 255 && img[0] > 0);
    }

    #[test]
    fn test_waveform_downsample() {
        let wf = downsample_waveform(&[10, 20, 30, 40], 2);
        assert_eq!(wf, vec![15, 35]);
    }
}
