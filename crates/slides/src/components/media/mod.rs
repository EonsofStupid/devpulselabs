//! Media frame — the drop-anything slide (W11). An imported image, video,
//! PDF page, or session replay, rendered FULL-BLEED. This is the template the
//! Library "Make slide" gesture stamps onto raw media: the slide itself is
//! DATA (a `dpl_doc::Block::Media`); the one renderer paints it, in the
//! gallery and on every real slide alike.
//!
//! Presenter law: a still rests; a looping video is a rest state by
//! construction. Nothing auto-advances.
//!
//! The renderer paints every slot from the contract's layout.

crate::component_contract!(include_str!("component.json"));
