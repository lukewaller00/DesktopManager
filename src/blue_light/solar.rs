use crate::config::{BlueLightSettings, ScheduleMode};
use chrono::{Datelike, Local, NaiveDate, Timelike};

#[derive(Debug, Clone, Copy)]
pub struct CityPreset {
    pub name: &'static str,
    pub latitude: f64,
    pub longitude: f64,
}

pub const CITY_PRESETS: &[CityPreset] = &[
    CityPreset { name: "New York, US", latitude: 40.7128, longitude: -74.0060 },
    CityPreset { name: "Los Angeles, US", latitude: 34.0522, longitude: -118.2437 },
    CityPreset { name: "Chicago, US", latitude: 41.8781, longitude: -87.6298 },
    CityPreset { name: "Austin, US", latitude: 30.2672, longitude: -97.7431 },
    CityPreset { name: "Seattle, US", latitude: 47.6062, longitude: -122.3321 },
    CityPreset { name: "Denver, US", latitude: 39.7392, longitude: -104.9903 },
    CityPreset { name: "Toronto, CA", latitude: 43.6532, longitude: -79.3832 },
    CityPreset { name: "Vancouver, CA", latitude: 49.2827, longitude: -123.1207 },
    CityPreset { name: "London, UK", latitude: 51.5074, longitude: -0.1278 },
    CityPreset { name: "Paris, FR", latitude: 48.8566, longitude: 2.3522 },
    CityPreset { name: "Berlin, DE", latitude: 52.5200, longitude: 13.4050 },
    CityPreset { name: "Amsterdam, NL", latitude: 52.3676, longitude: 4.9041 },
    CityPreset { name: "Stockholm, SE", latitude: 59.3293, longitude: 18.0686 },
    CityPreset { name: "Madrid, ES", latitude: 40.4168, longitude: -3.7038 },
    CityPreset { name: "Rome, IT", latitude: 41.9028, longitude: 12.4964 },
    CityPreset { name: "Warsaw, PL", latitude: 52.2297, longitude: 21.0122 },
    CityPreset { name: "Tokyo, JP", latitude: 35.6762, longitude: 139.6503 },
    CityPreset { name: "Seoul, KR", latitude: 37.5665, longitude: 126.9780 },
    CityPreset { name: "Singapore, SG", latitude: 1.3521, longitude: 103.8198 },
    CityPreset { name: "Sydney, AU", latitude: -33.8688, longitude: 151.2093 },
    CityPreset { name: "Melbourne, AU", latitude: -37.8136, longitude: 144.9631 },
    CityPreset { name: "Mumbai, IN", latitude: 19.0760, longitude: 72.8777 },
    CityPreset { name: "São Paulo, BR", latitude: -23.5505, longitude: -46.6333 },
    CityPreset { name: "Mexico City, MX", latitude: 19.4326, longitude: -99.1332 },
    CityPreset { name: "Dubai, AE", latitude: 25.2048, longitude: 55.2708 },
];

#[derive(Debug, Clone, Copy)]
pub struct SolarDayInfo {
    pub sunrise_hour: f32,
    pub sunset_hour: f32,
    #[cfg_attr(not(test), allow(dead_code))]
    pub polar_day: bool,
    #[cfg_attr(not(test), allow(dead_code))]
    pub polar_night: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolarPhase {
    Daytime,
    SunsetTransition,
    Evening,
    Bedtime,
    SunriseTransition,
}

impl SolarPhase {
    pub fn label(self) -> &'static str {
        match self {
            SolarPhase::Daytime => "Daytime",
            SolarPhase::SunsetTransition => "Sunset",
            SolarPhase::Evening => "Evening",
            SolarPhase::Bedtime => "Bedtime",
            SolarPhase::SunriseTransition => "Sunrise",
        }
    }
}

/// NOAA solar declination and equation of time for a given date.
fn solar_decl_and_eot(date: NaiveDate) -> (f64, f64) {
    let doy = date.ordinal() as f64;
    let gamma = 2.0 * std::f64::consts::PI / 365.0 * (doy - 1.0);
    let eq_time = 229.18
        * (0.000075
            + 0.001868 * gamma.cos()
            - 0.032077 * gamma.sin()
            - 0.014615 * (2.0 * gamma).cos()
            - 0.040849 * (2.0 * gamma).sin());
    let decl = 0.006918
        - 0.399912 * gamma.cos()
        + 0.070257 * gamma.sin()
        - 0.006758 * (2.0 * gamma).cos()
        + 0.000907 * (2.0 * gamma).sin()
        - 0.002697 * (3.0 * gamma).cos()
        + 0.00148 * (3.0 * gamma).sin();
    (decl, eq_time)
}

