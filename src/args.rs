use std::time::Duration;

pub const USAGE: &str = "\
snake - watch a snake play itself by loosely following a hamiltonian cycle

USAGE
  snake [OPTIONS]

OPTIONS
  -s, --speed <N>   steps per second                         (default 200)
  -a, --autoplay    start a new game whenever one ends
  -h, --help        show this help

KEYS
  q                 quit
";

pub const DEFAULT_SPEED: f64 = 200.0;

#[derive(Debug, PartialEq)]
pub struct Args {
    pub step_delay: Duration,
    pub auto_replay: bool,
}

#[derive(Debug, PartialEq)]
pub enum Parsed {
    Run(Args),
    Help,
}

pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Parsed, String> {
    let mut speed: f64 = DEFAULT_SPEED;
    let mut auto_replay: bool = false;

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
                speed = parse_speed(&value)?;
            }
            _ => return Err(format!("unknown argument '{arg}'")),
        }
    }

    Ok(Parsed::Run(Args { step_delay: Duration::from_secs_f64(1.0 / speed), auto_replay }))
}

fn parse_speed(value: &str) -> Result<f64, String> {
    match value.trim().parse::<f64>() {
        Ok(v) if v.is_finite() && v > 0.0 => Ok(v),
        _ => Err(format!("speed must be a positive number of steps per second, got '{value}'")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<Parsed, String> {
        parse(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn defaults_match_the_old_hyperparameters() {
        let expected = Args { step_delay: Duration::from_millis(5), auto_replay: false };
        assert_eq!(run(&[]), Ok(Parsed::Run(expected)));
    }

    #[test]
    fn parses_flags() {
        let expected = Args { step_delay: Duration::from_millis(20), auto_replay: true };
        assert_eq!(run(&["--speed", "50", "-a"]), Ok(Parsed::Run(expected)));
        let Ok(Parsed::Run(a)) = run(&["--speed=2.5"]) else { panic!() };
        assert_eq!(a.step_delay, Duration::from_millis(400));
        assert_eq!(run(&["-h"]), Ok(Parsed::Help));
    }

    #[test]
    fn rejects_bad_input() {
        assert!(run(&["--speed"]).is_err());
        assert!(run(&["--speed", "0"]).is_err());
        assert!(run(&["--speed", "fast"]).is_err());
        assert!(run(&["--bogus"]).is_err());
    }
}
