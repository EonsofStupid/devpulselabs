//! The chat rail's model (CS1, chat program §4.8.5): which chats unfold
//! under an AI, in what order and how many, and which AIs are open. No
//! painting and no IO: the window builds [`RailChat`]s from its live
//! sessions and the transcripts on this machine, and paints what this says.

use dpl_ai_core::provider::ProviderId;
use dpl_chat_core::{ChatSessionId, SessionState};
use dpl_chat_store::HistoryLocator;
use std::collections::{BTreeMap, BTreeSet};

/// How many chats an AI shows before "Show all".
pub(crate) const LATEST: usize = 5;

/// The heading of chats tied to no project.
pub(crate) const GENERAL: &str = "General";

/// Which chat a row opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChatKey {
    Live(ChatSessionId),
    Saved(HistoryLocator),
}

/// One chat as the rail lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RailChat {
    pub(crate) key: ChatKey,
    pub(crate) title: String,
    /// The project it belongs to; empty for a general chat.
    pub(crate) workspace: String,
    /// A live chat's state; `None` for a saved transcript.
    pub(crate) state: Option<SessionState>,
    /// Larger is newer. Live chats outrank every saved one.
    pub(crate) recency: u64,
}

/// One AI's chats, ready to paint: grouped General first, then by project,
/// each group newest first; and how many more "Show all" would reveal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Unfolded {
    pub(crate) groups: Vec<(String, Vec<RailChat>)>,
    pub(crate) hidden: usize,
}

/// Orders, filters and caps one AI's chats. `find` keeps the chats whose
/// title contains it (ignoring case). The newest [`LATEST`] are shown unless
/// `show_all`, and the cap is taken before grouping, so the newest chats are
/// the ones shown whatever project they belong to.
pub(crate) fn unfold_chats(mut chats: Vec<RailChat>, find: &str, show_all: bool) -> Unfolded {
    let find = find.trim().to_lowercase();
    if !find.is_empty() {
        chats.retain(|chat| chat.title.to_lowercase().contains(&find));
    }
    chats.sort_by(|a, b| b.recency.cmp(&a.recency));
    let hidden = if show_all {
        0
    } else {
        chats.len().saturating_sub(LATEST)
    };
    if !show_all {
        chats.truncate(LATEST);
    }
    // General first (`false` sorts first), then projects by name.
    let mut grouped: BTreeMap<(bool, String), Vec<RailChat>> = BTreeMap::new();
    for chat in chats {
        let project = chat.workspace.trim().to_owned();
        let key = if project.is_empty() {
            (false, GENERAL.to_owned())
        } else {
            (true, project)
        };
        grouped.entry(key).or_default().push(chat);
    }
    Unfolded {
        groups: grouped
            .into_iter()
            .map(|((_, heading), chats)| (heading, chats))
            .collect(),
        hidden,
    }
}

/// How many of an AI's chats are working right now.
pub(crate) fn running(chats: &[RailChat]) -> usize {
    chats
        .iter()
        .filter(|chat| chat.state == Some(SessionState::Running))
        .count()
}

/// Which AIs are open in the rail, which show every chat, and the find
/// text. Several AIs may be open at once, and the open chat's AI always is.
/// Kept for the window's life.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RailState {
    open: BTreeSet<ProviderId>,
    show_all: BTreeSet<ProviderId>,
    pub(crate) find: String,
}

impl RailState {
    /// Whether `provider` is open: opened by the operator, or the AI of the
    /// chat that is open now.
    pub(crate) fn is_open(&self, provider: ProviderId, current: Option<ProviderId>) -> bool {
        current == Some(provider) || self.open.contains(&provider)
    }

    /// Opens or closes `provider`. The open chat's AI stays open: closing it
    /// would hide the chat the operator is in.
    pub(crate) fn toggle(&mut self, provider: ProviderId, current: Option<ProviderId>) {
        if current == Some(provider) {
            self.open.insert(provider);
            return;
        }
        if !self.open.remove(&provider) {
            self.open.insert(provider);
        }
    }

