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
   chats as a flyout.
7. **Delete what CS1 replaces:**
   - the tabs: `AiTab`, `SelectProviderTab`, `SelectMoreAis`,
     `connected_tabs`, `focused_provider_tab`, `provider_tab_header`,
     `ModeTab`;
   - the More AIs page;
   - the tab pilot ids;
   - the More AIs proof modes.

   General's backing moves to `SelectClyffy`.
8. **Tests, scenarios, proof:**
   - the window tests and the eight scenarios that named tabs are rewritten;
   - new: a two-AI switch scenario, and a People/Content overlay scenario;
   - shots at 1100×700, 1440×900 and 720×560.

## 5. Wiring

The window only paints and asks. The host keeps:
- the runtime's sessions;
- the history catalog;
- the archive, to which a rename's title is written.

New intents: `ToggleAiRow`, `ShowAllChats`, `RenameChat`, and
`SetOverlay(People | Content)`.

## 6. Proof

- **Unit tests:** the rail model's grouping, ordering, cap and open set.
- **Window tests:** no tab row; two AIs open; the top bar follows the
  selected chat; renaming; the overlays; the narrow rail.
- **Shots** of the real window at the three sizes, sequentially.
- **The operator's review** before merge.

## 7. Risks

- Scenario and test churn: pilot ids are kept where the thing is the same
  (`PROVIDERS_ID`, `SESSIONS_ID`, `HISTORY_SECTION_ID`, `CLYFFY_ROW_ID`,
  `NEW_CHAT_ID`, `PROVIDER_CATALOG_ID`).
- The drift ratchet: new rail code uses ColdLight patterns and tokens only.
- The shell lift touches the hub rail; its tests guard it.

## 8. Evidence

To fill as steps land.
