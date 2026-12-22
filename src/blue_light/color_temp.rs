use crate::config::SpecialMode;
use crate::win32::gamma::GammaRamp;

/// Convert a color temperature in Kelvin (1000K..10000K) to normalized linear-ish RGB multipliers
/// calibrated so 6500K returns `[1.0, 1.0, 1.0]`.
pub fn kelvin_to_rgb(kelvin: f32) -> [f32; 3] {
    let k = kelvin.clamp(1000.0, 10000.0) / 100.0;

    let r = if k <= 66.0 {
        255.0
    } else {
        329.698727446 * (k - 60.0).powf(-0.1332047592)
    };

    let g = if k <= 66.0 {
        99.4708025861 * k.ln() - 161.1195681661
    } else {
        288.1221695283 * (k - 60.0).powf(-0.0755148492)
    };

    let b = if k >= 66.0 {
        255.0
    } else if k <= 19.0 {
        0.0
    } else {
        138.5177312231 * (k - 10.0).ln() - 305.0447927307
    };

    // At 6500K (k=65), Tanner Helland yields roughly (255, 254.0, 250.3).
    // Normalize relative to 6500K so 6500K is exact [1.0, 1.0, 1.0].
    let (r65, g65, b65) = (255.0f32, 254.01f32, 250.32f32);
    [
        (r.clamp(0.0, 255.0) / r65).clamp(0.0, 1.0),
        (g.clamp(0.0, 255.0) / g65).clamp(0.0, 1.0),
        (b.clamp(0.0, 255.0) / b65).clamp(0.0, 1.0),
    ]
}

pub fn kelvin_to_preview_rgb_u8(kelvin: f32, special_mode: SpecialMode) -> [u8; 3] {
    match special_mode {
        SpecialMode::Darkroom => [220, 42, 34],
        SpecialMode::Movie => {
            let [r, g, b] = kelvin_to_rgb(kelvin.min(4500.0));
            [(r * 255.0) as u8, (g * 235.0) as u8, (b * 215.0) as u8]
        }
        SpecialMode::Normal => {
            let [r, g, b] = kelvin_to_rgb(kelvin);
            [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8]
        }
    }
}

pub fn build_gamma_ramp(
    baseline: &GammaRamp,
    kelvin: f32,
    software_brightness: f32,
    special_mode: SpecialMode,
    filter_active: bool,
) -> GammaRamp {
    let bright = software_brightness.clamp(0.15, 1.0);
    let mut out = baseline.clone();

    match (filter_active, special_mode) {
        (true, SpecialMode::Darkroom) => {
            // Darkroom mode: deep red only (black background, red-tinted luminance)
            for i in 0..256 {
                let r = (baseline.red[i] as f32 * 0.88 * bright).round().clamp(0.0, 65535.0) as u16;
                out.red[i] = r;
                out.green[i] = 0;
                out.blue[i] = 0;
            }
            out
        }
        (true, SpecialMode::Movie) => {
            // Movie mode: preserve shadow detail with gentle midtone curve & warm ~4200K cap
            let effective_k = kelvin.clamp(2700.0, 4400.0);
            let [mr, mg, mb] = kelvin_to_rgb(effective_k);
            for i in 0..256 {
                let x = i as f32 / 255.0;
                // Gentle shadow lift so dark movie scenes remain crisp
                let lift = if x < 0.35 {
                    1.0 + 0.08 * (1.0 - x / 0.35)
                } else {
                    1.0
                };
                out.red[i] = ((baseline.red[i] as f32) * mr * bright * lift)
                    .round()
                    .clamp(0.0, 65535.0) as u16;
                out.green[i] = ((baseline.green[i] as f32) * mg * bright * lift)
                    .round()
                    .clamp(0.0, 65535.0) as u16;
                out.blue[i] = ((baseline.blue[i] as f32) * mb * bright * lift)
                    .round()
                    .clamp(0.0, 65535.0) as u16;
            }
            out
        }
        (true, SpecialMode::Normal) => {
            let [mr, mg, mb] = kelvin_to_rgb(kelvin);
            for i in 0..256 {
                out.red[i] = ((baseline.red[i] as f32) * mr * bright)
                    .round()
                    .clamp(0.0, 65535.0) as u16;
                out.green[i] = ((baseline.green[i] as f32) * mg * bright)
                    .round()
                    .clamp(0.0, 65535.0) as u16;
                out.blue[i] = ((baseline.blue[i] as f32) * mb * bright)
                    .round()
                    .clamp(0.0, 65535.0) as u16;
            }
            out
        }
        (false, _) => {
            // Blue light filter disabled, still apply software brightness if < 1.0
            for i in 0..256 {
                out.red[i] = ((baseline.red[i] as f32) * bright).round().clamp(0.0, 65535.0) as u16;
                out.green[i] =
                    ((baseline.green[i] as f32) * bright).round().clamp(0.0, 65535.0) as u16;
                out.blue[i] =
                    ((baseline.blue[i] as f32) * bright).round().clamp(0.0, 65535.0) as u16;
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kelvin_6500_is_neutral() {
        let [r, g, b] = kelvin_to_rgb(6500.0);
        assert!((r - 1.0).abs() < 0.02);
        assert!((g - 1.0).abs() < 0.02);
        assert!((b - 1.0).abs() < 0.02);
    }

    #[test]
    fn warm_kelvin_reduces_blue_more_than_green() {
        let [r, g, b] = kelvin_to_rgb(2700.0);
        assert!(r > g && g > b);
        assert!(b < 0.45);
    }

    #[test]
    fn darkroom_zeros_green_and_blue() {
        let id = GammaRamp::identity();
        let ramp = build_gamma_ramp(&id, 3400.0, 1.0, SpecialMode::Darkroom, true);
        assert_eq!(ramp.green[200], 0);
        assert_eq!(ramp.blue[200], 0);
        assert!(ramp.red[200] > 40000);
    }
}
