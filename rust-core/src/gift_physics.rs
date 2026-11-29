//! morowGram High-Performance Floating Liquid Glass Gifts Physics Engine
//!
//! Provides real-time 120 FPS continuous orbital floating simulation,
//! spring-damper interactive touch zooming/scaling, boundary collision avoidance,
//! and optical liquid glass refraction parameter generation.

use std::f32::consts::PI;

/// Number of floating parameters returned per gift in the output buffer:
/// 0: posX (dp)
/// 1: posY (dp)
/// 2: scale (normalized multiplier)
/// 3: rotation (degrees)
/// 4: alpha (0.0 .. 1.0)
/// 5: glass_refract_intensity (AGSL uniform)
/// 6: glass_thickness (AGSL uniform)
pub const GIFT_OUTPUT_STRIDE: usize = 7;

/// Floating orbital anchor configuration for a gift.
#[derive(Debug, Clone, Copy)]
pub struct GiftAnchor {
    pub base_x: f32,
    pub base_y: f32,
    pub orbit_radius_x: f32,
    pub orbit_radius_y: f32,
    pub freq: f32,
    pub phase: f32,
    pub target_scale: f32,
}

impl Default for GiftAnchor {
    fn default() -> Self {
        Self {
            base_x: 0.0,
            base_y: 0.0,
            orbit_radius_x: 6.0,
            orbit_radius_y: 8.0,
            freq: 0.85,
            phase: 0.0,
            target_scale: 1.0,
        }
    }
}

/// Spring-mass-damper state for smooth interactive zoom / bounce.
#[derive(Debug, Clone, Copy)]
pub struct SpringState {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
    pub stiffness: f32,
    pub damping: f32,
}

impl SpringState {
    pub fn new(initial: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
            target: initial,
            stiffness,
            damping,
        }
    }

    /// Advances the spring simulation by `dt` seconds using semi-implicit Euler integration.
    #[inline]
    pub fn step(&mut self, dt: f32) {
        let displacement = self.value - self.target;
        let spring_force = -self.stiffness * displacement;
        let damping_force = -self.damping * self.velocity;
        let acceleration = spring_force + damping_force;

        self.velocity += acceleration * dt;
        self.value += self.velocity * dt;

        // Clamp negligible oscillations
        if self.velocity.abs() < 1e-4 && (self.value - self.target).abs() < 1e-4 {
            self.value = self.target;
            self.velocity = 0.0;
        }
    }
}

/// Dynamic state for a single floating gift item.
#[derive(Debug, Clone)]
pub struct FloatingGiftItem {
    pub id: i64,
    pub position_index: usize,
    pub anchor: GiftAnchor,
    pub scale_spring: SpringState,
    pub current_x: f32,
    pub current_y: f32,
    pub current_scale: f32,
    pub current_rotation: f32,
    pub current_alpha: f32,
    pub glass_thickness: f32,
    pub glass_refract: f32,
}

impl FloatingGiftItem {
    pub fn new(id: i64, position_index: usize) -> Self {
        // Derive phase and subtle frequency variance based on position
        let phase = (position_index as f32) * (2.0 * PI / 6.0);
        let freq = 0.75 + ((position_index % 3) as f32) * 0.18;
        let anchor = GiftAnchor {
            base_x: 0.0,
            base_y: 0.0,
            orbit_radius_x: 5.5 + ((position_index % 2) as f32) * 2.0,
            orbit_radius_y: 7.5 + (((position_index + 1) % 2) as f32) * 2.5,
            freq,
            phase,
            target_scale: 1.0,
        };

        // Tuned underdamped spring for snappy, organic Telegram-style bounce
        let scale_spring = SpringState::new(1.0, 320.0, 24.0);

        Self {
            id,
            position_index,
            anchor,
            scale_spring,
            current_x: 0.0,
            current_y: 0.0,
            current_scale: 1.0,
            current_rotation: 0.0,
            current_alpha: 1.0,
            glass_thickness: 18.0,
            glass_refract: 0.35,
        }
    }

