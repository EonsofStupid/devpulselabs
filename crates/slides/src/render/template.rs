//! A component's own values as a slide, and its gallery card painted by the
//! one renderer.

use super::render;
use egui::Ui;

/// A template's own values (its contract's shape: one key per slot, prop
/// and axis) as a slide document — what its gallery card paints through the
/// one renderer (LS4a: no template hand-paints).
pub fn slide_of(
    contract: &dpl_doc::component::ComponentContract,
    values: &serde_json::Value,
) -> dpl_doc::Slide {
    let pick = |ids: &mut dyn Iterator<Item = &str>| -> serde_json::Map<String, serde_json::Value> {
        ids.filter_map(|id| values.get(id).map(|v| (id.to_owned(), v.clone())))
            .collect()
    };
    let content = pick(&mut contract.slots.iter().map(|s| s.id.as_str()));
    let props = pick(&mut contract.props.iter().map(|p| p.id.as_str()));
    let variant = contract
        .variant_axes
        .iter()
        .filter_map(|axis| {
            values
                .get(&axis.id)
                .and_then(serde_json::Value::as_str)
                .map(|option| (axis.id.clone(), option.to_owned()))
        })
        .collect();
    dpl_doc::slide_from_parts(contract, &content, &props, &variant)
        .unwrap_or_else(|| dpl_doc::Slide::new(format!("{}@1", contract.id)))
}

/// A migrated template's gallery card (LS4a): its own values as a slide,
/// painted by the one renderer against the standalone styling, on the
/// template's clock.
pub(crate) fn paint_template(
    ui: &mut Ui,
    contract: &dpl_doc::component::ComponentContract,
    values: &serde_json::Value,
    clock: &mut crate::motion::Clock,
) {
    let rect = ui.max_rect();
    let mut slide = slide_of(contract, values);
    // On the bare well, like every gallery card not yet moved: the component,
    // not a theme.
    slide.background.get_or_insert(dpl_doc::Background::None);
    let now = ui.input(|i| i.time);
    let t0 = clock.tick(now);
    render(ui, rect, &slide, standalone(), now, t0);
    ui.allocate_rect(rect, egui::Sense::hover());
}

/// The styling every gallery card paints with: the component, not a theme.
fn standalone() -> &'static dpl_doc::Styling {
    static STANDALONE: std::sync::OnceLock<dpl_doc::Styling> = std::sync::OnceLock::new();
    STANDALONE.get_or_init(dpl_doc::Styling::standalone)
}

/// A gallery card whose component has a state machine of its own (R323
/// part 5, M5a): painted as the show paints it, at beat 0 on its own
/// visit, so a tap on the card reaches the machine through the one tap
/// rule (`Live::tap`).
pub(crate) fn paint_live(
    ui: &mut Ui,
    contract: &dpl_doc::component::ComponentContract,
    values: &serde_json::Value,
    clock: &mut crate::motion::Clock,
    live: &mut crate::live::Live,
) {
    let rect = ui.max_rect();
    let mut slide = slide_of(contract, values);
    slide.background.get_or_insert(dpl_doc::Background::None);
    let now = ui.input(|i| i.time);
    let t0 = clock.tick(now);
    let map = super::render_step(
        ui,
        rect,
        &slide,
        standalone(),
        0,
        crate::motion::Beat { now, t0 },
        live,
    );
    let response = ui.allocate_rect(rect, egui::Sense::click());
    if let Some(at) = response
        .interact_pointer_pos()
        .filter(|_| response.clicked())
    {
        live.tap(&map, &slide, 0, at, now);
    }
    if live.moving(now) {
        ui.ctx().request_repaint();
    }
}
