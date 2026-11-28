//! Rule editors ported from `TransferRules.svelte`, `ModRules.svelte` and `RenameRules.svelte`.
//! Each editor is a GPUI entity that owns its rules and reports edits through `RulesEvent`.

pub mod mods;
pub mod renames;
pub mod transfer;

use std::path::PathBuf;

use gpui::{
    div, prelude::*, px, Context, Div, ElementId, Entity, SharedString, Stateful, Window,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gtnh_core::Language;

use crate::i18n::Messages;
use crate::theme::{color, mono_font, Palette};

/// Properties the parent pushes into an editor (`source` is the mods directory for `ModRulesView`).
#[derive(Clone, PartialEq)]
pub struct RulesProps {
    pub source: String,
    pub language: Language,
    pub disabled: bool,
}

impl Default for RulesProps {
    fn default() -> Self {
        Self {
            source: String::new(),
            language: Language::Uk,
            disabled: true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum RulesEvent {
    /// A user edit changed the rules; the parent reads `rules()`.
    Changed,
    /// A native dialog opened (`true`) or closed (`false`).
    Picking(bool),
}

#[derive(Clone, Copy)]
pub enum PickKind {
    Files,
    File,
    Folders,
}

/// Opens a native dialog and returns the chosen paths (cancel or empty selection gives `None`).
pub async fn pick_paths(dialog: rfd::AsyncFileDialog, kind: PickKind) -> Option<Vec<PathBuf>> {
    let paths: Option<Vec<PathBuf>> = match kind {
        PickKind::Files => dialog.pick_files().await.map(|list| {
            list.into_iter()
                .map(|handle| handle.path().to_path_buf())
                .collect()
        }),
        PickKind::Folders => dialog.pick_folders().await.map(|list| {
            list.into_iter()
                .map(|handle| handle.path().to_path_buf())
                .collect()
        }),
        PickKind::File => dialog
            .pick_file()
            .await
            .map(|handle| vec![handle.path().to_path_buf()]),
    };
    paths.filter(|list| !list.is_empty())
}

// --- shared view pieces ------------------------------------------------------------------------

/// Width of every conflict select in the rule lists and the install preview.
pub const SELECT_WIDTH: f32 = 140.;

/// One list row: 1px top border, min height 44, horizontal padding 12, gap 12.
pub fn rule_row(p: &Palette, _narrow: bool) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(12.))
        .py(px(6.))
        .min_h(px(44.))
        .border_t_1()
        .border_color(color(p.border))
}

/// `.rule-list`.
pub fn rule_list() -> Div {
    div().flex().flex_col().mt(px(4.))
}

/// Small uppercase caption (10px, muted) above a list.
pub fn caption(p: &Palette, text: impl Into<SharedString>) -> Div {
    let text: SharedString = text.into();
    div()
        .mt(px(16.))
        .text_size(px(10.))
        .text_color(color(p.muted))
        .child(text.to_uppercase())
}

/// One short muted hint line (12px).
pub fn hint(p: &Palette, text: impl Into<SharedString>) -> Div {
    div()
        .mt(px(10.))
        .text_size(px(12.))
        .text_color(color(p.muted))
        .child(text.into())
}

/// Muted "nothing found" line shown when a non-empty search matches no row.
pub fn nothing_found(p: &Palette, m: &Messages) -> Div {
    div()
        .py(px(12.))
        .px(px(12.))
        .text_size(px(12.))
        .text_color(color(p.muted))
        .child(m.nothing_found)
}

/// `.tag`.
pub fn tag(p: &Palette, text: impl Into<SharedString>) -> Div {
    div()
        .flex_shrink_0()
        .text_size(px(10.))
        .text_color(color(p.muted))
        .bg(color(p.raised))
        .px(px(7.))
        .py(px(4.))
        .rounded(px(5.))
        .child(text.into())
}

/// `.remove` button ("×").
pub fn remove_button(id: impl Into<ElementId>, p: &Palette, disabled: bool) -> Stateful<Div> {
    let muted = color(p.muted);
    let el = div()
        .id(id)
        .flex_shrink_0()
        .px(px(8.))
        .py(px(2.))
        .border_1()
        .border_color(color(p.border))
        .rounded(px(8.))
        .bg(color(p.raised))
        .text_size(px(20.))
        .text_color(muted)
        .child("×");
    if disabled {
        el.opacity(0.45)
    } else {
        el.cursor_pointer()
            .hover(move |style| style.border_color(muted))
    }
}

/// Compact variant of a secondary button for toolbars.
pub fn small_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    p: &Palette,
    disabled: bool,
) -> Stateful<Div> {
    crate::ui::secondary_button(id, label, p, disabled)
        .px(px(10.))
        .py(px(6.))
        .text_size(px(11.))
}

/// Toolbar row: bulk buttons on the left, `actions` right-aligned.
pub fn toolbar(left: Vec<Stateful<Div>>, right: Vec<Stateful<Div>>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .mt(px(10.))
        .child(div().flex().items_center().gap(px(8.)).children(left))
        .child(div().flex().items_center().gap(px(8.)).children(right))
}

/// Search input state; the parent keeps the lowercase query in sync through the returned event
/// subscription callback (`on_change`).
pub fn search_state<T: 'static>(
    placeholder: &'static str,
    window: &mut Window,
    cx: &mut Context<T>,
    on_change: impl Fn(&mut T, String, &mut Context<T>) + 'static,
) -> Entity<InputState> {
    let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
    cx.subscribe(&input, move |this, input, event: &InputEvent, cx| {
        if matches!(event, InputEvent::Change) {
            let value = input.read(cx).value().to_lowercase();
            on_change(this, value, cx);
        }
    })
    .detach();
    input
}

/// Styled search field (height 32).
pub fn search_input(p: &Palette, state: &Entity<InputState>) -> Input {
    Input::new(state)
        .cleanable(true)
        .bg(color(p.raised))
        .border_color(color(p.border))
        .text_color(color(p.text))
        .rounded(px(8.))
        .h(px(32.))
        .px(px(6.))
        .text_size(px(13.))
}

/// Case-insensitive substring match; `query` is already lowercase.
pub fn matches_query(query: &str, text: &str) -> bool {
    query.is_empty() || text.to_lowercase().contains(query)
}

/// Monospace `code` text, 12px.
pub fn code(text: impl Into<SharedString>) -> Div {
    div()
        .font_family(mono_font())
        .text_size(px(12.))
        .child(text.into())
}
