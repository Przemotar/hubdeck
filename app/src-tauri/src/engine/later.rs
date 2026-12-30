//! What a worker (the camera, the lamps) answers for a control that was turned or pressed: the turn itself was done beside
//! the deck, and this puts its level, or its trouble, where an action that runs here puts them.

use std::time::Instant;

use super::Worker;
use super::exec::Feedback;
use super::profile::Binding;

/// How much is set now (0..=1) and what the dial says of it ("" = the control's own name), or what went wrong.
pub type Turned = Result<(f32, String), String>;

impl Worker {
    pub(super) fn turned_later(&mut self, place: &str, b: &Binding, result: Turned) {
        let control = place.split_once('|').map_or(place, |(_, c)| c);
        let (hub, on_deck) = self.of_place(place);
        let is_key = control.rsplit('/').next().is_some_and(|c| c.starts_with("keys."));
        let was_failed = self.failed_keys.remove(place).is_some();
        match result {
            Ok((value, says)) => {
                self.levels.insert(on_deck, value);
                self.update_leds();
                self.level_turned(b, value, None);
                let own = || b.look.label.as_deref().map(|l| l.replace('\n', " ").trim().to_string()).filter(|l| !l.is_empty());
                let caption = if says.is_empty() { own().or_else(|| super::actions::find(&b.action).map(|a| super::localize::say(a.name).to_string())).unwrap_or_default() } else { says };
                self.feedback = Some((Feedback { value: Some(value), caption }, Instant::now()));
                self.feedback_look = Some(b.look.clone());
                self.dial_dirty = true;
            }
            Err(message) => {
                log::warn!("{place}: {message}");
                self.tell_error(hub, control, &message);
                self.trouble_of(b, &message);
                if is_key {
                    self.failed_keys.insert(place.to_string(), message);
                }
            }
        }
        if was_failed != self.failed_keys.contains_key(place) {
            self.redraw_keys();
        }
    }
}