    pub(crate) fn shows_all(&self, provider: ProviderId) -> bool {
        self.show_all.contains(&provider)
    }

    pub(crate) fn show_all(&mut self, provider: ProviderId) {
        self.show_all.insert(provider);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(id: u64, title: &str, workspace: &str, recency: u64) -> RailChat {
        RailChat {
            key: ChatKey::Live(ChatSessionId(id)),
            title: title.to_owned(),
            workspace: workspace.to_owned(),
            state: Some(SessionState::Idle),
            recency,
        }
    }

    fn titles(unfolded: &Unfolded) -> Vec<(String, Vec<String>)> {
        unfolded
            .groups
            .iter()
            .map(|(heading, chats)| {
                (
                    heading.clone(),
                    chats.iter().map(|chat| chat.title.clone()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn general_comes_first_then_projects_each_newest_first() {
        let unfolded = unfold_chats(
            vec![
                chat(1, "old dpl", "DevPULSE", 1),
                chat(2, "loose idea", "", 5),
                chat(3, "new dpl", "DevPULSE", 9),
                chat(4, "site", "Acme", 7),
            ],
            "",
            false,
        );
        assert_eq!(
            titles(&unfolded),
            [
                ("General".to_owned(), vec!["loose idea".to_owned()]),
                ("Acme".to_owned(), vec!["site".to_owned()]),
                (
                    "DevPULSE".to_owned(),
                    vec!["new dpl".to_owned(), "old dpl".to_owned()]
                ),
            ]
        );
        assert_eq!(unfolded.hidden, 0);
    }

    #[test]
    fn the_newest_five_show_until_show_all() {
        let chats: Vec<RailChat> = (0..8)
            .map(|n| chat(n, &format!("chat {n}"), "DevPULSE", n))
            .collect();
        let capped = unfold_chats(chats.clone(), "", false);
        let shown: Vec<_> = capped.groups[0].1.iter().map(|c| c.recency).collect();
        assert_eq!(shown, [7, 6, 5, 4, 3], "the newest, whatever the project");
        assert_eq!(capped.hidden, 3);
        let all = unfold_chats(chats, "", true);
        assert_eq!(all.groups[0].1.len(), 8);
        assert_eq!(all.hidden, 0);
    }

    #[test]
    fn find_keeps_the_chats_whose_title_matches() {
        let unfolded = unfold_chats(
            vec![
                chat(1, "Choice poll redesign", "DevPULSE", 1),
                chat(2, "Rail fix", "DevPULSE", 2),
            ],
            "  POLL ",
            false,
        );
        assert_eq!(
            titles(&unfolded),
            [(
                "DevPULSE".to_owned(),
                vec!["Choice poll redesign".to_owned()]
            )]
        );
    }

    #[test]
    fn running_counts_only_working_chats() {
        let mut busy = chat(1, "a", "", 1);
        busy.state = Some(SessionState::Running);
        let mut saved = chat(2, "b", "", 0);
        saved.state = None;
        assert_eq!(running(&[busy, chat(3, "c", "", 2), saved]), 1);
    }

    #[test]
    fn several_ais_stay_open_and_the_open_chats_ai_always_is() {
        let codex = ProviderId("codex");
        let claude = ProviderId("claude");
        let mut state = RailState::default();
        assert!(!state.is_open(codex, None));
        state.toggle(codex, None);
        state.toggle(claude, None);
        assert!(state.is_open(codex, None) && state.is_open(claude, None));
        state.toggle(claude, None);
        assert!(!state.is_open(claude, None), "a second tap closes it");
        assert!(
            state.is_open(claude, Some(claude)),
            "the open chat's AI is open"
        );
        state.toggle(codex, Some(codex));
        assert!(
            state.is_open(codex, None),
            "closing the open chat's AI is refused, and it stays open after"
        );
        assert!(!state.shows_all(codex));
        state.show_all(codex);
        assert!(state.shows_all(codex));
    }
}
