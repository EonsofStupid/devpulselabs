//! A component's own state machine (R323 part 5, M5a): what one component
//! remembers between taps on a visit — the donut's pulled-out slice, the
//! checklist's ticks, the reveal's opened rows.
//!
//! Each machine is a typed state in its component's `state.rs`. The
//! slide's [`crate::live::Live`] holds it as JSON for the visit and offers
//! it a tap after the pop-up and the authored chains, before the beat; a
//! painter reads it through [`crate::render::body::Body::state`]. Where
//! nothing is live (a thumbnail, the wall) it is at rest: its default.

use dpl_doc::Slide;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

/// One component's state machine.
pub trait Machine: Default + Serialize + DeserializeOwned {
    /// A tap on the component; `part` is the part under it (`items/2`,
    /// `slices/0`), if any. True when the machine took the tap; false lets
    /// the deck's beat have it.
    fn tap(&mut self, slide: &Slide, part: Option<&str>, now: f64) -> bool;
}

/// A machine's tap over its state as JSON, the form [`crate::live::Live`]
/// holds: `registry::machine_of` gives one per component.
pub type Tap = fn(&mut Value, &Slide, Option<&str>, f64) -> bool;

/// `M`'s tap over JSON state: read it (the default when absent), tap, and
/// write it back when the machine took the tap.
pub fn tap_as<M: Machine>(state: &mut Value, slide: &Slide, part: Option<&str>, now: f64) -> bool {
    let mut machine = read::<M>(state);
    let took = machine.tap(slide, part, now);
    if took {
        if let Ok(value) = serde_json::to_value(&machine) {
            *state = value;
        }
    }
    took
}

/// `M`'s state from JSON: its default when absent (at rest) or unreadable.
pub fn read<M: Machine>(state: &Value) -> M {
    if state.is_null() {
        return M::default();
    }
    serde_json::from_value(state.clone()).unwrap_or_default()
}
