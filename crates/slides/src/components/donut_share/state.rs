//! The donut's own state (R323 part 5): which slice is pulled out. A tap on
//! a slice toggles it; a tap anywhere else puts it back; with nothing pulled
//! out, the beat has the tap.

use crate::machine::Machine;
use crate::render::body::item_of;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    /// The pulled-out slice: its share shows in the centre.
    pub selected: Option<usize>,
}

impl Machine for State {
    fn tap(&mut self, _slide: &dpl_doc::Slide, part: Option<&str>, _now: f64) -> bool {
        match part.and_then(item_of).filter(|(slot, _)| *slot == "slices") {
            Some((_, n)) => {
                self.selected = (self.selected != Some(n)).then_some(n);
                true
            }
            None if self.selected.is_some() => {
                self.selected = None;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slice_toggles_and_a_tap_elsewhere_puts_it_back() {
        let slide = dpl_doc::Slide::new("donut-share@1");
        let mut state = State::default();
        assert!(
            !state.tap(&slide, None, 0.0),
            "nothing out: the beat has it"
        );
        assert!(state.tap(&slide, Some("slices/1"), 0.0));
        assert_eq!(state.selected, Some(1));
        assert!(state.tap(&slide, Some("slices/2"), 0.0));
        assert_eq!(state.selected, Some(2), "another slice takes over");
        assert!(state.tap(&slide, Some("slices/2"), 0.0));
        assert_eq!(state.selected, None, "the same slice goes back");
        assert!(state.tap(&slide, Some("slices/0"), 0.0));
        assert!(
            state.tap(&slide, Some("center"), 0.0),
            "off the ring puts it back"
        );
        assert_eq!(state.selected, None);
    }
}
