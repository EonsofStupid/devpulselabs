//! The checklist's own state (R323 part 5): which items are ticked, and
//! when, for each tick's pop. Presenter law: a tap anywhere ticks the next
//! open item — never hunt for a box; once all are ticked, the beat has the
//! tap.

use crate::machine::Machine;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    /// When each ticked item was ticked, top first: the first
    /// `checked_at.len()` items are done.
    pub checked_at: Vec<f64>,
}

impl Machine for State {
    fn tap(&mut self, slide: &dpl_doc::Slide, _part: Option<&str>, now: f64) -> bool {
        if self.checked_at.len() < slide.items("items").len() {
            self.checked_at.push(now);
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taps_tick_the_next_item_until_all_are_done() {
        let mut slide = dpl_doc::Slide::new("checklist@1");
        slide.blocks = vec![dpl_doc::Block::Data {
            id: "items".into(),
            value: serde_json::json!(["one", "two"]),
        }];
        let mut state = State::default();
        assert!(state.tap(&slide, None, 1.0));
        assert!(
            state.tap(&slide, Some("items/0"), 2.0),
            "any part ticks the next"
        );
        assert_eq!(state.checked_at, vec![1.0, 2.0]);
        assert!(!state.tap(&slide, None, 3.0), "all done: the beat has it");
    }
}
