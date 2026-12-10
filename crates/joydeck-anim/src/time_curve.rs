//! Convert elapsed simple time into motion progress.

use crate::clampf;

/// Map linear time through the acceleration and deceleration intervals, or through a bounce.
pub fn ease(p: f64, accel: f64, decel: f64, bounce: f64) -> f64 {
    let progress = clampf(p, 0.0, 1.0, 0.0);
    let bounce_duration = clampf(bounce, 0.0, 1.0, 0.0);
    if bounce_duration > 0.0 {
        return rebound(progress, bounce_duration);
    }
    let accel = clampf(accel, 0.0, 1.0, 0.0);
    let decel = clampf(decel, 0.0, 1.0, 0.0);
    let duration = (accel + decel).max(1.0);
    let rise = accel / duration;
    let fall = decel / duration;
    let cruise_end = 1.0 - fall;
    // Normalize the area under the velocity profile to the length of the motion.
    let run_rate = 1.0 / (1.0 - 0.5 * (rise + fall));
    if progress < rise {
        return 0.5 * run_rate * (progress / rise) * progress;
    }
    if progress > cruise_end {
        let remaining = 1.0 - progress;
        return 1.0 - 0.5 * run_rate * (remaining / fall) * remaining;
    }
    run_rate * (progress - 0.5 * rise)
}

fn rebound(progress: f64, duration: f64) -> f64 {
    let contact = 1.0 - duration;
    if progress < contact {
        return (progress / contact).powi(2);
    }
    let frame = 3.0 * (progress - contact) / duration;
    let hop = frame.floor().min(2.0);
    let height = [0.25, 0.125, 0.0625][hop as usize];
    1.0 - height * (std::f64::consts::PI * (frame - hop)).sin()
}

pub(crate) fn bounce_out(progress: f64) -> f64 {
    let t = 2.75 * clampf(progress, 0.0, 1.0, 0.0);
    let (center, base) = if t < 1.0 {
        (0.0, 0.0)
    } else if t < 2.0 {
        (1.5, 0.75)
    } else if t < 2.5 {
        (2.25, 0.9375)
    } else {
        (2.625, 0.984375)
    };
    ((t - center).powi(2) + base).min(1.0)
}

pub(crate) fn smooth(progress: f64) -> f64 {
    let t = clampf(progress, 0.0, 1.0, 0.0);
    t * t * (3.0 - 2.0 * t)
}
