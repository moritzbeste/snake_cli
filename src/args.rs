use std::time::Duration;

use crate::color::ColorScheme;
use crate::strategy::StrategyKind;

pub const USAGE: &str = "\
snake - watch a snake play itself using pluggable AI strategies

USAGE
  snake [OPTIONS]

OPTIONS
  -s, --speed <N|max>      steps per second, or 'max' for no delay (default 200)
      --strategy <NAME>    hamilton | cell-tree                    (default hamilton)
  -c, --color <SCHEME>     color scheme (see below)                (default green)
  -a, --autoplay           start a new game whenever one ends
  -h, --help               show this help

COLOR SCHEMES
  Monocolor (fast: updates only head, tail, and food each frame):
    green, cyan, blue, magenta, red, yellow, white
    hue:<0-360>            custom HSV hue angle (e.g. hue:200)

  Multicolor (full-body RGB gradient: redraws changed segments each frame):
    rainbow                flowing 360° rainbow spectrum
    pastel                 soft 360° pastel rainbow spectrum
    neon                   electric cyan -> violet -> hot pink
    fire                   white-hot yellow -> orange -> crimson
    ocean                  ice aqua -> teal -> deep cobalt
    forest                 bright lime -> emerald -> deep pine
    sunset                 golden amber -> coral -> twilight purple
    fade                   bright green head fading to dark tail
    fade:<0-360>           bright-to-dark fade at custom HSV hue (e.g. fade:280)
    pulse                  travelling brightness wave along the body

KEYS
  q, Ctrl+C                quit
";

pub const DEFAULT_SPEED: f64 = 200.0;

#[derive(Debug, PartialEq)]
pub struct Args {
    pub step_delay: Duration,
    pub auto_replay: bool,
    pub strategy: StrategyKind,
    pub color: ColorScheme,
}

#[derive(Debug, PartialEq)]
pub enum Parsed {
    Run(Args),
    Help,
}

pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Parsed, String> {
    let mut step_delay = Duration::from_secs_f64(1.0 / DEFAULT_SPEED);
    let mut auto_replay: bool = false;
    let mut strategy = StrategyKind::default();
    let mut color = ColorScheme::default();

    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        // allow both "--speed 50" and "--speed=50"
        let (flag, inline): (&str, Option<String>) = match arg.split_once('=') {
            Some((k, v)) if arg.starts_with("--") => (k, Some(v.to_string())),
            _ => (arg.as_str(), None),
        };
        match flag {
            "-h" | "--help" => return Ok(Parsed::Help),
            "-a" | "--autoplay" => auto_replay = true,
            "-s" | "--speed" => {
                let value = inline.or_else(|| args.next()).ok_or(format!("{flag} needs a value"))?;
                step_delay = parse_speed(value.as_str())?;
            }
            "--strategy" => {
                let value = inline.or_else(|| args.next()).ok_or(format!("{flag} needs a value"))?;
                strategy = StrategyKind::parse(value.as_str())?;
            }
            "-c" | "--color" => {
                let value = inline.or_else(|| args.next()).ok_or(format!("{flag} needs a value"))?;
                color = ColorScheme::parse(value.as_str())?;
            }
            _ => return Err(format!("unknown argument '{arg}'")),
        }
    }

    Ok(Parsed::Run(Args {
        step_delay,
        auto_replay,
        strategy,
        color,
    }))
}

fn parse_speed(value: &str) -> Result<Duration, String> {
    let trimmed = value.trim();
    if trimmed.eq_ignore_ascii_case("max") {
        return Ok(Duration::ZERO);
    }
    match trimmed.parse::<f64>() {
        Ok(v) if v.is_finite() && v > 0.0 => Ok(Duration::from_secs_f64(1.0 / v)),
        _ => Err(format!(
            "speed must be a positive number of steps per second or 'max', got '{value}'"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run<const N: usize>(args: &[&str; N]) -> Result<Parsed, String> {
        parse(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn defaults_match_the_old_hyperparameters() {
        let expected = Args {
            step_delay: Duration::from_millis(5),
            auto_replay: false,
            strategy: StrategyKind::Hamilton,
            color: ColorScheme::Green,
        };
        assert_eq!(run(&[]), Ok(Parsed::Run(expected)));
    }

    #[test]
    fn parses_flags() {
        let expected = Args {
            step_delay: Duration::from_millis(20),
            auto_replay: true,
            strategy: StrategyKind::CellTree,
            color: ColorScheme::Rainbow,
        };
        assert_eq!(
            run(&["--speed", "50", "-a", "--strategy", "cell-tree", "--color", "rainbow"]),
            Ok(Parsed::Run(expected))
        );
        let Ok(Parsed::Run(a)) =
            run(&["--speed=2.5", "--strategy=hamilton", "-c", "hue:210"])
        else {
            panic!()
        };
        assert_eq!(a.step_delay, Duration::from_millis(400));
        assert_eq!(a.strategy, StrategyKind::Hamilton);
        assert_eq!(a.color, ColorScheme::MonoHue(210.0));
        let Ok(Parsed::Run(max_a)) = run(&["--speed", "max"]) else { panic!() };
        assert_eq!(max_a.step_delay, Duration::ZERO);
        let Ok(Parsed::Run(max_b)) = run(&["-s", "MAX"]) else { panic!() };
        assert_eq!(max_b.step_delay, Duration::ZERO);
        assert_eq!(run(&["-h"]), Ok(Parsed::Help));
    }

    #[test]
    fn rejects_bad_input() {
        assert!(run(&["--speed"]).is_err());
        assert!(run(&["--speed", "0"]).is_err());
        assert!(run(&["--speed", "fast"]).is_err());
        assert!(run(&["--strategy"]).is_err());
        assert!(run(&["--strategy", "unknown"]).is_err());
        assert!(run(&["--color"]).is_err());
        assert!(run(&["--color", "ultraviolet"]).is_err());
        assert!(run(&["--color", "hue:999"]).is_err());
        assert!(run(&["--bogus"]).is_err());
    }
}
