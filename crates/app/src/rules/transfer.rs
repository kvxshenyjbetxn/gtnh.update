//! Port of `TransferRules.svelte` (client rules, and the `server` variant).

use std::path::PathBuf;

use gpui::{
    div, prelude::*, px, ClickEvent, Context, Div, Entity, EventEmitter, FontWeight, IntoElement,
    Render, SharedString, Window,
};
use gpui_component::{
    checkbox::Checkbox,
    input::InputState,
    select::{SearchableVec, Select, SelectEvent, SelectState},
    Disableable as _, IndexPath,
};
use gtnh_core::{Conflict, Language, Rule};

use super::{
    caption, hint, matches_query, nothing_found, pick_paths, remove_button, rule_list, rule_row,
    search_input, search_state, small_button, tag, toolbar, PickKind, RulesEvent, RulesProps,
    SELECT_WIDTH,
};
use crate::i18n::{messages, Messages};
use crate::theme::{color, current_palette, mono_font, Palette};
use crate::ui::{display_path, muted_paragraph, status_block};

type Items = SearchableVec<SharedString>;
type LabelSelect = SelectState<Items>;

const CONFLICTS: [Conflict; 3] = [Conflict::Ask, Conflict::Replace, Conflict::Keep];

fn conflict_label(m: &Messages, conflict: Conflict) -> &'static str {
    match conflict {
        Conflict::Ask => m.ask,
        Conflict::Replace => m.replace,
        Conflict::Keep => m.keep,
    }
}

fn conflict_items(m: &Messages) -> Items {
    SearchableVec::new(
        CONFLICTS
            .iter()
            .map(|conflict| SharedString::from(conflict_label(m, *conflict)))
            .collect::<Vec<_>>(),
    )
}

/// Appends a custom `ask` rule for every path not yet listed (case-insensitive); true when any was added.
pub fn add_custom_rules(rules: &mut Vec<Rule>, paths: Vec<String>) -> bool {
    let mut added = false;
    for path in paths {
        if rules
            .iter()
            .any(|rule| rule.path.to_lowercase() == path.to_lowercase())
        {
            continue;
        }
        rules.push(Rule {
            path,
            enabled: true,
            conflict: Conflict::Ask,
            custom: true,
        });
        added = true;
    }
    added
}

pub struct TransferRulesView {
    server: bool,
    rules: Vec<Rule>,
    /// One conflict select per custom rule (`None` for standard rules), parallel to `rules`.
    selects: Vec<Option<gpui::Entity<LabelSelect>>>,
    props: RulesProps,
    picking: bool,
    search: Entity<InputState>,
    /// Lowercase search text.
    query: String,
    error: Option<String>,
    notice: Option<String>,
}

impl EventEmitter<RulesEvent> for TransferRulesView {}

impl TransferRulesView {
    pub fn new(server: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = search_state(
            messages(Language::Uk).search_placeholder,
            window,
            cx,
            |this: &mut Self, query, cx| {
                this.query = query;
                cx.notify();
            },
        );
        Self {
            server,
            rules: Vec::new(),
            selects: Vec::new(),
            props: RulesProps::default(),
            picking: false,
            search,
            query: String::new(),
            error: None,
            notice: None,
        }
    }

    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    pub fn set_rules(&mut self, rules: Vec<Rule>, window: &mut Window, cx: &mut Context<Self>) {
        self.rules = rules;
        self.rebuild_selects(window, cx);
        cx.notify();
    }

    pub fn set_props(&mut self, props: &RulesProps, window: &mut Window, cx: &mut Context<Self>) {
        if &self.props == props {
            return;
        }
        let language_changed = self.props.language != props.language;
        self.props = props.clone();
        if language_changed {
            let placeholder = messages(props.language).search_placeholder;
            self.search
                .update(cx, |state, cx| state.set_placeholder(placeholder, window, cx));
            self.rebuild_selects(window, cx);
        }
        cx.notify();
    }

    fn disabled(&self) -> bool {
        self.props.disabled || self.picking
    }