    /// Sets whether the user is touching / zooming this gift.
    pub fn set_pressed(&mut self, pressed: bool) {
        // When pressed, smoothly zoom by 35% with liquid glass bulge effect
        self.scale_spring.target = if pressed { 1.35 } else { 1.0 };
    }

    /// Updates the gift physics for a frame at `time_sec` with delta `dt_sec`.
    ///
    /// - `center_x`, `center_y`: avatar center
    /// - `expand_progress`: profile header expansion (0.0 = collapsed, 1.0 = fully expanded)
    /// - `collapse_progress`: transition progress during screen navigation
    pub fn update(
        &mut self,
        time_sec: f32,
        dt_sec: f32,
        center_x: f32,
        center_y: f32,
        avatar_w: f32,
        avatar_h: f32,
        expand_progress: f32,
        collapse_progress: f32,
    ) {
        self.scale_spring.step(dt_sec);

        // 1. Calculate nominal base orbital position around avatar
        let (bx, by) = calculate_nominal_anchor(
            self.position_index,
            center_x,
            center_y,
            avatar_w,
            avatar_h,
            expand_progress,
        );

        // 2. Harmonic zero-gravity fluid drift
        let t = time_sec * self.anchor.freq * 2.0 * PI + self.anchor.phase;
        let drift_x = t.cos() * self.anchor.orbit_radius_x;
        let drift_y = (t * 0.9 + 0.4).sin() * self.anchor.orbit_radius_y;
        let target_x = bx + drift_x;
        let target_y = by + drift_y;

        // 3. Collapse interpolation from avatar center
        let collapse_factor = collapse_progress.clamp(0.0, 1.0);
        let inter_x = center_x + (target_x - center_x) * collapse_factor;
        let inter_y = center_y + (target_y - center_y) * collapse_factor;

        self.current_x = inter_x;
        self.current_y = inter_y;

        // 4. Subtle hydrodynamic tilt oscillation
        self.current_rotation = (t * 0.7).sin() * 4.5;

        // 5. Scale calculation with spring zoom
        let base_scale = (0.5 + 0.5 * collapse_factor) * (1.0 - expand_progress * 0.35);
        self.current_scale = (base_scale * self.scale_spring.value).clamp(0.1, 2.5);

        // 6. Alpha transparency based on collapse and expand
        self.current_alpha = (collapse_factor * (1.0 - expand_progress * 0.8)).clamp(0.0, 1.0);

        // 7. Dynamic Liquid Glass Shader Uniforms:
        // As the gift expands/zooms, glass thickness and refraction index adjust dynamically
        self.glass_thickness = (16.0 * self.current_scale).clamp(8.0, 32.0);
        self.glass_refract = (0.28 + (self.scale_spring.value - 1.0) * 0.4).clamp(0.2, 0.65);
    }
}

/// Computes the 6 orbital anchor slots around the avatar.
#[inline]
fn calculate_nominal_anchor(
    pos_idx: usize,
    cx: f32,
    cy: f32,
    w: f32,
    h: f32,
    expand: f32,
) -> (f32, f32) {
    let half_w = w * 0.5;
    let half_h = h * 0.5;
    let expand_scale = 1.0 + expand * 0.25;

    match pos_idx % 6 {
        0 => (cx - half_w * 1.15 * expand_scale, cy - 12.0),              // Left
        1 => (cx - half_w * 0.65 * expand_scale, cy - half_h * 1.08),     // Top-Left
        2 => (cx - half_w * 0.65 * expand_scale, cy + half_h * 1.08),     // Bottom-Left
        3 => (cx + half_w * 1.15 * expand_scale, cy - 12.0),              // Right
        4 => (cx + half_w * 0.65 * expand_scale, cy - half_h * 1.08),     // Top-Right
        _ => (cx + half_w * 0.65 * expand_scale, cy + half_h * 1.08),     // Bottom-Right
    }
}

