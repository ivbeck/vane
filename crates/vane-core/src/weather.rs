//! Weather types and the warmth-budget heuristic.
//!
//! Temperatures are a [`Celsius`] newtype so they cannot be confused with
//! wind speeds or scores. The core never fetches weather itself — the app
//! layer talks to an API (e.g. Open-Meteo) and converts into [`Conditions`];
//! [`Sky::from_open_meteo_code`] does the WMO-code mapping since that is pure
//! logic worth testing.

use serde::{Deserialize, Serialize};

/// A temperature in degrees Celsius.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Celsius(pub f32);

impl Celsius {
    pub fn value(self) -> f32 {
        self.0
    }
}

impl std::fmt::Display for Celsius {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:.0}°C", self.0)
    }
}

/// Coarse sky state, mapped from WMO weather codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Sky {
    Clear,
    PartlyCloudy,
    Overcast,
    Fog,
    Drizzle,
    Rain,
    Snow,
    Thunderstorm,
}

impl Sky {
    /// Map an [Open-Meteo / WMO weather code](https://open-meteo.com/en/docs)
    /// to a coarse sky state. Unknown codes fall back to `Overcast` — the
    /// safest assumption for clothing.
    pub fn from_open_meteo_code(code: u16) -> Sky {
        match code {
            0 => Sky::Clear,
            1..=2 => Sky::PartlyCloudy,
            3 => Sky::Overcast,
            45 | 48 => Sky::Fog,
            51..=57 => Sky::Drizzle,
            61..=67 | 80..=82 => Sky::Rain,
            71..=77 | 85 | 86 => Sky::Snow,
            95..=99 => Sky::Thunderstorm,
            _ => Sky::Overcast,
        }
    }

    pub fn is_wet(self) -> bool {
        matches!(
            self,
            Sky::Drizzle | Sky::Rain | Sky::Snow | Sky::Thunderstorm
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Sky::Clear => "Clear",
            Sky::PartlyCloudy => "Partly cloudy",
            Sky::Overcast => "Overcast",
            Sky::Fog => "Fog",
            Sky::Drizzle => "Drizzle",
            Sky::Rain => "Rain",
            Sky::Snow => "Snow",
            Sky::Thunderstorm => "Thunderstorm",
        }
    }

    pub fn emoji(self) -> &'static str {
        match self {
            Sky::Clear => "☀️",
            Sky::PartlyCloudy => "⛅",
            Sky::Overcast => "☁️",
            Sky::Fog => "🌫️",
            Sky::Drizzle => "🌦️",
            Sky::Rain => "🌧️",
            Sky::Snow => "❄️",
            Sky::Thunderstorm => "⛈️",
        }
    }
}

/// A snapshot of outdoor conditions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Conditions {
    pub temperature: Celsius,
    pub wind_kmh: f32,
    pub sky: Sky,
}

impl Conditions {
    /// Wind-chill-adjusted temperature (simplified JAG/TI model, applied
    /// only when it matters: ≤ 10 °C and wind ≥ 5 km/h).
    pub fn feels_like(&self) -> Celsius {
        let t = self.temperature.0;
        let v = self.wind_kmh.max(0.0);
        if t <= 10.0 && v >= 5.0 {
            let v16 = v.powf(0.16);
            Celsius(13.12 + 0.6215 * t - 11.37 * v16 + 0.3965 * t * v16)
        } else {
            self.temperature
        }
    }

    /// The warmth budget an outfit should hit for these conditions, in the
    /// same units as [`crate::domain::Warmth::units`]. Piecewise-linear in
    /// feels-like temperature: ~2 units at 25 °C (tee + shorts) up to
    /// ~10 units below −10 °C (full winter layering).
    pub fn target_warmth_units(&self) -> f32 {
        let t = self.feels_like().0;
        let base = if t >= 28.0 {
            1.5
        } else if t >= 8.0 {
            // 28 °C → 2.0 units, 8 °C → 6.0 units
            2.0 + (28.0 - t) * 0.2
        } else if t >= -10.0 {
            // 8 °C → 6.0 units, −10 °C → 9.6 units
            6.0 + (8.0 - t) * 0.2
        } else {
            10.0
        };
        if self.sky == Sky::Snow {
            base + 0.5
        } else {
            base
        }
    }

    /// Whether the outfit should include rain protection.
    pub fn wants_rain_protection(&self) -> bool {
        self.sky.is_wet() && self.sky != Sky::Snow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wmo_codes_map_sensibly() {
        assert_eq!(Sky::from_open_meteo_code(0), Sky::Clear);
        assert_eq!(Sky::from_open_meteo_code(63), Sky::Rain);
        assert_eq!(Sky::from_open_meteo_code(75), Sky::Snow);
        assert_eq!(Sky::from_open_meteo_code(96), Sky::Thunderstorm);
        assert_eq!(Sky::from_open_meteo_code(200), Sky::Overcast); // unknown
    }

    #[test]
    fn wind_chill_only_bites_when_cold_and_windy() {
        let calm = Conditions {
            temperature: Celsius(5.0),
            wind_kmh: 0.0,
            sky: Sky::Clear,
        };
        assert_eq!(calm.feels_like(), Celsius(5.0));
        let windy = Conditions {
            temperature: Celsius(5.0),
            wind_kmh: 30.0,
            sky: Sky::Clear,
        };
        assert!(windy.feels_like() < Celsius(5.0));
        let hot = Conditions {
            temperature: Celsius(25.0),
            wind_kmh: 30.0,
            sky: Sky::Clear,
        };
        assert_eq!(hot.feels_like(), Celsius(25.0));
    }

    #[test]
    fn colder_means_bigger_warmth_budget() {
        let mk = |t: f32| Conditions {
            temperature: Celsius(t),
            wind_kmh: 0.0,
            sky: Sky::Clear,
        };
        let summer = mk(30.0).target_warmth_units();
        let spring = mk(15.0).target_warmth_units();
        let winter = mk(-5.0).target_warmth_units();
        assert!(summer < spring && spring < winter);
        assert!(summer >= 1.0 && winter <= 10.0);
    }

    #[test]
    fn rain_wants_protection_snow_wants_warmth() {
        let rain = Conditions {
            temperature: Celsius(12.0),
            wind_kmh: 10.0,
            sky: Sky::Rain,
        };
        assert!(rain.wants_rain_protection());
        let snow = Conditions {
            temperature: Celsius(-2.0),
            wind_kmh: 10.0,
            sky: Sky::Snow,
        };
        assert!(!snow.wants_rain_protection());
        let clear = Conditions {
            temperature: Celsius(-2.0),
            wind_kmh: 10.0,
            sky: Sky::Clear,
        };
        assert!(snow.target_warmth_units() > clear.target_warmth_units());
    }
}
