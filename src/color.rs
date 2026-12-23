use crossterm::style::Color;

/// Visual color scheme for the snake and food.
///
/// Schemes fall into two categories with distinct rendering costs:
/// - **Monocolor** (`is_multicolor() == false`): every body segment shares one
///   color, so each frame only updates the head, vacated tail, and new food (`O(1)`).
/// - **Multicolor** (`is_multicolor() == true`): segment colors vary along the
///   body (and may animate over time), requiring a full-body pass (`O(L)`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum ColorScheme {
    // --- Monocolor (O(1) per frame) ---
    Green,
    Cyan,
    Blue,
    Magenta,
    Red,
    Yellow,
    White,
    MonoHue(f64),

    // --- Multicolor (O(L) per frame) ---
    Rainbow,
    Pastel,
    Neon,
    Fire,
    Ocean,
    Forest,
    Sunset,
    Fade(f64),
    Pulse,
}

impl Default for ColorScheme {
    fn default() -> Self {
        Self::Green
    }
}

impl ColorScheme {
    pub fn parse(value: &str) -> Result<Self, String> {
        let lower = value.trim().to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("hue:") {
            let deg = parse_hue(rest, value)?;
            return Ok(Self::MonoHue(deg));
        }
        if let Some(rest) = lower.strip_prefix("fade:") {
            let deg = parse_hue(rest, value)?;
            return Ok(Self::Fade(deg));
        }

        match lower.as_str() {
            "green" => Ok(Self::Green),
            "cyan" => Ok(Self::Cyan),
            "blue" => Ok(Self::Blue),
            "magenta" => Ok(Self::Magenta),
            "red" => Ok(Self::Red),
            "yellow" => Ok(Self::Yellow),
            "white" => Ok(Self::White),
            "rainbow" => Ok(Self::Rainbow),
            "pastel" => Ok(Self::Pastel),
            "neon" => Ok(Self::Neon),
            "fire" => Ok(Self::Fire),
            "ocean" => Ok(Self::Ocean),
            "forest" => Ok(Self::Forest),
            "sunset" => Ok(Self::Sunset),
            "fade" => Ok(Self::Fade(130.0)),
            "pulse" => Ok(Self::Pulse),
            _ => Err(format!(
                "unknown color scheme '{value}' (run 'snake --help' to see available schemes)"
            )),
        }
    }

    /// Returns `true` for schemes whose body colors vary by position or step.
    #[inline]
    pub fn is_multicolor(self) -> bool {
        matches!(
            self,
            Self::Rainbow
                | Self::Pastel
                | Self::Neon
                | Self::Fire
                | Self::Ocean
                | Self::Forest
                | Self::Sunset
                | Self::Fade(_)
                | Self::Pulse
        )
    }

    /// Single foreground color for monocolor schemes (`None` for multicolor schemes).
    pub fn mono_color(self) -> Option<Color> {
        match self {
            Self::Green => Some(Color::Green),
            Self::Cyan => Some(Color::Cyan),
            Self::Blue => Some(Color::Blue),
            Self::Magenta => Some(Color::Magenta),
            Self::Red => Some(Color::Red),
            Self::Yellow => Some(Color::Yellow),
            Self::White => Some(Color::White),
            Self::MonoHue(deg) => {
                let (r, g, b) = hsv_to_rgb(deg, 0.90, 0.95);
                Some(Color::Rgb { r, g, b })
            }
            _ => None,
        }
    }

    /// High-contrast food color paired with this scheme.
    pub fn food_color(self) -> Color {
        match self {
            Self::Yellow | Self::Fire | Self::Sunset => Color::Cyan,
            Self::Red => Color::Cyan,
            Self::Rainbow | Self::Pastel => Color::White,
            Self::MonoHue(deg) => {
                // Complementary hue shifted 180 degrees for clear contrast.
                let (r, g, b) = hsv_to_rgb(deg + 180.0, 0.85, 1.0);
                Color::Rgb { r, g, b }
            }
            _ => Color::Yellow,
        }
    }