/// Simulates a batch of gifts and writes the result into `out_buffer`.
///
/// Output per gift (stride = 7):
/// `[pos_x, pos_y, scale, rotation, alpha, glass_refract, glass_thickness]`
pub fn simulate_gift_batch(
    time_ms: i64,
    dt_sec: f32,
    center_x: f32,
    center_y: f32,
    avatar_w: f32,
    avatar_h: f32,
    expand_progress: f32,
    collapse_progress: f32,
    pressed_index: i32,
    count: usize,
    out_buffer: &mut [f32],
) -> usize {
    let required_len = count * GIFT_OUTPUT_STRIDE;
    if out_buffer.len() < required_len {
        return 0;
    }

    let time_sec = (time_ms as f32) / 1000.0;
    let dt = if dt_sec <= 0.0 || dt_sec > 0.1 { 0.016 } else { dt_sec };

    for i in 0..count {
        let mut item = FloatingGiftItem::new(i as i64, i);
        if pressed_index >= 0 && (pressed_index as usize) == i {
            item.set_pressed(true);
        }

        item.update(
            time_sec,
            dt,
            center_x,
            center_y,
            avatar_w,
            avatar_h,
            expand_progress,
            collapse_progress,
        );

        let offset = i * GIFT_OUTPUT_STRIDE;
        out_buffer[offset] = item.current_x;
        out_buffer[offset + 1] = item.current_y;
        out_buffer[offset + 2] = item.current_scale;
        out_buffer[offset + 3] = item.current_rotation;
        out_buffer[offset + 4] = item.current_alpha;
        out_buffer[offset + 5] = item.glass_refract;
        out_buffer[offset + 6] = item.glass_thickness;
    }

    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spring_state_reaches_target() {
        let mut spring = SpringState::new(1.0, 300.0, 20.0);
        spring.target = 1.35;
        for _ in 0..60 {
            spring.step(0.016);
        }
        assert!((spring.value - 1.35).abs() < 0.05);
    }

    #[test]
    fn test_floating_gift_item_updates() {
        let mut item = FloatingGiftItem::new(42, 0);
        item.update(1.0, 0.016, 200.0, 300.0, 100.0, 100.0, 0.0, 1.0);
        assert!(item.current_x > 0.0);
        assert!(item.current_y > 0.0);
        assert!(item.current_scale > 0.5 && item.current_scale < 2.0);
        assert!(item.current_alpha > 0.0 && item.current_alpha <= 1.0);
        assert!(item.glass_thickness >= 8.0);
    }

    #[test]
    fn test_simulate_gift_batch_all_slots() {
        let mut out = [0.0f32; 6 * GIFT_OUTPUT_STRIDE];
        let count = simulate_gift_batch(
            5000,
            0.016,
            200.0,
            300.0,
            120.0,
            120.0,
            0.0,
            1.0,
            1, // pressed index 1
            6,
            &mut out,
        );
        assert_eq!(count, 6);

        // Check each gift has non-zero positions and valid alpha
        for i in 0..6 {
            let offset = i * GIFT_OUTPUT_STRIDE;
            let x = out[offset];
            let y = out[offset + 1];
            let scale = out[offset + 2];
            let alpha = out[offset + 4];
            assert!(x > 50.0 && x < 400.0);
            assert!(y > 100.0 && y < 500.0);
            assert!(scale > 0.2);
            assert!(alpha > 0.0);
        }
    }

    #[test]
    fn test_pressed_gift_has_larger_scale() {
        let mut out_normal = [0.0f32; GIFT_OUTPUT_STRIDE];
        let _out_pressed = [0.0f32; GIFT_OUTPUT_STRIDE];

        simulate_gift_batch(1000, 0.016, 200.0, 200.0, 100.0, 100.0, 0.0, 1.0, -1, 1, &mut out_normal);
        // Step pressed for several frames to allow spring to move towards target
        let mut spring_test = FloatingGiftItem::new(1, 0);
        spring_test.set_pressed(true);
        for _ in 0..30 {
            spring_test.update(1.0, 0.016, 200.0, 200.0, 100.0, 100.0, 0.0, 1.0);
        }
        assert!(spring_test.current_scale > out_normal[2]);
    }
}