pub fn compute_solar_day(
    latitude: f64,
    longitude: f64,
    date: NaiveDate,
    tz_offset_seconds: i32,
) -> SolarDayInfo {
    let (decl, eq_time) = solar_decl_and_eot(date);
    let lat_rad = latitude.clamp(-89.9, 89.9).to_radians();
    let tz_hours = tz_offset_seconds as f64 / 3600.0;

    // Solar noon in local clock hours
    let solar_noon_min = 720.0 - 4.0 * longitude - eq_time + tz_hours * 60.0;

    // Zenith = 90.833 deg (refraction + solar disk radius)
    let zenith_rad = 90.833f64.to_radians();
    let cos_ha =
        (zenith_rad.cos() / (lat_rad.cos() * decl.cos())) - lat_rad.tan() * decl.tan();

    if cos_ha > 1.0 {
        return SolarDayInfo {
            sunrise_hour: 6.0,
            sunset_hour: 6.0,
            polar_day: false,
            polar_night: true,
        };
    }
    if cos_ha < -1.0 {
        return SolarDayInfo {
            sunrise_hour: 0.0,
            sunset_hour: 24.0,
            polar_day: true,
            polar_night: false,
        };
    }

    let ha_deg = cos_ha.clamp(-1.0, 1.0).acos().to_degrees();
    let sunrise_min = solar_noon_min - 4.0 * ha_deg;
    let sunset_min = solar_noon_min + 4.0 * ha_deg;

    SolarDayInfo {
        sunrise_hour: (sunrise_min / 60.0).rem_euclid(24.0) as f32,
        sunset_hour: (sunset_min / 60.0).rem_euclid(24.0) as f32,
        polar_day: false,
        polar_night: false,
    }
}

pub fn solar_elevation_deg(
    latitude: f64,
    longitude: f64,
    date: NaiveDate,
    local_hour: f32,
    tz_offset_seconds: i32,
) -> f64 {
    let (decl, eq_time) = solar_decl_and_eot(date);
    let lat_rad = latitude.clamp(-89.9, 89.9).to_radians();
    let tz_hours = tz_offset_seconds as f64 / 3600.0;
    let true_solar_min =
        (local_hour as f64 * 60.0 + eq_time + 4.0 * longitude - 60.0 * tz_hours).rem_euclid(1440.0);
    let hour_angle_deg = true_solar_min / 4.0 - 180.0;
    let ha_rad = hour_angle_deg.to_radians();

    let sin_elev = (lat_rad.sin() * decl.sin() + lat_rad.cos() * decl.cos() * ha_rad.cos())
        .clamp(-1.0, 1.0);
    sin_elev.asin().to_degrees()
}

