//! Pose history follows the interpolated race clock. Stopping simulation also
//! stops the stride, the turn and the brief compression after a jump.
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Default)]
pub(super) struct Motion {
    pub phase: f32,
    pub pace: f32,
    pub yaw: f32,
    pub bank: f32,
    pub drive: f32,
    pub landing: f32,
    pub jump: f32,
    pub grade: Vec2,
    time: f32,
    speed: f32,
    peak: f32,
    impact: f32,
    contact: f32,
}

impl Motion {
    pub fn new(time: f32, phase: f32) -> Self {
        Self {
            time,
            phase,
            ..default()
        }
    }

    pub fn standing(self) -> Self {
        Self {
            yaw: self.yaw,
            ..default()
        }
    }

    pub fn ramp(&mut self, slope: f32) {
        let (sin, cos) = self.yaw.sin_cos();
        self.grade = Vec2::new(sin, -cos) * slope;
    }

    pub fn advance(&mut self, time: f32, velocity: Vec3, clearance: f32) {
        let dt = (time - self.time).clamp(0., 0.15);
        if dt == 0. {
            return;
        }
        self.time = time;
        // Vertical motion and instantaneous rescue/checkpoint displacements
        // must not make a stationary runner sprint.
        let speed = velocity.x.hypot(velocity.z);
        let speed = if speed > 14. { 0. } else { speed };
        let weight = 1. - (-16. * dt).exp();
        self.pace += ((speed / 3.6).min(1.) - self.pace) * weight;
        self.drive = (self.drive * (-9. * dt).exp() + (speed - self.speed) * 0.32).clamp(-1., 1.);
        self.speed = speed;
        let turn = if speed > 0.1 {
            let heading = (-velocity.x).atan2(-velocity.z);
            (heading - self.yaw + PI).rem_euclid(TAU) - PI
        } else {
            0.
        };
        self.yaw = (self.yaw + turn * weight + PI).rem_euclid(TAU) - PI;
        self.bank += ((-turn * self.pace * 2.).clamp(-1., 1.) - self.bank) * weight;

        if clearance > 0.025 {
            self.peak = self.peak.max(clearance);
            self.impact = 0.;
        } else if self.peak > 0. {
            self.impact = (self.peak / 0.75).min(1.);
            self.peak = 0.;
            self.contact = time;
        }
        // Flex quickly over 50 ms and recover over the following 140 ms.
        let age = time - self.contact;
        let flex = (age / 0.05).min(1.) * ((0.19 - age) / 0.14).clamp(0., 1.);
        self.landing = self.impact * flex * flex * (3. - 2. * flex);
        self.jump = (clearance * 2.2).clamp(0., 1.);
        self.phase = (self.phase + (4.4 * speed).min(18.) * dt * (1. - self.jump)).rem_euclid(TAU);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_jump_compresses_once_and_pauses_at_contact() {
        let mut m = Motion::default();
        m.advance(0.1, Vec3::Y * 5., 0.8);
        assert_eq!(m.pace, 0.);
        m.advance(0.2, -Vec3::Y * 5., 0.);
        m.advance(0.25, Vec3::ZERO, 0.);
        assert!(m.landing > 0.99);
        let at_contact = m.landing;
        m.advance(0.25, Vec3::X * 4., 0.);
        assert_eq!(m.landing, at_contact);
        assert_eq!(m.phase, 0.);
        m.advance(0.4, Vec3::ZERO, 0.);
        assert_eq!(m.landing, 0.);
    }

    #[test]
    fn lateral_stride_turns_and_brakes_without_sliding_in_place() {
        let mut m = Motion::default();
        m.advance(0.1, Vec3::X * 3., 0.);
        assert!(m.yaw < 0. && m.bank > 0. && m.drive > 0.);
        let phase = m.phase;
        assert!(phase > 0.);
        m.advance(0.2, Vec3::ZERO, 0.);
        assert!(m.drive < 0.);
        assert_eq!(m.phase, phase);
    }

    #[test]
    fn constant_speed_stride_matches_at_30_and_120_hz() {
        let run = |fps| {
            let mut m = Motion::default();
            for i in 1..=fps {
                m.advance(i as f32 / fps as f32, -Vec3::Z * 3., 0.);
            }
            m
        };
        let (a, b) = (run(30), run(120));
        assert!((a.phase - b.phase).abs() < 0.0001);
        assert!((a.pace - b.pace).abs() < 0.0001);
    }

    #[test]
    fn forward_foot_follows_the_ramp_after_turning() {
        let mut m = Motion::default();
        m.ramp(0.25);
        assert!(m.grade.dot(-Vec2::Y) > 0.);
        m.yaw = PI;
        m.ramp(0.25);
        assert!(m.grade.dot(-Vec2::Y) < 0.);
    }
}
