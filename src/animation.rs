/// Animation math utilities and state machine for trajectory playback
/// and normal-mode visualization. Pure math — no rendering dependencies.

/// Triangle wave function.
///
/// Input: phase in 0.0..1.0 (wraps via rem_euclid)
/// Output: -1.0..+1.0 with linear ramp
///
/// phase 0.00 => 0.0, 0.25 => +1.0, 0.50 => 0.0, 0.75 => -1.0, 1.00 => 0.0
pub fn triangle_wave(phase: f64) -> f64 {
    let p = phase.rem_euclid(1.0);
    if p <= 0.25 {
        p * 4.0
    } else if p <= 0.75 {
        2.0 - p * 4.0
    } else {
        p * 4.0 - 4.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimationKind {
    Trajectory,
    NormalMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayDirection {
    Forward,
    Backward,
}

pub struct AnimationState {
    pub active: bool,
    pub kind: AnimationKind,
    pub direction: PlayDirection,
    pub speed: f64,
    pub phase: f64,
    pub phase_step: f64,
    pub equilibrium_positions: Option<Vec<(f64, f64, f64)>>,
    pub tick_accumulator: f64,
}

impl Default for AnimationState {
    fn default() -> Self {
        Self {
            active: false,
            kind: AnimationKind::Trajectory,
            direction: PlayDirection::Forward,
            speed: 1.0,
            phase: 0.0,
            phase_step: 1.0 / 60.0,
            equilibrium_positions: None,
            tick_accumulator: 0.0,
        }
    }
}

impl AnimationState {
    /// Increase playback speed by 1.5x, capped at 10.0.
    pub fn speed_up(&mut self) {
        self.speed = (self.speed * 1.5).min(10.0);
    }

    /// Decrease playback speed by 1.5x, floored at 0.1.
    pub fn slow_down(&mut self) {
        self.speed = (self.speed / 1.5).max(0.1);
    }

    /// Stop animation and reset all state to defaults.
    pub fn stop(&mut self) {
        *self = Self::default();
    }

    /// Advance the phase by one step (scaled by speed) and return
    /// the triangle-wave amplitude at the new phase.
    pub fn advance_phase(&mut self) -> f64 {
        self.phase += self.phase_step * self.speed;
        self.phase = self.phase.rem_euclid(1.0);
        triangle_wave(self.phase)
    }

    /// Accumulate time for trajectory stepping. Returns `true` when
    /// enough time has accumulated to warrant advancing one frame.
    /// The base rate is 15 FPS; speed scales this.
    pub fn advance_trajectory_tick(&mut self) -> bool {
        let step = self.speed / 15.0; // base rate ~15 fps
        self.tick_accumulator += step;
        if self.tick_accumulator >= 1.0 {
            self.tick_accumulator -= 1.0;
            true
        } else {
            false
        }
    }

    /// Compute the next trajectory frame index with ping-pong logic.
    /// When traveling forward and hitting max_frame-1, reverses to Backward.
    /// When traveling backward and hitting 0, reverses to Forward.
    pub fn next_trajectory_frame(&mut self, current: usize, max_frame: usize) -> usize {
        if max_frame <= 1 {
            return 0;
        }
        match self.direction {
            PlayDirection::Forward => {
                if current + 1 >= max_frame {
                    self.direction = PlayDirection::Backward;
                    current.saturating_sub(1)
                } else {
                    current + 1
                }
            }
            PlayDirection::Backward => {
                if current == 0 {
                    self.direction = PlayDirection::Forward;
                    1.min(max_frame - 1)
                } else {
                    current - 1
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ─── triangle_wave ───────────────────────────────────────────

    #[test]
    fn triangle_wave_key_points() {
        let eps = 1e-10;
        assert!((triangle_wave(0.00) - 0.0).abs() < eps, "phase 0.00");
        assert!((triangle_wave(0.25) - 1.0).abs() < eps, "phase 0.25");
        assert!((triangle_wave(0.50) - 0.0).abs() < eps, "phase 0.50");
        assert!((triangle_wave(0.75) - (-1.0)).abs() < eps, "phase 0.75");
        assert!((triangle_wave(1.00) - 0.0).abs() < eps, "phase 1.00 (wraps to 0)");
    }

    #[test]
    fn triangle_wave_midpoints() {
        let eps = 1e-10;
        // Between 0.0 and 0.25 -> linearly rising
        assert!((triangle_wave(0.125) - 0.5).abs() < eps);
        // Between 0.25 and 0.50 -> linearly falling
        assert!((triangle_wave(0.375) - 0.5).abs() < eps);
        // Between 0.50 and 0.75 -> linearly falling (negative)
        assert!((triangle_wave(0.625) - (-0.5)).abs() < eps);
        // Between 0.75 and 1.00 -> linearly rising back to 0
        assert!((triangle_wave(0.875) - (-0.5)).abs() < eps);
    }

    #[test]
    fn triangle_wave_wraps_negative_phase() {
        let eps = 1e-10;
        // -0.25 wraps to 0.75 => -1.0
        assert!((triangle_wave(-0.25) - (-1.0)).abs() < eps);
        // -0.5 wraps to 0.5 => 0.0
        assert!((triangle_wave(-0.5) - 0.0).abs() < eps);
    }

    #[test]
    fn triangle_wave_wraps_large_phase() {
        let eps = 1e-10;
        assert!((triangle_wave(2.25) - 1.0).abs() < eps);
        assert!((triangle_wave(100.5) - 0.0).abs() < eps);
    }

    #[test]
    fn triangle_wave_range() {
        // Sweep and verify output stays in [-1, +1]
        for i in 0..1000 {
            let p = i as f64 / 1000.0;
            let v = triangle_wave(p);
            assert!(v >= -1.0 && v <= 1.0, "out of range at phase {}: {}", p, v);
        }
    }

    // ─── enums ───────────────────────────────────────────────────

    #[test]
    fn enum_equality() {
        assert_eq!(AnimationKind::Trajectory, AnimationKind::Trajectory);
        assert_ne!(AnimationKind::Trajectory, AnimationKind::NormalMode);
        assert_eq!(PlayDirection::Forward, PlayDirection::Forward);
        assert_ne!(PlayDirection::Forward, PlayDirection::Backward);
    }

    #[test]
    fn enum_clone_copy() {
        let k = AnimationKind::NormalMode;
        let k2 = k; // Copy
        assert_eq!(k, k2);
        let d = PlayDirection::Backward;
        let d2 = d; // Copy
        assert_eq!(d, d2);
    }

    // ─── default ─────────────────────────────────────────────────

    #[test]
    fn default_values() {
        let s = AnimationState::default();
        assert!(!s.active);
        assert_eq!(s.kind, AnimationKind::Trajectory);
        assert_eq!(s.direction, PlayDirection::Forward);
        assert!((s.speed - 1.0).abs() < 1e-10);
        assert!((s.phase - 0.0).abs() < 1e-10);
        assert!((s.phase_step - 1.0 / 60.0).abs() < 1e-10);
        assert!(s.equilibrium_positions.is_none());
        assert!((s.tick_accumulator - 0.0).abs() < 1e-10);
    }

    // ─── speed_up / slow_down ────────────────────────────────────

    #[test]
    fn speed_up_multiplies_by_1_5() {
        let mut s = AnimationState::default();
        s.speed_up();
        assert!((s.speed - 1.5).abs() < 1e-10);
        s.speed_up();
        assert!((s.speed - 2.25).abs() < 1e-10);
    }

    #[test]
    fn speed_up_capped_at_10() {
        let mut s = AnimationState::default();
        s.speed = 9.0;
        s.speed_up(); // 9 * 1.5 = 13.5 -> capped to 10
        assert!((s.speed - 10.0).abs() < 1e-10);
    }

    #[test]
    fn slow_down_divides_by_1_5() {
        let mut s = AnimationState::default();
        s.speed = 3.0;
        s.slow_down();
        assert!((s.speed - 2.0).abs() < 1e-10);
    }

    #[test]
    fn slow_down_floored_at_0_1() {
        let mut s = AnimationState::default();
        s.speed = 0.12;
        s.slow_down(); // 0.12 / 1.5 = 0.08 -> floored to 0.1
        assert!((s.speed - 0.1).abs() < 1e-10);
    }

    // ─── stop ────────────────────────────────────────────────────

    #[test]
    fn stop_resets_to_default() {
        let mut s = AnimationState::default();
        s.active = true;
        s.kind = AnimationKind::NormalMode;
        s.direction = PlayDirection::Backward;
        s.speed = 5.0;
        s.phase = 0.7;
        s.tick_accumulator = 3.0;
        s.equilibrium_positions = Some(vec![(1.0, 2.0, 3.0)]);

        s.stop();

        assert!(!s.active);
        assert_eq!(s.kind, AnimationKind::Trajectory);
        assert_eq!(s.direction, PlayDirection::Forward);
        assert!((s.speed - 1.0).abs() < 1e-10);
        assert!((s.phase - 0.0).abs() < 1e-10);
        assert!(s.equilibrium_positions.is_none());
        assert!((s.tick_accumulator - 0.0).abs() < 1e-10);
    }

    // ─── advance_phase ───────────────────────────────────────────

    #[test]
    fn advance_phase_returns_triangle_wave() {
        let mut s = AnimationState::default();
        s.speed = 1.0;
        // phase_step = 1/60, speed = 1 => phase advances by 1/60 each call
        let amp = s.advance_phase();
        let expected = triangle_wave(1.0 / 60.0);
        assert!((amp - expected).abs() < 1e-10);
    }

    #[test]
    fn advance_phase_wraps() {
        let mut s = AnimationState::default();
        s.phase = 0.99;
        s.phase_step = 0.02;
        s.speed = 1.0;
        let _amp = s.advance_phase();
        // 0.99 + 0.02 = 1.01, wraps to 0.01
        assert!((s.phase - 0.01).abs() < 1e-10);
    }

    #[test]
    fn advance_phase_speed_scales() {
        let mut s = AnimationState::default();
        s.speed = 2.0;
        s.advance_phase();
        // phase should be 2/60
        assert!((s.phase - 2.0 / 60.0).abs() < 1e-10);
    }

    // ─── advance_trajectory_tick ─────────────────────────────────

    #[test]
    fn trajectory_tick_accumulates() {
        let mut s = AnimationState::default();
        s.speed = 1.0;
        // step = 1/15 per call. Eventually accumulates enough to trigger.
        let mut triggered = false;
        let mut calls = 0;
        for _ in 0..16 {
            calls += 1;
            if s.advance_trajectory_tick() {
                triggered = true;
                break;
            }
        }
        assert!(triggered, "should trigger within 16 calls");
        assert!(calls >= 14 && calls <= 16, "expected ~15 calls, got {}", calls);
    }

    #[test]
    fn trajectory_tick_faster_speed() {
        let mut s = AnimationState::default();
        s.speed = 15.0;
        // step = 15/15 = 1.0 => first call should trigger
        assert!(s.advance_trajectory_tick());
    }

    // ─── next_trajectory_frame ───────────────────────────────────

    #[test]
    fn next_frame_forward() {
        let mut s = AnimationState::default();
        s.direction = PlayDirection::Forward;
        assert_eq!(s.next_trajectory_frame(0, 5), 1);
        assert_eq!(s.next_trajectory_frame(1, 5), 2);
        assert_eq!(s.next_trajectory_frame(3, 5), 4);
    }

    #[test]
    fn next_frame_forward_bounces_at_end() {
        let mut s = AnimationState::default();
        s.direction = PlayDirection::Forward;
        // At last frame (index 4, max 5), should bounce
        let next = s.next_trajectory_frame(4, 5);
        assert_eq!(next, 3);
        assert_eq!(s.direction, PlayDirection::Backward);
    }

    #[test]
    fn next_frame_backward() {
        let mut s = AnimationState::default();
        s.direction = PlayDirection::Backward;
        assert_eq!(s.next_trajectory_frame(3, 5), 2);
        assert_eq!(s.next_trajectory_frame(1, 5), 0);
    }

    #[test]
    fn next_frame_backward_bounces_at_start() {
        let mut s = AnimationState::default();
        s.direction = PlayDirection::Backward;
        let next = s.next_trajectory_frame(0, 5);
        assert_eq!(next, 1);
        assert_eq!(s.direction, PlayDirection::Forward);
    }

    #[test]
    fn next_frame_single_frame() {
        let mut s = AnimationState::default();
        assert_eq!(s.next_trajectory_frame(0, 1), 0);
    }

    #[test]
    fn next_frame_two_frames_ping_pong() {
        let mut s = AnimationState::default();
        s.direction = PlayDirection::Forward;
        // frame 0, max 2 -> forward to 1
        let f = s.next_trajectory_frame(0, 2);
        assert_eq!(f, 1);
        // frame 1, max 2 -> bounce back to 0
        let f = s.next_trajectory_frame(1, 2);
        assert_eq!(f, 0);
        assert_eq!(s.direction, PlayDirection::Backward);
        // frame 0, backward -> bounce forward to 1
        let f = s.next_trajectory_frame(0, 2);
        assert_eq!(f, 1);
        assert_eq!(s.direction, PlayDirection::Forward);
    }

    #[test]
    fn ping_pong_full_cycle() {
        let mut s = AnimationState::default();
        s.direction = PlayDirection::Forward;
        let max = 4;
        let mut frame = 0;
        let mut frames = vec![frame];
        // Collect frames for a full forward + backward cycle
        for _ in 0..6 {
            frame = s.next_trajectory_frame(frame, max);
            frames.push(frame);
        }
        assert_eq!(frames, vec![0, 1, 2, 3, 2, 1, 0]);
    }
}