    /// Color for a body segment where `idx_from_head == 0` is the head and
    /// `idx_from_head == len - 1` is the tail.
    pub fn segment_color(self, idx_from_head: usize, len: usize, step: u64) -> Color {
        if let Some(c) = self.mono_color() {
            return c;
        }

        let t = if len <= 1 {
            0.0
        } else {
            idx_from_head as f64 / (len - 1) as f64
        };

        match self {
            Self::Rainbow => {
                let hue_step = (360.0 / (len as f64).max(12.0)).clamp(3.0, 24.0);
                let hue = step as f64 * 3.0 + idx_from_head as f64 * hue_step;
                let (r, g, b) = hsv_to_rgb(hue, 0.95, 1.0);
                Color::Rgb { r, g, b }
            }
            Self::Pastel => {
                let hue_step = (360.0 / (len as f64).max(12.0)).clamp(3.0, 24.0);
                let hue = step as f64 * 2.5 + idx_from_head as f64 * hue_step;
                let (r, g, b) = hsv_to_rgb(hue, 0.45, 1.0);
                Color::Rgb { r, g, b }
            }
            Self::Neon => lerp_stops(
                &[
                    (0, 255, 240),
                    (90, 140, 255),
                    (185, 70, 255),
                    (255, 50, 180),
                ],
                t,
            ),
            Self::Fire => lerp_stops(
                &[
                    (255, 245, 160),
                    (255, 175, 30),
                    (240, 75, 20),
                    (135, 15, 15),
                ],
                t,
            ),
            Self::Ocean => lerp_stops(
                &[
                    (180, 255, 255),
                    (40, 220, 210),
                    (20, 130, 220),
                    (15, 40, 120),
                ],
                t,
            ),
            Self::Forest => lerp_stops(
                &[
                    (190, 255, 120),
                    (65, 215, 95),
                    (25, 145, 70),
                    (15, 65, 40),
                ],
                t,
            ),
            Self::Sunset => lerp_stops(
                &[
                    (255, 220, 100),
                    (255, 120, 90),
                    (210, 60, 140),
                    (85, 35, 135),
                ],
                t,
            ),
            Self::Fade(hue) => {
                let s = 0.72 + 0.18 * t;
                let v = 1.0 - 0.72 * t;
                let (r, g, b) = hsv_to_rgb(hue, s, v);
                Color::Rgb { r, g, b }
            }
            Self::Pulse => {
                let wave = 0.5 + 0.5 * (idx_from_head as f64 * 0.45 - step as f64 * 0.35).cos();
                let hue = 135.0 + 45.0 * wave;
                let v = 0.35 + 0.65 * wave;
                let (r, g, b) = hsv_to_rgb(hue, 0.85, v);
                Color::Rgb { r, g, b }
            }
            _ => unreachable!("handled by mono_color()"),
        }
    }
}

fn parse_hue(deg_str: &str, full: &str) -> Result<f64, String> {
    match deg_str.trim().parse::<f64>() {
        Ok(v) if v.is_finite() && (0.0..=360.0).contains(&v) => Ok(v),
        _ => Err(format!(
            "hue angle must be a number in 0..=360, got '{full}'"
        )),
    }
}

pub fn hsv_to_rgb(h_deg: f64, s: f64, v: f64) -> (u8, u8, u8) {
    let h = h_deg.rem_euclid(360.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r1, g1, b1) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    (
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

fn lerp_stops(stops: &[(u8, u8, u8)], t: f64) -> Color {
    let t = t.clamp(0.0, 1.0);
    let scaled = t * (stops.len() - 1) as f64;
    let idx = (scaled.floor() as usize).min(stops.len() - 2);
    let local = scaled - idx as f64;
    let (r0, g0, b0) = stops[idx];
    let (r1, g1, b1) = stops[idx + 1];
    let lerp = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * local).round() as u8;
    Color::Rgb { r: lerp(r0, r1), g: lerp(g0, g1), b: lerp(b0, b1) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mono_and_multi_schemes() {
        assert_eq!(ColorScheme::parse("green"), Ok(ColorScheme::Green));
        assert!(!ColorScheme::Green.is_multicolor());
        assert_eq!(ColorScheme::parse("hue:180"), Ok(ColorScheme::MonoHue(180.0)));
        assert!(!ColorScheme::MonoHue(180.0).is_multicolor());

        assert_eq!(ColorScheme::parse("rainbow"), Ok(ColorScheme::Rainbow));
        assert!(ColorScheme::Rainbow.is_multicolor());
        assert_eq!(ColorScheme::parse("fade"), Ok(ColorScheme::Fade(130.0)));
        assert_eq!(ColorScheme::parse("fade:240"), Ok(ColorScheme::Fade(240.0)));
        assert!(ColorScheme::Fade(240.0).is_multicolor());

        assert!(ColorScheme::parse("hue:400").is_err());
        assert!(ColorScheme::parse("fade:-10").is_err());
        assert!(ColorScheme::parse("unknown").is_err());
    }

    #[test]
    fn hsv_primary_colors_match() {
        assert_eq!(hsv_to_rgb(0.0, 1.0, 1.0), (255, 0, 0));
        assert_eq!(hsv_to_rgb(120.0, 1.0, 1.0), (0, 255, 0));
        assert_eq!(hsv_to_rgb(240.0, 1.0, 1.0), (0, 0, 255));
    }
}