    fn rebuild_selects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let m = messages(self.props.language);
        let mut selects = Vec::with_capacity(self.rules.len());
        for rule in &self.rules {
            if !rule.custom {
                selects.push(None);
                continue;
            }
            let row = CONFLICTS
                .iter()
                .position(|c| *c == rule.conflict)
                .unwrap_or(0);
            let select = cx.new(|cx| {
                SelectState::new(conflict_items(m), Some(IndexPath::new(row)), window, cx)
            });
            let path = rule.path.clone();
            cx.subscribe_in(
                &select,
                window,
                move |this, _, event: &SelectEvent<Items>, _, cx| {
                    if let SelectEvent::Confirm(Some(value)) = event {
                        let m = messages(this.props.language);
                        let conflict = CONFLICTS
                            .iter()
                            .copied()
                            .find(|c| conflict_label(m, *c) == value.as_ref())
                            .unwrap_or(Conflict::Ask);
                        if let Some(rule) = this.rules.iter_mut().find(|rule| rule.path == path) {
                            if rule.conflict != conflict {
                                rule.conflict = conflict;
                                cx.emit(RulesEvent::Changed);
                                cx.notify();
                            }
                        }
                    }
                },
            )
            .detach();
            selects.push(Some(select));
        }
        self.selects = selects;
    }

    fn set_enabled(&mut self, index: usize, enabled: bool, cx: &mut Context<Self>) {
        if self.disabled() {
            return;
        }
        if let Some(rule) = self.rules.get_mut(index) {
            if rule.enabled != enabled {
                rule.enabled = enabled;
                cx.emit(RulesEvent::Changed);
                cx.notify();
            }
        }
    }

    /// Enables or disables every row matching the current search (one `Changed` event).
    fn set_visible_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.disabled() {
            return;
        }
        let query = self.query.clone();
        let mut changed = false;
        for rule in &mut self.rules {
            if matches_query(&query, &rule.path) && rule.enabled != enabled {
                rule.enabled = enabled;
                changed = true;
            }
        }
        if changed {
            cx.emit(RulesEvent::Changed);
            cx.notify();
        }
    }

    fn remove(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled() || index >= self.rules.len() {
            return;
        }
        self.rules.remove(index);
        self.rebuild_selects(window, cx);
        cx.emit(RulesEvent::Changed);
        cx.notify();
    }

    fn pick(&mut self, folder: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.disabled() || self.props.source.is_empty() {
            return;
        }
        self.picking = true;
        self.error = None;
        self.notice = None;
        cx.emit(RulesEvent::Picking(true));
        cx.notify();
        let m = messages(self.props.language);
        let title = if folder { m.add_folder } else { m.add_file };
        let source = PathBuf::from(&self.props.source);
        cx.spawn_in(window, async move |this, cx| {
            let dialog = rfd::AsyncFileDialog::new()
                .set_title(title)
                .set_directory(&source);
            let kind = if folder {
                PickKind::Folders
            } else {
                PickKind::Files
            };
            let picked = pick_paths(dialog, kind).await;
            let result = match picked {
                None => None,
                Some(paths) => {
                    let selected: Vec<String> = paths
                        .iter()
                        .map(|path| path.to_string_lossy().into_owned())
                        .collect();
                    let root = source.clone();
                    Some(
                        cx.background_executor()
                            .spawn(async move {
                                gtnh_core::selection::relative_selections(&root, &selected)
                                    .map_err(|error| error.to_string())
                            })
                            .await,
                    )
                }
            };
            this.update_in(cx, |this, window, cx| {
                this.picking = false;
                match result {
                    Some(Ok(paths)) => {
                        if add_custom_rules(&mut this.rules, paths) {
                            this.rebuild_selects(window, cx);
                            cx.emit(RulesEvent::Changed);
                        } else {
                            this.notice = Some(messages(this.props.language).duplicate.to_string());
                        }
                    }
                    Some(Err(error)) => this.error = Some(error),
                    None => {}
                }
                cx.emit(RulesEvent::Picking(false));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for TransferRulesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = current_palette(cx);
        let m = messages(self.props.language);
        let narrow = window.viewport_size().width < px(900.);
        let disabled = self.disabled();
        let picker_disabled = disabled || self.props.source.is_empty();

        let visible: Vec<usize> = (0..self.rules.len())
            .filter(|index| matches_query(&self.query, &self.rules[*index].path))
            .collect();
        let (standard, custom): (Vec<usize>, Vec<usize>) = visible
            .iter()
            .copied()
            .partition(|index| !self.rules[*index].custom);

        let mut root = div().flex().flex_col().font_weight(FontWeight::NORMAL);
        if self.server {
            root = root.child(hint(p, m.server_rules_hint).mt(px(0.)).mb(px(10.)));
        }
        root = root.child(search_input(p, &self.search)).child(toolbar(
            vec![
                small_button("rules-enable-all", m.enable_all, p, disabled).when(
                    !disabled,
                    |button| {
                        button.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.set_visible_enabled(true, cx)
                        }))
                    },
                ),
                small_button("rules-disable-all", m.disable_all, p, disabled).when(
                    !disabled,
                    |button| {
                        button.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.set_visible_enabled(false, cx)
                        }))
                    },
                ),
            ],
            vec![
                small_button(
                    "add-file",
                    format!("+ {}", m.add_file),
                    p,
                    picker_disabled,
                )
                .when(!picker_disabled, |button| {
                    button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.pick(false, window, cx)
                    }))
                }),
                small_button(
                    "add-folder",
                    format!("+ {}", m.add_folder),
                    p,
                    picker_disabled,
                )
                .when(!picker_disabled, |button| {
                    button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.pick(true, window, cx)
                    }))
                }),
            ],
        ));

        if !self.query.is_empty() && visible.is_empty() {
            root = root.child(nothing_found(p, m));
        }
        if !standard.is_empty() {
            let mut list = rule_list();
            for index in standard {
                list = list.child(self.rule_item(index, narrow, disabled, p, m, cx));
            }
            root = root.child(caption(p, m.standard_caption)).child(list);
        }
        if !custom.is_empty() {
            let mut list = rule_list();
            for index in custom {
                list = list.child(self.rule_item(index, narrow, disabled, p, m, cx));
            }
            root = root.child(caption(p, m.custom_caption)).child(list);
        }
        if let Some(error) = &self.error {
            root = root.child(status_block(p, p.danger).mt(px(8.)).child(error.clone()));
        }
        if let Some(notice) = &self.notice {
            root = root.child(muted_paragraph(p, notice.clone()));
        }
        root
    }
}

