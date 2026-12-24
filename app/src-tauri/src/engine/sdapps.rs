//! `applicationDidLaunch` and `applicationDidTerminate` for Stream Deck plugins: the programs a plugin's manifest names
//! (`ApplicationsToMonitor`) are looked for while that plugin is connected, and it hears of each that starts or ends. One
//! that runs already when the plugin connects is told at once, as Stream Deck does.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use serde_json::{Value, json};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

const EVERY: Duration = Duration::from_secs(3);

/// A plugin and the programs it asks about.
pub type Asks = (String, Vec<String>);

/// Which of the asked programs run, as last told: (plugin, program).
#[derive(Default)]
struct Told(HashMap<(String, String), bool>);

impl Told {
    /// The messages due now. `running`: lower-case names of the processes.
    fn news(&mut self, asks: &[Asks], running: &HashSet<String>) -> Vec<(String, Value)> {
        // a plugin that went and comes again is told anew
        self.0.retain(|(p, _), _| asks.iter().any(|(q, _)| q == p));
        let mut out = Vec::new();
        for (plugin, names) in asks {
            for name in names {
                let on = running.contains(&name.to_lowercase());
                let was = self.0.insert((plugin.clone(), name.clone()), on).unwrap_or(false);
                if on != was {
                    let event = if on { "applicationDidLaunch" } else { "applicationDidTerminate" };
                    out.push((plugin.clone(), json!({"event": event, "payload": {"application": name}})));
                }
            }
        }
        out
    }
}

/// Looks every few seconds, and at nothing while no connected plugin asks.
pub fn watch(asks: impl Fn() -> Vec<Asks> + Send + 'static, tell: impl Fn(&str, &Value) + Send + 'static) {
    let spawned = std::thread::Builder::new().name("plugins' programs".into()).spawn(move || {
        let mut told = Told::default();
        let mut system = System::new();
        loop {
            std::thread::sleep(EVERY);
            let asks = asks();
            let running = if asks.is_empty() {
                HashSet::new()
            } else {
                // names only: no command lines, no memory
                system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
                system.processes().values().map(|p| p.name().to_string_lossy().to_lowercase()).collect()
            };
            for (plugin, message) in told.news(&asks, &running) {
                log::info!("plugin {plugin}: {} {}", message["event"].as_str().unwrap_or(""), message["payload"]["application"].as_str().unwrap_or(""));
                tell(&plugin, &message);
            }
        }
    });
    if let Err(e) = spawned {
        log::warn!("plugins' programs: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plugin_hears_of_its_programs_once_and_again_after_it_came_back() {
        let asks = vec![("a".to_string(), vec!["StarCitizen.exe".to_string()]), ("b".to_string(), vec!["OBS64.exe".to_string()])];
        let run = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<HashSet<_>>();
        let mut t = Told::default();
        assert!(t.news(&asks, &run(&["explorer.exe"])).is_empty(), "not running is no news at the start");
        let on = t.news(&asks, &run(&["starcitizen.exe"]));
        assert_eq!(on, [("a".to_string(), json!({"event": "applicationDidLaunch", "payload": {"application": "StarCitizen.exe"}}))], "in the name's own letters");
        assert!(t.news(&asks, &run(&["starcitizen.exe"])).is_empty());
        assert_eq!(t.news(&asks[1..], &run(&["starcitizen.exe"])), []);
        assert_eq!(t.news(&asks, &run(&["starcitizen.exe"])).len(), 1, "the plugin was started again");
        assert_eq!(t.news(&asks, &run(&[]))[0].1["event"], "applicationDidTerminate");
    }
}
