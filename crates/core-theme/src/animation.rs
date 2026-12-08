//! Damped spring animation.
//!
//! Used for hover growth, flyout slide-in and the notch pill expansion. Fixed
//! cost, no allocation, and it settles deterministically so the bar can stop
//! repainting once motion completes.

/// A one-dimensional damped spring.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
    /// Higher = snappier (60.0 to 400.0 is a useful range).
    pub stiffness: f32,
    /// Damping ratio: 1.0 is critically damped, below that it overshoots.
    pub damping: f32,
}

impl Spring {
    /// A spring preset with a sensible Apple-ish feel.
    pub fn new(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
            stiffness: 210.0,
            damping: 0.86,
        }
    }

    /// A stiffer, quicker spring for small hover effects.
    pub fn snappy(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
            stiffness: 380.0,
            damping: 0.88,
        }
    }

    /// Advance by `dt` seconds toward `target` and return the new value.
    pub fn step(&mut self, target: f32, dt: f32) -> f32 {
        let dt = dt.clamp(0.0, 0.05);
        let omega = self.stiffness.max(0.0).sqrt();
        let damping_coefficient = 2.0 * self.damping.clamp(0.0, 4.0) * omega;
        let acceleration =
            (target - self.value) * self.stiffness - self.velocity * damping_coefficient;
        self.velocity += acceleration * dt;
        self.value += self.velocity * dt;
        if (target - self.value).abs() < 0.001 && self.velocity.abs() < 0.01 {
            self.value = target;
            self.velocity = 0.0;
        }
        self.value
    }

    /// Jump straight to a value without animating.
    pub fn snap(&mut self, value: f32) {
        self.value = value;
        self.velocity = 0.0;
    }

    /// True when the spring has come to rest at `target`.
    pub fn settled(&self, target: f32) -> bool {
        (self.value - target).abs() < 0.01 && self.velocity.abs() < 0.01
    }
}

impl Default for Spring {
    fn default() -> Self {
        Self::new(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::Spring;

    #[test]
    fn spring_converges_toward_target() {
        let mut spring = Spring::new(0.0);
        for _ in 0..240 {
            spring.step(1.0, 1.0 / 60.0);
        }
        assert!(spring.settled(1.0), "spring value was {}", spring.value);
    }

    #[test]
    fn spring_snap_is_instant() {
        let mut spring = Spring::snappy(0.0);
        spring.snap(12.0);
        assert_eq!(spring.value, 12.0);
        assert_eq!(spring.velocity, 0.0);
    }
}
