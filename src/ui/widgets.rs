//! Shared building blocks: cards, titles, buttons, links and segmented controls.

use gpui::{
    AnyView, App, ClickEvent, Div, ElementId, FontWeight, InteractiveElement, ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};
use gpui_component::tooltip::Tooltip;
use std::rc::Rc;

use super::theme::Pal;

pub fn card(p: &Pal) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(14.))
        .bg(p.panel)
        .border_1()
        .border_color(p.line)
        .rounded(px(9.))
}

pub fn title(p: &Pal, text: impl Into<SharedString>) -> Div {
    div()
        .flex_shrink_0()
        .text_size(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.ink)
        .child(text.into())
}

/// One line of muted text at `size`.
pub fn muted(p: &Pal, text: impl Into<SharedString>, size: f32) -> Div {
    div()
        .text_size(px(size))
        .text_color(p.muted)
        .child(text.into())
}

/// Text that stays on one line and ends in an ellipsis when it does not fit.
pub fn clip(text: impl Into<SharedString>) -> Div {
    div()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(text.into())
}

pub fn rule(p: &Pal) -> Div {
    div().h(px(1.)).w_full().flex_shrink_0().bg(p.line)
}

pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |window, cx| Tooltip::new(text.clone()).build(window, cx)
}

pub fn button(
    id: impl Into<ElementId>,
    p: &Pal,
    text: impl Into<SharedString>,
    primary: bool,
) -> Stateful<Div> {
    let (bg, fg, hover) = if primary {
        (p.accent, p.on_accent, p.accent.opacity(0.88))
    } else {
        (p.control, p.ink, p.hover)
    };
    div()
        .id(id)
        .occlude()
        .flex_shrink_0()
        .h(px(30.))
        .px(px(12.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .border_1()
        .border_color(if primary { p.accent } else { p.line })
        .bg(bg)
        .text_color(fg)
        .text_size(px(13.))
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .active(|s| s.opacity(0.85))
        .child(text.into())
}

pub fn danger_button(id: impl Into<ElementId>, p: &Pal, text: impl Into<SharedString>) -> Stateful<Div> {
    button(id, p, text, true)
        .bg(p.danger)
        .border_color(p.danger)
        .text_color(p.on_danger)
        .hover(|s| s.opacity(0.9))
}

pub fn link(id: impl Into<ElementId>, p: &Pal, text: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .occlude()
        .flex_shrink_0()
        .text_color(p.link)
        .cursor_pointer()
        .hover(|s| s.underline())
        .child(text.into())
}

/// A row of mutually exclusive choices; `on` gets the picked index.
pub fn seg(
    id: &'static str,
    p: &Pal,
    labels: &[&'static str],
    cur: usize,
    on: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Div {
    let on = Rc::new(on);
    let p = *p;
    div()
        .flex()
        .flex_shrink_0()
        .p(px(2.))
        .gap(px(2.))
        .bg(p.track)
        .border_1()
        .border_color(p.line)
        .rounded(px(6.))
        .children(labels.iter().enumerate().map(move |(i, l)| {
            let sel = i == cur;
            let on = on.clone();
            div()
                .id((id, i))
                .occlude()
                .h(px(24.))
                .px(px(10.))
                .flex()
                .items_center()
                .rounded(px(4.))
                .text_size(px(12.5))
                .text_color(if sel { p.ink } else { p.muted })
                .when(sel, |d| {
                    d.bg(p.control)
                        .shadow_xs()
                        .font_weight(FontWeight::MEDIUM)
                })
                .when(!sel, move |d| {
                    d.cursor_pointer()
                        .hover(move |s| s.text_color(p.ink).bg(p.hover))
                        .on_click(move |_: &ClickEvent, window, cx| on(i, window, cx))
                })
                .child(*l)
        }))
}

/// A small coloured square, for legends.
pub fn swatch(color: gpui::Hsla) -> Div {
    div()
        .size(px(11.))
        .flex_shrink_0()
        .rounded(px(3.))
        .bg(color)
}
