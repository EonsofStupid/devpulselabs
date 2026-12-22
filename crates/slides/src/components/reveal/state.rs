//! The reveal's own state (R323 part 5): which rows are open, and when, for
//! each row's pop. Presenter law: a tap anywhere opens the next row; once
//! all are open, the beat has the tap.

use crate::machine::Machine;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    /// When each open row opened, top first: the first
    /// `revealed_at.len()` rows show.
    pub revealed_at: Vec<f64>,
}

impl Machine for State {
    fn tap(&mut self, slide: &dpl_doc::Slide, _part: Option<&str>, now: f64) -> bool {
        if self.revealed_at.len() < slide.items("items").len() {
            self.revealed_at.push(now);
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
    fn taps_open_the_next_row_until_all_show() {
        let mut slide = dpl_doc::Slide::new("reveal@1");
        slide.blocks = vec![dpl_doc::Block::Data {
            id: "items".into(),
            value: serde_json::json!([{"text": "a"}, {"text": "b"}, {"text": "c"}]),
        }];
        let mut state = State::default();
        for at in [1.0, 2.0, 3.0] {
            assert!(state.tap(&slide, None, at));
        }
        assert_eq!(state.revealed_at.len(), 3);
        assert!(!state.tap(&slide, None, 4.0), "all open: the beat has it");
    }
}
