//! Theme and ARGB color math helpers for `MorowLogoHeaderView` and morowGram themes.

/// Threshold on WCAG relative luminance below which a color is considered dark.
const DARK_LUMINANCE_THRESHOLD: f32 = 0.5;

/// Clamps `v` into `[0.0, 1.0]`, treating `NaN` as `0.0`.
#[inline]
fn clamp_unit(v: f32) -> f32 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(0.0, 1.0)
    }
}

/// Unpacks a 32-bit `0xAARRGGBB` color into `(a, r, g, b)` byte components.
#[inline]
fn unpack_argb(argb: u32) -> (u8, u8, u8, u8) {
    (
        ((argb >> 24) & 0xFF) as u8,
        ((argb >> 16) & 0xFF) as u8,
        ((argb >> 8) & 0xFF) as u8,
        (argb & 0xFF) as u8,
    )
}

/// Packs `(a, r, g, b)` byte components into a 32-bit `0xAARRGGBB` color.
#[inline]
fn pack_argb(a: u8, r: u8, g: u8, b: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

/// Linearly interpolates a single 8-bit channel from `c1` to `c2` at `t` in `[0.0, 1.0]`.
#[inline]
fn lerp_channel(c1: u8, c2: u8, t: f32) -> u8 {
    let v = c1 as f32 + (c2 as f32 - c1 as f32) * t;
    v.round().clamp(0.0, 255.0) as u8
}

/// Converts an 8-bit sRGB channel value to linear-light `[0.0, 1.0]` per IEC 61966-2-1 / WCAG 2.1.
#[inline]
fn linearize_srgb_channel(channel: u8) -> f32 {
    let v = channel as f32 / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Linearly blends two `0xAARRGGBB` colors according to `ratio` (clamped to `[0.0, 1.0]`).
///
/// `ratio <= 0.0` (or `NaN`) returns `c1`; `ratio >= 1.0` returns `c2`.
pub fn blend_argb(c1: u32, c2: u32, ratio: f32) -> u32 {
    let t = clamp_unit(ratio);
    let (a1, r1, g1, b1) = unpack_argb(c1);
    let (a2, r2, g2, b2) = unpack_argb(c2);
    pack_argb(
        lerp_channel(a1, a2, t),
        lerp_channel(r1, r2, t),
        lerp_channel(g1, g2, t),
        lerp_channel(b1, b2, t),
    )
}

/// Computes the WCAG 2.1 relative luminance in `[0.0, 1.0]` of an `0xAARRGGBB` color (ignoring alpha).
pub fn relative_luminance(argb: u32) -> f32 {
    let (_, r, g, b) = unpack_argb(argb);
    let lum = 0.2126 * linearize_srgb_channel(r)
        + 0.7152 * linearize_srgb_channel(g)
        + 0.0722 * linearize_srgb_channel(b);
    lum.clamp(0.0, 1.0)
}

/// Returns `true` if `argb` has relative luminance below the dark-color threshold (`0.5`).
pub fn is_dark_color(argb: u32) -> bool {
    relative_luminance(argb) < DARK_LUMINANCE_THRESHOLD
}

/// Derives an ambient glow `0xAARRGGBB` color from `accent_argb` and `intensity` (clamped to `[0.0, 1.0]`).
///
/// The RGB channels are subtly lifted toward white (more strongly for dark accents so the glow
/// remains luminous against dark surfaces), while the output alpha scales linearly with `intensity`.
/// If `accent_argb` has a zero alpha byte (e.g. a bare `0x00RRGGBB` literal), full `0xFF` base alpha
/// is assumed before scaling by `intensity`.
pub fn derive_accent_glow(accent_argb: u32, intensity: f32) -> u32 {
    let t = clamp_unit(intensity);
    let (a, _, _, _) = unpack_argb(accent_argb);
    let base_alpha = if a == 0 { 255.0 } else { a as f32 };
    let out_alpha = (base_alpha * t).round().clamp(0.0, 255.0) as u8;

    let lift_factor = if is_dark_color(accent_argb) {
        0.25 * t
    } else {
        0.10 * t
    };
    let lifted_rgb = blend_argb(accent_argb | 0xFF00_0000, 0xFFFF_FFFF, lift_factor);
    let (_, r, g, b) = unpack_argb(lifted_rgb);
    pack_argb(out_alpha, r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_blend_argb_endpoints_and_clamping() {
        let c1 = 0xFF0A_6CFF;
        let c2 = 0x8016_68E3;
        assert_eq!(blend_argb(c1, c2, 0.0), c1);
        assert_eq!(blend_argb(c1, c2, 1.0), c2);
        assert_eq!(blend_argb(c1, c2, -0.5), c1);
        assert_eq!(blend_argb(c1, c2, 2.5), c2);
        assert_eq!(blend_argb(c1, c2, f32::NAN), c1);
        assert_eq!(blend_argb(c1, c1, 0.37), c1);
    }

    #[test]
    fn test_blend_argb_midpoint() {
        assert_eq!(blend_argb(0x0000_0000, 0xFFFF_FFFF, 0.5), 0x8080_8080);
        assert_eq!(blend_argb(0xFF00_00FF, 0xFFFF_0000, 0.5), 0xFF80_0080);
        let q = blend_argb(0xFF00_0000, 0xFF00_00C8, 0.25);
        assert_eq!(q, 0xFF00_0032);
    }

    #[test]
    fn test_relative_luminance_primaries_and_alpha_invariance() {
        assert!((relative_luminance(0xFF00_0000) - 0.0).abs() < 1e-6);
        assert!((relative_luminance(0xFFFF_FFFF) - 1.0).abs() < 1e-6);
        assert!((relative_luminance(0x00FF_FFFF) - 1.0).abs() < 1e-6);
        assert!((relative_luminance(0xFFFF_0000) - 0.2126).abs() < 1e-4);
        assert!((relative_luminance(0xFF00_FF00) - 0.7152).abs() < 1e-4);
        assert!((relative_luminance(0xFF00_00FF) - 0.0722).abs() < 1e-4);

        // Low-value sRGB linear segment (channel <= 10 uses v / 12.92).
        let dark_lum = relative_luminance(0xFF0A_0A0A);
        let expected_linear = (10.0 / 255.0) / 12.92;
        assert!((dark_lum - expected_linear).abs() < 1e-6);
    }

    #[test]
    fn test_is_dark_color_classification() {
        assert!(is_dark_color(0xFF00_0000));
        assert!(is_dark_color(0xFF16_68E3)); // morowGram primary blue
        assert!(is_dark_color(0xFF00_3299)); // morowGram deep blue
        assert!(is_dark_color(0xFF80_8080)); // perceptual mid-gray (~0.216 lum)
        assert!(!is_dark_color(0xFFFF_FFFF));
        assert!(!is_dark_color(0xFF00_FF00));
        assert!(!is_dark_color(0xFFFF_FF00));
        assert!(!is_dark_color(0xFFCE_CECE)); // light gray (~0.617 lum)
    }

    #[test]
    fn test_derive_accent_glow_intensity_and_bounds() {
        let accent = 0xFF16_68E3;

        let zero_glow = derive_accent_glow(accent, 0.0);
        assert_eq!(zero_glow >> 24, 0);
        assert_eq!(zero_glow, 0x0016_68E3);

        let neg_glow = derive_accent_glow(accent, -1.0);
        assert_eq!(neg_glow, zero_glow);

        let nan_glow = derive_accent_glow(accent, f32::NAN);
        assert_eq!(nan_glow, zero_glow);

        let low_glow = derive_accent_glow(accent, 0.25);
        let high_glow = derive_accent_glow(accent, 0.75);
        let full_glow = derive_accent_glow(accent, 1.0);
        let over_glow = derive_accent_glow(accent, 2.0);

        assert_eq!(full_glow, over_glow);
        assert_eq!(full_glow >> 24, 255);
        assert!((low_glow >> 24) < (high_glow >> 24));
        assert!((high_glow >> 24) < (full_glow >> 24));

        // Glow preserves blue dominance and increases luminance as intensity rises.
        let (_, r, g, b) = unpack_argb(full_glow);
        assert!(b > g && g > r);
        assert!(relative_luminance(full_glow) > relative_luminance(accent));
    }

    #[test]
    fn test_derive_accent_glow_handles_bare_rgb_and_translucent_and_light() {
        // Bare 24-bit RGB literal (alpha == 0) should still produce visible glow.
        let from_bare = derive_accent_glow(0x0016_68E3, 0.5);
        let from_opaque = derive_accent_glow(0xFF16_68E3, 0.5);
        assert_eq!(from_bare, from_opaque);
        assert_eq!(from_bare >> 24, 128);

        // Translucent accent scales its existing alpha.
        let translucent = derive_accent_glow(0x8016_68E3, 0.5);
        assert_eq!(translucent >> 24, 64);

        // Darkest black still lifts to a non-black glow when intensity > 0.
        let black_glow = derive_accent_glow(0xFF00_0000, 1.0);
        assert_ne!(black_glow & 0x00FF_FFFF, 0);

        // Light accent lifts gently and remains light.
        let light_glow = derive_accent_glow(0xFFFF_FF80, 0.5);
        assert!(!is_dark_color(light_glow));
        assert_eq!(light_glow >> 24, 128);
    }
}
