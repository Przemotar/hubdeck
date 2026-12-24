//! Switch a monitor's video source over DDC/CI on Windows.

use std::sync::OnceLock;

use crossbeam_channel::{Sender, unbounded};
use serde_json::Value;
use windows::Win32::Devices::Display::{GetVCPFeatureAndVCPFeatureReply, PHYSICAL_MONITOR, SetVCPFeature};

use super::Msg;
use super::actions::{param_f64, param_str};
use super::brightness::{Which, platform::with_monitors};
use super::exec::InputEvent;

const INPUT_SOURCE: u8 = 0x60;
enum Command {
    Select(u8),
    Cycle { inputs: Vec<u8>, delta: i32 },
    Read,
}

static WORKER: OnceLock<Sender<(usize, Command)>> = OnceLock::new();
static ENGINE: OnceLock<Sender<Msg>> = OnceLock::new();

pub fn init(engine: Sender<Msg>) {
    let _ = ENGINE.set(engine);
}

fn input_code(params: &Value, input: &str, custom: &str, default: u8) -> Result<u8, String> {
    match param_str(params, input) {
        "" => Ok(default),
        "custom" => {
            let code = param_f64(params, custom, f64::from(default));
            if !(1.0..=255.0).contains(&code) || code.fract() != 0.0 {
                return Err("monitor input code must be a whole number from 1 to 255".into());
            }
            Ok(code as u8)
        }
        value => value.parse::<u8>().ok().filter(|n| *n > 0).ok_or_else(|| "invalid monitor input code".into()),
    }
}

pub fn run(params: &Value, event: InputEvent) -> Result<(), String> {
    let mode = param_str(params, "mode");
    let input_a = || input_code(params, "input", "customInput", 17);
    let command = match (mode, event) {
        ("read", InputEvent::Press(true)) => Command::Read,
        ("toggle", InputEvent::Press(true)) => Command::Cycle { inputs: cycle_inputs(params, "")?, delta: 1 },
        (_, InputEvent::Press(true)) => Command::Select(input_a()?),
        ("cycle", InputEvent::Turn(delta)) if delta != 0 => Command::Cycle { inputs: cycle_inputs(params, param_str(params, "cycleInputs"))?, delta: i32::from(delta) },
        ("toggle", InputEvent::Turn(delta)) if delta % 2 != 0 => Command::Cycle { inputs: cycle_inputs(params, "")?, delta: 1 },
        _ => return Ok(()),
    };
    let monitor = match param_str(params, "monitor") {
        "" => 1,
        value => value.parse::<usize>().ok().filter(|n| *n > 0).ok_or("invalid monitor number")?,
    };
    let worker = WORKER.get_or_init(|| {
        let (tx, rx) = unbounded::<(usize, Command)>();
        std::thread::Builder::new()
            .name("monitor-input".into())
            .spawn(move || {
                while let Ok((monitor, command)) = rx.recv() {
                    let result = execute(monitor, &command);
                    if let Some(engine) = ENGINE.get() {
                        let message = match result {
                            Ok(input) if matches!(command, Command::Read) => Msg::IntegrationFeedback(format!("Input code {input}")),
                            Ok(input) => {
                                // a turn goes through its list; the source picked by a key stands alone
                                let (inputs, step) = if let Command::Cycle { inputs, delta } = &command { (inputs.as_slice(), delta.signum()) } else { (&[][..], 1) };
                                let at = inputs.iter().position(|i| *i == input);
                                let names = if at.is_some() { inputs.iter().map(|i| input_label(*i)).collect() } else { vec![input_label(input)] };
                                Msg::InputChosen(super::exec::Picked { names, at: at.unwrap_or(0), step })
                            }
                            Err(message) => Msg::IntegrationError { source: "Monitor input".into(), message },
                        };
                        let _ = engine.send(message);
                    }
                }
            })
            .expect("spawn monitor input thread");
        tx
    });
    worker.send((monitor, command)).map_err(|_| "monitor input worker stopped".into())
}