pub fn current_local_hour_and_offset() -> (NaiveDate, f32, i32) {
    let now = Local::now();
    let date = now.date_naive();
    let hour = now.hour() as f32 + now.minute() as f32 / 60.0 + now.second() as f32 / 3600.0;
    let offset = now.offset().local_minus_utc();
    (date, hour, offset)
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    if (edge1 - edge0).abs() < 1e-5 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Shortest signed modular distance `a - b` in `[-12.0, 12.0)` on a 24h clock.
fn wrapped_hour_diff(hour: f32, reference: f32) -> f32 {
    let mut d = (hour - reference).rem_euclid(24.0);
    if d >= 12.0 {
        d -= 24.0;
    }
    d
}

pub fn resolve_sunrise_sunset(
    settings: &BlueLightSettings,
    date: NaiveDate,
    tz_offset_seconds: i32,
) -> (f32, f32, Option<SolarDayInfo>) {
    match &settings.schedule_mode {
        ScheduleMode::Solar {
            latitude,
            longitude,
            ..
        } => {
            let info = compute_solar_day(*latitude, *longitude, date, tz_offset_seconds);
            (info.sunrise_hour, info.sunset_hour, Some(info))
        }
        ScheduleMode::Manual {
            sunrise_hour,
            sunset_hour,
        } => (*sunrise_hour, *sunset_hour, None),
        ScheduleMode::Fixed { .. } => (6.5, 18.5, None),
    }
}

pub fn compute_target_kelvin_and_phase(
    settings: &BlueLightSettings,
    date: NaiveDate,
    local_hour: f32,
    tz_offset_seconds: i32,
) -> (f32, SolarPhase) {
    if let ScheduleMode::Fixed { kelvin } = settings.schedule_mode {
        return (kelvin as f32, SolarPhase::Evening);
    }

    let day_k = settings.day_kelvin as f32;
    let sunset_k = settings.sunset_kelvin as f32;
    let bedtime_k = settings.bedtime_kelvin as f32;

    // 1. Compute base sun factor in [0, 1]: 1.0 = full day, 0.0 = night/sunset
    let (day_factor, sunrise_h, sunset_h) = match &settings.schedule_mode {
        ScheduleMode::Solar {
            latitude,
            longitude,
            ..
        } => {
            let info = compute_solar_day(*latitude, *longitude, date, tz_offset_seconds);
            let elev = solar_elevation_deg(*latitude, *longitude, date, local_hour, tz_offset_seconds) as f32;
            // Smooth twilight ramp between -6 deg (civil twilight) and +6 deg (golden hour)
            let factor = smoothstep(-6.0, 6.0, elev);
            (factor, info.sunrise_hour, info.sunset_hour)
        }
        ScheduleMode::Manual {
            sunrise_hour,
            sunset_hour,
        } => {
            let sr = *sunrise_hour;
            let ss = *sunset_hour;
            let d_sr = wrapped_hour_diff(local_hour, sr);
            let d_ss = wrapped_hour_diff(local_hour, ss);
            let factor = if d_sr.abs() < 0.75 {
                smoothstep(-0.75, 0.75, d_sr)
            } else if d_ss.abs() < 0.75 {
                1.0 - smoothstep(-0.75, 0.75, d_ss)
            } else {
                // Check if between sunrise and sunset on circular clock
                let span = (ss - sr).rem_euclid(24.0);
                let pos = (local_hour - sr).rem_euclid(24.0);
                if pos < span {
                    1.0
                } else {
                    0.0
                }
            };
            (factor, sr, ss)
        }
        ScheduleMode::Fixed { .. } => unreachable!(),
    };

    let base_k = sunset_k + (day_k - sunset_k) * day_factor;

    // 2. Bedtime ramp: starts 9 hours before wake_hour and eases over 1 hour,
    //    ending back toward sunrise when waking up.
    let bedtime_start = (settings.wake_hour - 9.0).rem_euclid(24.0);
    let sleep_span = (settings.wake_hour - bedtime_start).rem_euclid(24.0); // ~9h
    let since_bed = (local_hour - bedtime_start).rem_euclid(24.0);

    let bed_factor = if since_bed <= sleep_span {
        let ramp_in = smoothstep(0.0, 1.0, since_bed);
        let ramp_out = 1.0 - smoothstep((sleep_span - 0.75).max(1.0), sleep_span, since_bed);
        ramp_in.min(ramp_out)
    } else {
        0.0
    };

    // During nighttime/evening, blend from sunset_k down to bedtime_k
    let final_k = base_k + (bedtime_k - base_k) * bed_factor * (1.0 - day_factor * 0.85);

    let phase = if bed_factor > 0.5 && day_factor < 0.5 {
        SolarPhase::Bedtime
    } else if day_factor > 0.92 {
        SolarPhase::Daytime
    } else if day_factor < 0.08 {
        SolarPhase::Evening
    } else {
        let d_sr = wrapped_hour_diff(local_hour, sunrise_h).abs();
        let d_ss = wrapped_hour_diff(local_hour, sunset_h).abs();
        if d_sr < d_ss {
            SolarPhase::SunriseTransition
        } else {
            SolarPhase::SunsetTransition
        }
    };

    (final_k.clamp(1200.0, 6500.0), phase)
}

pub fn format_hour(hour: f32) -> String {
    let h_wrapped = hour.rem_euclid(24.0);
    let total_mins = (h_wrapped * 60.0).round() as u32 % (24 * 60);
    let h24 = total_mins / 60;
    let m = total_mins % 60;
    let (h12, ampm) = match h24 {
        0 => (12, "AM"),
        1..=11 => (h24, "AM"),
        12 => (12, "PM"),
        _ => (h24 - 12, "PM"),
    };
    format!("{}:{:02} {}", h12, m, ampm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solar_nyc_equinox() {
        let date = NaiveDate::from_ymd_opt(2026, 3, 20).unwrap();
        let info = compute_solar_day(40.7128, -74.0060, date, -4 * 3600);
        assert!(!info.polar_day && !info.polar_night);
        assert!((info.sunrise_hour - 7.0).abs() < 0.5, "sunrise={}", info.sunrise_hour);
        assert!((info.sunset_hour - 19.1).abs() < 0.5, "sunset={}", info.sunset_hour);
    }

    #[test]
    fn solar_polar_no_nan() {
        let winter = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        let summer = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
        let w = compute_solar_day(89.0, 0.0, winter, 0);
        let s = compute_solar_day(89.0, 0.0, summer, 0);
        assert!(w.polar_night);
        assert!(s.polar_day);
        assert!(!w.sunrise_hour.is_nan() && !s.sunset_hour.is_nan());
    }

    #[test]
    fn target_kelvin_day_vs_night() {
        let settings = BlueLightSettings::default();
        let date = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
        let (noon_k, noon_phase) = compute_target_kelvin_and_phase(&settings, date, 13.0, -4 * 3600);
        let (night_k, _) = compute_target_kelvin_and_phase(&settings, date, 23.5, -4 * 3600);
        assert!(noon_k > 6000.0);
        assert_eq!(noon_phase, SolarPhase::Daytime);
        assert!(night_k < 2500.0);
    }
}
