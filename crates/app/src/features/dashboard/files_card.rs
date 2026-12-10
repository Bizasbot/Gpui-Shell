//! The FILES·CHANGES card: a tab for the session's changed files (as a flat
//! list or a folder tree whose folders fold) and one for browsing the
//! project folder by folder, with a breadcrumb path and "Subir".

use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use gentle_core::rail_data::changes_tree::{Change, Line, breadcrumbs, parent, tree};

use crate::shared::ui;

/// Rows shown before a list scrolls.
const VISIBLE_ROWS: f32 = 8.;
const ROW_REMS: f32 = 1.25;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Changes,
    Files,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Tab(Tab),
    /// List (false) or folder tree (true) for the changes.
    Tree(bool),
    /// Fold or unfold a folder of the changes tree.
    Fold(String),
    /// Browse into a folder of the project (`""`: its root).
    Open(String),
    /// Read the open folder again.
    Refresh,
}

pub type OnAction = Rc<dyn Fn(Action, &mut Window, &mut App)>;

/// What the card remembers between frames; the dock owns it.
#[derive(Default)]
pub struct State {
    pub tab: Tab,
    pub tree: bool,
    pub collapsed: HashSet<String>,
    /// The folder being browsed, from the project root.
    pub dir: String,
    pub items: Option<Vec<Item>>,
}

impl State {
    /// Apply what the card reported. `true`: the folder listing has to be
    /// read (again).
    pub fn apply(&mut self, action: Action) -> bool {
        match action {
            Action::Tab(tab) => {
                self.tab = tab;
                tab == Tab::Files && self.items.is_none()
            }
            Action::Tree(tree) => {
                self.tree = tree;
                false
            }
            Action::Fold(path) => {
                if !self.collapsed.remove(&path) {
                    self.collapsed.insert(path);
                }
                false
            }
            Action::Open(dir) => {
                self.dir = dir;
                self.items = None;
                true
            }
            Action::Refresh => {
                self.items = None;
                true
            }
        }
    }
}

/// One entry of the browsed folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    /// From the project root, `/`-separated.
    pub path: String,
    pub is_dir: bool,
}

/// Everything the card draws from, taken from the dock's state.
pub struct View<'a> {
    pub tab: Tab,
    pub tree: bool,
    pub collapsed: &'a HashSet<String>,
    pub dir: &'a str,
    /// `None` while the folder is being read.
    pub items: Option<&'a [Item]>,
    /// The session's changes; `None` when there is nothing to read.
    pub changes: Option<&'a [Change]>,
    pub accent: Hsla,
    pub on_action: OnAction,
}

/// The count on the Cambios tab: hidden at zero, capped at `99+`.
pub fn badge(count: usize) -> Option<String> {
    match count {
        0 => None,
        1..=99 => Some(count.to_string()),
        _ => Some("99+".into()),
    }
}

pub fn render(view: &View) -> Vec<AnyElement> {
    let count = view.changes.map_or(0, <[Change]>::len);
    let body = match view.tab {
        Tab::Changes => changes_tab(view),
        Tab::Files => files_tab(view),
    };
    vec![tabs(view, count), body]
}

fn small_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    color: Hsla,
    on: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .tab_stop(true)
        .text_color(color)
        .hover(|d| d.text_color(ui::fg()))
        .focus_visible(|d| d.text_color(ui::fg()))
        .on_click(move |_, window, cx| on(window, cx))
        .child(label.into())
}

fn tabs(view: &View, count: usize) -> AnyElement {
    let tab = |which: Tab, label: &'static str, badge: Option<String>| {
        let on = view.tab == which;
        let on_action = view.on_action.clone();
        h_flex()
            .id(("dash-files-tab", which as usize))
            .gap_1()
            .px_1p5()
            .rounded_md()
            .cursor_pointer()
            .tab_stop(true)
            .text_color(if on { view.accent } else { ui::muted() })
            .when(on, |d| d.bg(view.accent.opacity(0.14)))
            .hover(|d| d.text_color(ui::fg()))
            .focus_visible(|d| d.text_color(ui::fg()))
            .on_click(move |_, window, cx| on_action(Action::Tab(which), window, cx))
            .child(label)
            .when_some(badge, |d, text| {
                d.child(div().text_color(ui::faint()).child(text))
            })
    };
    let on_action = view.on_action.clone();
    h_flex()
        .gap_1()
        .text_xs()
        .child(tab(Tab::Changes, "Cambios", badge(count)))
        .child(tab(Tab::Files, "Archivos", None))
        .child(div().flex_1())
        .when(view.tab == Tab::Files, |d| {
            d.child(small_button("dash-files-refresh", "↻", ui::muted(), {
                let on_action = on_action.clone();
                move |window, cx| on_action(Action::Refresh, window, cx)
            }))
        })
        .when(view.tab == Tab::Changes, |d| {
            let flat = !view.tree;
            let on_action = on_action.clone();
            d.child(small_button(
                "dash-files-tree",
                if flat { "árbol" } else { "lista" },
                view.accent,
                move |window, cx| on_action(Action::Tree(flat), window, cx),
            ))
        })
        .into_any_element()
}

fn scroll_box(id: &'static str, rows: Vec<AnyElement>) -> AnyElement {
    v_flex()
        .id(id)
        .gap_0p5()
        .max_h(rems(ROW_REMS * VISIBLE_ROWS))
        .overflow_y_scroll()
        .text_xs()
        .children(rows)
        .into_any_element()
}