fn cycle_inputs(params: &Value, list: &str) -> Result<Vec<u8>, String> {
    let inputs = if list.trim().is_empty() {
        vec![input_code(params, "input", "customInput", 17)?, input_code(params, "inputB", "customInputB", 18)?]
    } else {
        list.split(',')
            .map(|item| item.trim().parse::<u8>().ok().filter(|n| *n > 0).ok_or_else(|| format!("invalid monitor input code {item:?}, enter decimal codes from 1 to 255")))
            .collect::<Result<Vec<_>, _>>()?
    };
    let mut unique = Vec::new();
    for input in inputs {
        if !unique.contains(&input) {
            unique.push(input);
        }
    }
    if unique.len() < 2 {
        return Err("choose at least two different monitor inputs".into());
    }
    Ok(unique)
}

fn execute(monitor: usize, command: &Command) -> Result<u8, String> {
    let run = |display: &PHYSICAL_MONITOR| {
        let handle = display.hPhysicalMonitor;
        let read = || {
            let mut current = 0;
            // SAFETY: the handle is valid inside the callback and current is writable.
            let replied = unsafe { GetVCPFeatureAndVCPFeatureReply(handle, INPUT_SOURCE, None, &mut current, None) };
            // Some monitors include unrelated data in the high byte of the input reply.
            (replied != 0).then_some((current & 0xff) as u8).ok_or_else(|| format!("monitor {monitor} did not report its current input over DDC/CI"))
        };
        let input = match command {
            Command::Select(input) => *input,
            Command::Read => return read(),
            Command::Cycle { inputs, delta } => {
                let current = read()?;
                let index = match inputs.iter().position(|input| *input == current) {
                    Some(index) => (index as i32 + delta).rem_euclid(inputs.len() as i32) as usize,
                    None if *delta < 0 => inputs.len() - 1,
                    None => 0,
                };
                if inputs[index] == current {
                    return Ok(current);
                }
                inputs[index]
            }
        };
        // SAFETY: the physical monitor handle is valid inside the callback.
        let written = unsafe { SetVCPFeature(handle, INPUT_SOURCE, u32::from(input)) };
        if written != 0 { Ok(input) } else { Err(format!("monitor {monitor} did not accept DDC/CI input {input}")) }
    };
    let results = with_monitors(Which::One(monitor), |display| Some(run(display)))?;
    results.into_iter().next().unwrap_or_else(|| Err(format!("monitor {monitor} was not found")))
}

fn input_label(input: u8) -> String {
    match input {
        15 => "DisplayPort 1".into(),
        16 => "DisplayPort 2".into(),
        17 => "HDMI 1".into(),
        18 => "HDMI 2".into(),
        27 => "USB-C".into(),
        _ => format!("Input {input}"),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn inputs_come_from_the_list_the_custom_code_or_the_defaults() {
        assert_eq!(cycle_inputs(&json!({}), ""), Ok(vec![17, 18]));
        assert_eq!(cycle_inputs(&json!({"input": "15", "inputB": "custom", "customInputB": 27}), ""), Ok(vec![15, 27]));
        // the typed list wins over A and B; a code twice counts once
        assert_eq!(cycle_inputs(&json!({"input": "15"}), " 17, 15 ,17"), Ok(vec![17, 15]));
    }

    #[test]
    fn a_list_that_cannot_be_cycled_is_refused() {
        assert!(cycle_inputs(&json!({}), "17").is_err());
        assert!(cycle_inputs(&json!({}), "17, 300").is_err());
        assert!(cycle_inputs(&json!({}), "17, 0").is_err());
        assert!(cycle_inputs(&json!({"input": "17", "inputB": "17"}), "").is_err());
        assert!(input_code(&json!({"input": "custom", "customInput": 1.5}), "input", "customInput", 17).is_err());
    }
}
