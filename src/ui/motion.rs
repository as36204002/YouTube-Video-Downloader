use std::f32::consts::PI;

/// Material Design 3 Emphasized Decelerate 緩動曲線（用於元件進場、彈出面板與 Snackbar）
/// 近似 `cubic-bezier(0.05, 0.7, 0.1, 1.0)`。
pub fn emphasized_decelerate(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    cubic_bezier_y(t, 0.05, 0.7, 0.1, 1.0)
}

/// Material Design 3 Emphasized 緩動曲線（用於容器形變、主題切換與選取滑動）
/// 近似 `cubic-bezier(0.2, 0.0, 0.0, 1.0)`。
pub fn emphasized(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    cubic_bezier_y(t, 0.2, 0.0, 0.0, 1.0)
}

/// 與螢幕更新率無關的指數阻尼平移動畫（60Hz / 120Hz / 144Hz 體感一致）。
pub fn damp(current: f32, target: f32, speed: f32, dt_secs: f32) -> f32 {
    if (current - target).abs() < 0.0005 {
        return target;
    }
    let dt = dt_secs.clamp(0.0, 0.1);
    let factor = 1.0 - (-speed * dt).exp();
    let next = current + (target - current) * factor;
    if (next - target).abs() < 0.0005 {
        target
    } else {
        next
    }
}

/// 無效網址輸入時的衰減水平震動回饋（振幅漸消，不刺眼）。
pub fn shake_offset(elapsed_secs: f32, duration_secs: f32) -> f32 {
    if elapsed_secs <= 0.0 || elapsed_secs >= duration_secs || duration_secs <= 0.0 {
        return 0.0;
    }
    let p = elapsed_secs / duration_secs;
    let decay = (1.0 - p).powi(2);
    (p * 3.0 * 2.0 * PI).sin() * 7.0 * decay
}

/// 追蹤單一數值向目標平滑過渡的狀態容器。
#[derive(Debug, Clone, Copy)]
pub struct SmoothFloat {
    pub value: f32,
    pub target: f32,
    pub speed: f32,
}

impl SmoothFloat {
    pub fn new(initial: f32, speed: f32) -> Self {
        Self {
            value: initial,
            target: initial,
            speed,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn is_animating(&self) -> bool {
        (self.value - self.target).abs() >= 0.0005
    }

    pub fn tick(&mut self, dt_secs: f32) -> bool {
        if !self.is_animating() {
            self.value = self.target;
            return false;
        }
        self.value = damp(self.value, self.target, self.speed, dt_secs);
        self.is_animating()
    }
}

fn cubic_bezier_y(x: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    // 以牛頓迭代解 x(u) = x，再求 y(u)
    let mut u = x;
    for _ in 0..6 {
        let bx = sample_bezier(u, x1, x2) - x;
        let dx = sample_bezier_derivative(u, x1, x2);
        if dx.abs() < 1e-6 {
            break;
        }
        u = (u - bx / dx).clamp(0.0, 1.0);
    }
    sample_bezier(u, y1, y2).clamp(0.0, 1.0)
}

fn sample_bezier(u: f32, p1: f32, p2: f32) -> f32 {
    let inv = 1.0 - u;
    3.0 * inv * inv * u * p1 + 3.0 * inv * u * u * p2 + u * u * u
}

fn sample_bezier_derivative(u: f32, p1: f32, p2: f32) -> f32 {
    let inv = 1.0 - u;
    3.0 * inv * inv * p1 + 6.0 * inv * u * (p2 - p1) + 3.0 * u * u * (1.0 - p2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_curves_are_monotonic_and_bounded() {
        let mut prev_e = -0.01;
        let mut prev_d = -0.01;
        for i in 0..=20 {
            let t = i as f32 / 20.0;
            let e = emphasized(t);
            let d = emphasized_decelerate(t);
            assert!((0.0..=1.0).contains(&e));
            assert!((0.0..=1.0).contains(&d));
            assert!(e >= prev_e - 1e-5);
            assert!(d >= prev_d - 1e-5);
            prev_e = e;
            prev_d = d;
        }
        assert!((emphasized(0.0) - 0.0).abs() < 1e-4);
        assert!((emphasized(1.0) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn smooth_float_converges_and_stops_animating() {
        let mut s = SmoothFloat::new(0.0, 16.0);
        s.set_target(1.0);
        assert!(s.is_animating());
        for _ in 0..120 {
            s.tick(1.0 / 60.0);
        }
        assert!(!s.is_animating());
        assert_eq!(1.0, s.value);
    }

    #[test]
    fn shake_offset_decays_to_zero() {
        assert_eq!(0.0, shake_offset(0.0, 0.32));
        assert!(shake_offset(0.03, 0.32).abs() > 0.5);
        assert_eq!(0.0, shake_offset(0.35, 0.32));
    }
}