fn note(text: &'static str) -> AnyElement {
    div()
        .text_xs()
        .text_color(ui::muted())
        .child(text)
        .into_any_element()
}

fn delta(added: Option<u64>, deleted: Option<u64>) -> Div {
    h_flex()
        .gap_1()
        .flex_shrink_0()
        .font_family(ui::mono())
        .when_some(added, |d, n| {
            d.child(div().text_color(ui::success()).child(format!("+{n}")))
        })
        .when_some(deleted, |d, n| {
            d.child(div().text_color(ui::danger()).child(format!("-{n}")))
        })
}

fn changes_tab(view: &View) -> AnyElement {
    let Some(changes) = view.changes else {
        return note("sin uso");
    };
    if changes.is_empty() {
        return note("sin cambios");
    }
    let rows = if view.tree {
        tree(changes, view.collapsed)
            .into_iter()
            .enumerate()
            .map(|(i, line)| tree_row(view, i, line))
            .collect()
    } else {
        changes
            .iter()
            .enumerate()
            .map(|(i, c)| {
                h_flex()
                    .id(("dash-change", i))
                    .gap_2()
                    .justify_between()
                    .child(div().min_w_0().truncate().child(c.path.clone()))
                    .child(delta(c.added, c.deleted))
                    .into_any_element()
            })
            .collect()
    };
    scroll_box("dash-changes-list", rows)
}

fn tree_row(view: &View, i: usize, line: Line) -> AnyElement {
    let indent = |depth: usize| px(depth as f32 * 10.);
    match line {
        Line::Dir {
            name,
            path,
            depth,
            files,
            open,
        } => {
            let on_action = view.on_action.clone();
            h_flex()
                .id(("dash-change-dir", i))
                .gap_1()
                .pl(indent(depth))
                .cursor_pointer()
                .tab_stop(true)
                .text_color(ui::fg())
                .hover(|d| d.bg(ui::surface_hover()))
                .focus_visible(|d| d.bg(ui::surface_hover()))
                .on_click(move |_, window, cx| on_action(Action::Fold(path.clone()), window, cx))
                .child(if open { "▾" } else { "▸" })
                .child(div().min_w_0().truncate().child(format!("{name}/")))
                .child(div().text_color(ui::faint()).child(files.to_string()))
                .into_any_element()
        }
        Line::File {
            name,
            depth,
            added,
            deleted,
            ..
        } => h_flex()
            .id(("dash-change-file", i))
            .gap_2()
            .justify_between()
            .pl(indent(depth + 1))
            .child(div().min_w_0().truncate().child(name))
            .child(delta(added, deleted))
            .into_any_element(),
    }
}

fn files_tab(view: &View) -> AnyElement {
    let at = |path: &str| {
        let on_action = view.on_action.clone();
        let path = path.to_string();
        move |window: &mut Window, cx: &mut App| on_action(Action::Open(path.clone()), window, cx)
    };
    let mut path = h_flex().gap_1().flex_wrap().text_xs().child(small_button(
        "dash-files-root",
        "raíz",
        view.accent,
        at(""),
    ));
    for (i, (name, crumb)) in breadcrumbs(view.dir).into_iter().enumerate() {
        path = path
            .child(div().text_color(ui::faint()).child("/"))
            .child(small_button(
                ("dash-files-crumb", i),
                name,
                view.accent,
                at(&crumb),
            ));
    }
    let list = match view.items {
        None => note("leyendo…"),
        Some([]) => note("carpeta vacía"),
        Some(items) => {
            let mut rows = Vec::new();
            if !view.dir.is_empty() {
                rows.push(
                    small_button(
                        "dash-files-up",
                        "↑ Subir",
                        ui::muted(),
                        at(&parent(view.dir)),
                    )
                    .into_any_element(),
                );
            }
            rows.extend(items.iter().enumerate().map(|(i, item)| {
                if item.is_dir {
                    small_button(
                        ("dash-files-item", i),
                        format!("{}/", item.name),
                        ui::fg(),
                        at(&item.path),
                    )
                    .into_any_element()
                } else {
                    div()
                        .truncate()
                        .text_color(ui::muted())
                        .child(item.name.clone())
                        .into_any_element()
                }
            }));
            scroll_box("dash-files-list", rows)
        }
    };
    v_flex().gap_1().child(path).child(list).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Action, State, Tab, badge};

    #[test]
    fn folding_toggles_and_browsing_asks_for_a_read() {
        let mut state = State::default();
        assert!(!state.apply(Action::Fold("src".into())));
        assert!(state.collapsed.contains("src"));
        assert!(!state.apply(Action::Fold("src".into())));
        assert!(state.collapsed.is_empty());
        assert!(state.apply(Action::Tab(Tab::Files)));
        assert!(state.apply(Action::Open("a/b".into())));
        assert_eq!(state.dir, "a/b");
        assert!(state.items.is_none());
        assert!(state.apply(Action::Refresh));
    }

    #[test]
    fn the_count_hides_at_zero_and_caps_at_99() {
        assert_eq!(badge(0), None);
        assert_eq!(badge(7).as_deref(), Some("7"));
        assert_eq!(badge(99).as_deref(), Some("99"));
        assert_eq!(badge(100).as_deref(), Some("99+"));
    }
}