impl TransferRulesView {
    fn rule_item(
        &self,
        index: usize,
        narrow: bool,
        disabled: bool,
        p: &'static Palette,
        m: &'static Messages,
        cx: &mut Context<Self>,
    ) -> Div {
        let rule = &self.rules[index];
        let path_label = div()
            .id(("rule-path", index))
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                Checkbox::new(("rule-enabled", index))
                    .checked(rule.enabled)
                    .disabled(disabled)
                    .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                        this.set_enabled(index, *checked, cx)
                    })),
            )
            .child(
                div()
                    .min_w_0()
                    .font_family(mono_font())
                    .text_size(px(12.))
                    .child(display_path(&rule.path)),
            );
        let path_label = if disabled {
            path_label
        } else {
            let enabled = rule.enabled;
            path_label
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.set_enabled(index, !enabled, cx)
                }))
        };

        let mut row = rule_row(p, narrow).child(path_label);
        if rule.custom {
            if let Some(Some(select)) = self.selects.get(index) {
                // Select's root is `size_full`, so a fixed, non-shrinking wrapper
                // keeps it from eating the path column.
                row = row.child(
                    div().flex_shrink_0().w(px(SELECT_WIDTH)).child(
                        Select::new(select)
                            .disabled(disabled)
                            .bg(color(p.raised))
                            .border_color(color(p.border))
                            .text_color(color(p.text))
                            .rounded(px(8.))
                            .w(px(SELECT_WIDTH))
                            .h(px(28.))
                            .px(px(6.))
                            .py(px(6.))
                            .text_size(px(11.)),
                    ),
                );
            }
            row = row.child(remove_button(("rule-remove", index), p, disabled).when(
                !disabled,
                |button| {
                    button.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.remove(index, window, cx)
                    }))
                },
            ));
        } else {
            row = row.child(tag(p, m.replace));
        }
        row
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(path: &str) -> Rule {
        Rule {
            path: path.into(),
            enabled: true,
            conflict: Conflict::Replace,
            custom: false,
        }
    }

    #[test]
    fn add_custom_rules_skips_existing_paths_case_insensitively() {
        let mut rules = vec![rule("Config/A.cfg")];
        let added = add_custom_rules(&mut rules, vec!["config/a.cfg".into(), "mods".into()]);
        assert!(added);
        assert_eq!(rules.len(), 2);
        assert_eq!(
            rules[1],
            Rule {
                path: "mods".into(),
                enabled: true,
                conflict: Conflict::Ask,
                custom: true
            }
        );
        assert!(!add_custom_rules(&mut rules, vec!["MODS".into()]));
        assert_eq!(rules.len(), 2);
    }
}
