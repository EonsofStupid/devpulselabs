# CS1: the chat window's layout

The pass plan for CS1 ([chat program](chat-native-program.md) §4.8.5, ruled
by the operator 2026-12-15, with four answers). Deleted when it lands.

## 1. Context

Today the chat window's top row is a tab strip: General, one tab per
connected AI, More AIs, Content and Social. Each AI's chats sit flat in the
rail, and Recent chats falls below the fold (known broken #21). The ruling:
- the top bar names the open chat;
- the rail holds everything else: each activated AI unfolds its own chats.

## 2. Goal and non-goals

**Goal.** The design in §4.8.5, on the real window, approved by the operator
before it merges.

**Not in CS1:**
- the project root as a real identity (CS2: today chats group by their
  workspace string);
- the context boundary (CS3);
- unread counts for AI chats, which nothing records yet. The AI row counts
  running chats.

## 3. Ground truth (read 2026-12-15 on `183cd981`)

- **The top bar:**
  - the strip is `title_and_tabs` (`crates/chat/window/src/lib.rs`
    2423–2593) with `ModeTab`;
  - the state is `domain`, `ai_tab` (`AiTab`) and `tab_model`, with
    `connected_tabs`/`focused_provider_tab` feeding six callers;
  - the conversation header is `general_header` and the provider row
    (3870–3922).
- **The rail:**
  - `ai_sidebar` paints `provider_roster` and `session_groups`, flat across
    AIs, over a 128–152 px footer;
  - the presence rail is `presence_rail`.
- **Content and Social** each have a sidebar and a pane;
  `compact_picker_overlay` already hosts a sidebar in a window.
- **"Add an AI"** is `SetOverlay(Some(DomainOverlay::ProviderCatalog))`.
- **The shell's accordion** is inline in `rail()`
  (`crates/shell/src/lib.rs` 1757–1927), and allows one open at a time.

## 4. Steps

1. **Lift the accordion.** `cl::patterns::accordion_body(ui, id, open,
   full_height, add_rows)` is the unfold animation and the clipped body. The
   caller holds the open state. The shell rail calls it, and its tests stay
   as they are.
2. **The rail's model** (`crates/chat/window/src/rail.rs`, no painting):
   - the activated AIs;
   - each AI's chats: live and saved, General first, then by workspace,
     newest first, the latest five until "Show all";
   - the open set, where the open chat's AI is always open;
   - a find filter by title.

   Unit tests.
3. **The rail.** From the top:
   - Find a chat and New chat;
   - General (Clyffy), pinned;
   - each activated AI as one accordion row: accent dot, name, state, and
     how many of its chats are running;
   - Add an AI;
   - People and Content as icons: counts on hover, an overlay on click;
   - Rooms & roles, Interaction Library and Settings, as today.
4. **The overlays.** `DomainOverlay::People` and `DomainOverlay::Content`
   host today's Social and Content views. Their sidebars and panes are
   reused, not rewritten.
5. **The top bar names the open chat:** its title (renamed in place,
   through a new intent that writes the session's title), the AI or AIs in
   it, its project and its state. General's header folds in, so each fact
   shows once.
6. **The narrow rail** shows icons with tooltips; an AI's icon opens its
   chats as a flyout. From the top: New chat, General, each signed-in AI,
   Add an AI, People and Content, and the whole rail in a list. The flyout
   and the wide rail paint one shared chat list.
7. **Delete what CS1 replaces:**
   - the tabs: `AiTab`, `SelectProviderTab`, `SelectMoreAis`,
     `connected_tabs`, `focused_provider_tab`, `provider_tab_header`,
     `ModeTab`;
   - the More AIs page;
   - the tab pilot ids;
   - the More AIs proof modes;
   - *(amended 2026-12-15, reality: the overlays of step 4 replaced
     them)* the full-page Content and Social views: `ChatDomain`,
     `SelectDomain`, the per-domain view state, and the composer's Content
     and Social branches. One `overlay` field remains.

   General's backing moves to `SelectClyffy`. What a deleted view said
   moves, not drops:
   - More AIs' next step, scan words and reason go onto the catalog's
     tiles, and the catalog lists the AIs you can act on first;
   - the Social composer's disabled Send, with the transport's reason,
     goes into the People overlay;
   - the Social and Content proof modes open the overlays.
8. **Tests, scenarios, proof:**
   - the window tests and the eight scenarios that named tabs are rewritten;
   - new: a two-AI switch scenario, and a People/Content overlay scenario;
   - shots at 1100×700, 1440×900 and 720×560.

## 5. Wiring

The window only paints and asks. The host keeps:
- the runtime's sessions;
- the history catalog;
- the archive, to which a rename's title is written.

New intents: `ToggleAiRow`, `ShowAllChats`, `FindChats`, `RenameChat`,
and `SetOverlay(People | Content)`. Gone: `SelectProviderTab`,
`SelectMoreAis`, `SelectDomain`. The runtime gains `rename_session`
(trimmed; an empty or overlong name is refused); the host's autosave
keeps the archive, so a rename needs no host change.

## 6. Proof

- **Unit tests:** the rail model's grouping, ordering, cap and open set.
- **Window tests:** no tab row; two AIs open; the top bar follows the
  selected chat; renaming; the overlays; the narrow rail.
- **Shots** of the real window at the three sizes, sequentially.
- **The operator's review** on the rebuilt exe, after the merge on the
  local gate (R304; the operator, 2026-12-15: merge on green).

## 7. Risks

- Scenario and test churn: pilot ids are kept where the thing is the same
  (`PROVIDERS_ID`, `SESSIONS_ID`, `HISTORY_SECTION_ID`, `CLYFFY_ROW_ID`,
  `NEW_CHAT_ID`, `PROVIDER_CATALOG_ID`).
- The drift ratchet: new rail code uses ColdLight patterns and tokens only.
- The shell lift touches the hub rail; its tests guard it.

## 8. Evidence

- Step 1: `cl::patterns::unfold` and `accordion_body`; the shell rail uses
  them; shell tests pass (37).
- Step 2: `rail.rs` model with unit tests.
- Steps 3–4: the rail and the People/Content overlays; window tests 97.
- Step 5: `open_chat.rs`; runtime `rename_session` with its test; window
  tests cover the bar, renaming (Enter keeps, Esc leaves) and the bar at
  720 px.
- Steps 6–7: the narrow rail with its flyout test; the tabs, More AIs,
  `ChatDomain` and the full-page views deleted; window tests 96, core 29,
  ColdLight 73.
- Step 8: the eight scenarios rewritten (`chat-two-ais`,
  `chat-catalog-setup`, `chat-general-composer` replace the tab ones);
  every target id checked against the code. Real-window shots
  (`chat-native-proof`, new states `two-ais` and `two-ais-large`):
  `docs/proof/cs1-two-ais-1100x700.png`, `cs1-two-ais-1440x900.png`,
  `cs1-narrow-720x560.png`, `cs1-people-overlay.png`.
