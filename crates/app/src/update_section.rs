//! Horizontal stepper of the update wizard.

use gpui::{
    div, prelude::*, px, App, ClickEvent, Div, ElementId, FontWeight, SharedString, Window,
};

use crate::theme::{color, Palette};

pub struct StepItem {
    pub id: ElementId,
    pub title: SharedString,
    pub summary: String,
    pub number: usize,
    pub current: bool,
    /// The step was completed earlier (`index < draft.completed`).
    pub done: bool,
    /// Not reachable yet (or the whole wizard is locked).
    pub locked: bool,
}

/// Row of steps joined by thin lines. `on_click` builds the handler of a clickable step by index.
pub fn stepper(
    p: &Palette,
    steps: Vec<StepItem>,
    very_narrow: bool,
    on_click: impl Fn(usize) -> Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>,
) -> Div {
    let muted = color(p.muted);
    let mut row = div().flex().flex_row().items_center().w_full();
    for (index, step) in steps.into_iter().enumerate() {
        let StepItem {
            id,
            title,
            summary,
            number,
            current,
            done,
            locked,
        } = step;
        let completed = done && !current;
        let clickable = !current && !locked;

        if index > 0 {
            row = row.child(
                div()
                    .flex_none()
                    .w(px(if very_narrow { 8. } else { 20. }))
                    .h(px(1.))
                    .mx(px(if very_narrow { 4. } else { 10. }))
                    .bg(color(if done { p.accent } else { p.border })),
            );
        }

        let circle = div()
            .flex_none()
            .w(px(28.))
            .h(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .border_1()
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .map(|el| {
                if current {
                    el.bg(color(p.accent))
                        .border_color(color(p.accent))
                        .text_color(color(p.accent_text))
                        .child(number.to_string())
                } else if completed {
                    el.bg(color(p.info))
                        .border_color(color(p.accent))
                        .text_color(color(p.accent))
                        .child("✓")
                } else {
                    el.border_color(color(p.border))
                        .text_color(muted)
                        .child(number.to_string())
                }
            });

        let show_text = !very_narrow || current;
        let mut text = div().flex().flex_col().min_w_0().ml(px(10.)).child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(title),
        );
        if !locked && !very_narrow && !summary.is_empty() {
            text = text.child(
                div()
                    .text_size(px(12.))
                    .text_color(muted)
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(summary),
            );
        }

        let mut item = div()
            .id(id)
            .flex()
            .flex_row()
            .items_center()
            .min_w_0()
            .text_color(color(p.text))
            .child(circle)
            .when(show_text, |el| el.child(text.flex_1()));
        item = if very_narrow && !current {
            item.flex_none()
        } else {
            item.flex_1()
        };
        if locked {
            item = item.opacity(0.45);
        } else if clickable {
            let accent = color(p.accent);
            item = item
                .cursor_pointer()
                .hover(move |style| style.text_color(accent))
                .on_click(on_click(index));
        }
        row = row.child(item);
    }
    row
}
