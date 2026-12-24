//! Passwords and tokens for integrations (OBS, Home Assistant) live in the system's credential
//! store (Windows Credential Manager, macOS Keychain, the Secret Service on Linux), never in the settings file.
//!
//! **A read can wait for the user**: a locked store on Linux shows its own window and answers when the
//! password is typed, minutes later (CatJak's test, PR #29: HubDeck had no window, no tray and a dark deck
//! until then). So nothing on the start path, on the window's thread or holding the engine's lock reads
//! here; each service reads its own on its own thread.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

const SERVICE: &str = "HubDeck";

/// Names the store did not give because it was closed (the user dismissed its window).
static CLOSED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// A test copy's own secrets (`secrets.json` in its folder): what it saves never lands among the user's, which every
/// copy on the computer shares. It still reads the user's where it has none of its own.
fn of_a_test_copy() -> Option<(std::path::PathBuf, BTreeMap<String, String>)> {
    let file = crate::automation::get()?.data_dir.join("secrets.json");
    let kept = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    Some((file, kept))
}

pub fn get(name: &str) -> Option<String> {
    if let Some(own) = of_a_test_copy().and_then(|(_, mut kept)| kept.remove(name)) {
        return Some(own).filter(|s| !s.is_empty());
    }
    let read = keyring::Entry::new(SERVICE, name).and_then(|e| e.get_password());
    let closed = matches!(&read, Err(e) if !matches!(e, keyring::Error::NoEntry));
    let mut list = CLOSED.lock().unwrap_or_else(|e| e.into_inner());
    let news = closed && list.insert(name.to_string());
    if !closed {
        list.remove(name);
    }
    drop(list);
    if let (true, Err(e)) = (news, &read) {
        log::warn!("the system's password store did not give {name}: {e}");
    }
    read.ok().filter(|s| !s.is_empty())
}

/// What to say when a password is missing: `unset`, or that the store it lies in was closed.
pub fn missing(name: &str, unset: &str) -> String {
    let closed = CLOSED.lock().unwrap_or_else(|e| e.into_inner()).contains(name);
    if closed { "the system's password store is locked, so HubDeck cannot read what you saved: unlock it, then start HubDeck again".into() } else { unset.into() }
}

/// Store a secret; an empty value deletes it.
pub fn set(name: &str, value: &str) -> Result<(), String> {
    if let Some((file, mut kept)) = of_a_test_copy() {
        kept.insert(name.to_string(), value.to_string());
        return serde_json::to_vec(&kept).map_err(|e| e.to_string()).and_then(|b| std::fs::write(file, b).map_err(|e| e.to_string()));
    }
    let entry = keyring::Entry::new(SERVICE, name).map_err(|e| e.to_string())?;
    if value.is_empty() {
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    } else {
        entry.set_password(value).map_err(|e| e.to_string())
    }
}
