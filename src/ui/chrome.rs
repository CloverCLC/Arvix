//! Window chrome: app icon, Argus-style title bar with native caption
//! buttons, the page bar, the notice bar and the status bar.
//!
//! Minimize, maximize and close are native caption areas
//! (`WindowControlArea`): Windows hit-tests them as its own buttons, so a
//! resize from the top-right corner stays a resize, and the maximize button
//! keeps its snap layouts flyout. The empty parts of the title and page bars
//! are the window's caption; every control on them occludes it.

use crate::ledger;
use gpui::{
    Context, Div, FontWeight, Image, ImageFormat, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, WindowControlArea, div, img,
    prelude::FluentBuilder, px,
};
use gpui_component::button::Button;
use gpui_component::input::Input;
use gpui_component::menu::{DropdownMenu, PopupMenuItem};
use gpui_component::Icon;
use std::sync::{Arc, OnceLock};

use super::widgets::{button, clip, link, tip};
use super::{Act, Arvix, PAGES, Page, Tx};

const ICO: &[u8] = include_bytes!("../../icon.ico");

/// `icon.ico` cut down to its entry closest to `want` pixels, so the image
/// decoder does not pick the largest one and scale it down.
fn ico_entry(want: usize) -> Option<Vec<u8>> {
    let u16_at = |i: usize| Some(u16::from_le_bytes(ICO.get(i..i + 2)?.try_into().ok()?) as usize);
    let u32_at = |i: usize| Some(u32::from_le_bytes(ICO.get(i..i + 4)?.try_into().ok()?) as usize);
    let mut best: Option<(usize, usize)> = None;
    for i in 0..u16_at(4)? {
        let entry = 6 + 16 * i;
        let size = match *ICO.get(entry)? {
            0 => 256,
            s => s as usize,
        };
        if best.is_none_or(|(s, _)| size.abs_diff(want) < s.abs_diff(want)) {
            best = Some((size, entry));
        }
    }
    let (_, entry) = best?;
    let (len, off) = (u32_at(entry + 8)?, u32_at(entry + 12)?);
    let mut out = vec![0, 0, 1, 0, 1, 0];
    out.extend_from_slice(&ICO[entry..entry + 12]);
    out.extend_from_slice(&22u32.to_le_bytes());
    out.extend_from_slice(ICO.get(off..off + len)?);
    Some(out)
}

/// The app icon for drawing at about `want` logical pixels.
pub fn logo(want: usize) -> Arc<Image> {
    static LOGOS: OnceLock<Vec<(usize, Arc<Image>)>> = OnceLock::new();
    let logos = LOGOS.get_or_init(|| {
        [48, 128]
            .into_iter()
            .map(|size| {
                let bytes = ico_entry(size).unwrap_or_else(|| ICO.to_vec());
                (size, Arc::new(Image::from_bytes(ImageFormat::Ico, bytes)))
            })
            .collect()
    });
    logos
        .iter()
        .find(|(s, _)| *s >= want * 2)
        .unwrap_or(&logos[logos.len() - 1])
        .1
        .clone()
}

/// Keeps the window above other windows, or returns it to the normal level.
pub fn keep_on_top(window: &Window, on: bool) {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        #[link(name = "user32")]
        unsafe extern "system" {
            fn SetWindowPos(
                hwnd: isize,
                after: isize,
                x: i32,
                y: i32,
                cx: i32,
                cy: i32,
                flags: u32,
            ) -> i32;
        }
        const HWND_TOPMOST: isize = -1;
        const HWND_NOTOPMOST: isize = -2;
        // SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE
        const FLAGS: u32 = 0x1 | 0x2 | 0x10;
        if let Ok(handle) = HasWindowHandle::window_handle(window)
            && let RawWindowHandle::Win32(h) = handle.as_raw()
        {
            let after = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
            unsafe { SetWindowPos(h.hwnd.get(), after, 0, 0, 0, 0, FLAGS) };
        }
    }
    #[cfg(not(windows))]
    let _ = (window, on);
}

const CAPTION_W: f32 = 46.;
const CAPTION_H: f32 = 32.;

fn icon(path: &'static str) -> Icon {
    Icon::empty().path(path).size(px(14.))
}

impl Arvix {
    pub(super) fn title_bar(
        &self,
        tx: &Tx,
        window: &mut Window,
        _: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.pal;
        let width = f32::from(window.viewport_size().width);
        let search_w = (width * 0.30).clamp(240., 480.);
        let has_data = !self.report.rows.is_empty();
        let maximized = window.is_maximized();
        let caption = |id: &'static str| {
            div()
                .id(id)
                .w(px(CAPTION_W))
                .h(px(CAPTION_H))
                .flex()
                .items_center()
                .justify_center()
                .text_color(p.ink)
                .hover(move |s| s.bg(p.hover_strong))
                .active(move |s| s.bg(p.hover))
        };
        let pin = caption("pin")
            .tooltip(tip(if self.pinned { "取消置顶" } else { "置顶显示" }))
            .on_click(tx.click(Act::Pin))
            .child(
                icon(if self.pinned { "icons/pin-off.svg" } else { "icons/pin.svg" })
                    .when(self.pinned, |i| i.text_color(p.accent)),
            );
        let buttons = div()
            .flex()
            .h(px(CAPTION_H))
            .child(pin)
            .child(
                caption("minimize")
                    .window_control_area(WindowControlArea::Min)
                    .child(icon("icons/window-minimize.svg")),
            )
            .child(
                caption(if maximized { "restore" } else { "maximize" })
                    .window_control_area(WindowControlArea::Max)
                    .child(icon(if maximized {
                        "icons/window-restore.svg"
                    } else {
                        "icons/window-maximize.svg"
                    })),
            )
            .child(
                caption("close")
                    .window_control_area(WindowControlArea::Close)
                    .hover(move |s| s.bg(p.danger).text_color(p.on_danger))
                    .active(move |s| s.bg(p.danger.opacity(0.9)).text_color(p.on_danger))
                    .child(icon("icons/window-close.svg")),
            );
        let kbd = div()
            .px(px(5.))
            .rounded(px(3.))
            .border_1()
            .border_color(p.line)
            .text_size(px(11.))
            .text_color(p.muted)
            .child("Ctrl+F");
        let search = Input::new(&self.search)
            .prefix(icon("icons/search.svg").text_color(p.muted))
            .when(self.query.is_empty(), |i| i.suffix(kbd))
            .cleanable(true)
            .disabled(!has_data);
        div()
            .id("title-bar")
            .relative()
            .h(px(48.))
            .flex_shrink_0()
            .flex()
            .child(
                div()
                    .h_full()
                    .flex_1()
                    .min_w_0()
                    .window_control_area(WindowControlArea::Drag)
                    .flex()
                    .items_center()
                    .pl(px(16.))
                    .gap(px(10.))
                    .child(img(logo(20)).size(px(20.)).flex_shrink_0())
                    .child(div().text_size(px(14.)).child("Arvix")),
            )
            .child(
                div()
                    .h_full()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .child(buttons)
                    .child(
                        div()
                            .w_full()
                            .flex_1()
                            .window_control_area(WindowControlArea::Drag),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(div().id("search").occlude().w(px(search_w)).child(search)),
            )
    }

    pub(super) fn page_bar(&self, tx: &Tx, _: &mut Context<Self>) -> impl IntoElement {
        let p = self.pal;
        let has_data = !self.report.rows.is_empty();
        let pending = self.report.rows.iter().filter(|r| r.kind == "待核").count();
        let tabs = PAGES.iter().map(|&(page, name)| {
            let sel = self.page == page;
            div()
                .id(name)
                .occlude()
                .relative()
                .h(px(34.))
                .px(px(12.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded(px(5.))
                .text_size(px(14.))
                .text_color(if sel { p.ink } else { p.muted })
                .when(sel, |d| d.bg(p.hover).font_weight(FontWeight::MEDIUM))
                .when(!sel, |d| {
                    d.cursor_pointer()
                        .hover(move |s| s.bg(p.hover).text_color(p.ink))
                        .on_click(tx.click(Act::Page(page)))
                })
                .child(name)
                .when(page == Page::Pending && pending > 0, |d| {
                    d.child(
                        div()
                            .text_size(px(11.))
                            .text_color(p.refund)
                            .child(pending.to_string()),
                    )
                })
                .when(sel, |d| {
                    d.child(
                        div()
                            .absolute()
                            .bottom(px(0.))
                            .left_0()
                            .w_full()
                            .flex()
                            .justify_center()
                            .child(div().w(px(16.)).h(px(3.)).rounded(px(2.)).bg(p.accent)),
                    )
                })
        });
        let mut right = div().flex().items_center().gap(px(6.)).flex_shrink_0();
        if has_data && self.page != Page::Settings {
            if let Some(d) = &self.day
                && self.page != Page::Pending
            {
                right = right
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child(d.clone()),
                    )
                    .child(
                        link("whole-month", &p, "返回整月")
                            .mr(px(6.))
                            .on_click(tx.click(Act::Month(self.month.clone()))),
                    );
            }
            if self.page != Page::Pending {
                right = right.child(self.month_picker(tx));
            }
            right = right.child(self.source_picker(tx));
            right = right.child(div().w(px(4.)));
        }
        right = right.child(
            button("import", &p, "＋ 导入账单", true)
                .tooltip(tip("选择账单文件（Ctrl+O），也可以直接拖进窗口"))
                .on_click(tx.click(Act::Import)),
        );
        div()
            .id("page-bar")
            .h(px(44.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(4.))
            .pl(px(12.))
            .pr(px(16.))
            .pb(px(4.))
            .window_control_area(WindowControlArea::Drag)
            .children(tabs)
            .child(div().flex_1())
            .child(right)
    }

    fn month_picker(&self, tx: &Tx) -> impl IntoElement {
        let p = self.pal;
        let idx = self
            .months
            .iter()
            .position(|m| *m == self.month)
            .unwrap_or(0);
        let step = |id: &'static str, path: &'static str, target: Option<&String>, hint: &'static str| {
            let ok = target.is_some();
            div()
                .id(id)
                .occlude()
                .size(px(30.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .border_1()
                .border_color(p.line)
                .bg(p.control)
                .text_color(if ok { p.ink } else { p.faint })
                .child(icon(path))
                .when_some(target.cloned(), |d, m| {
                    d.cursor_pointer()
                        .hover(move |s| s.bg(p.hover))
                        .tooltip(tip(hint))
                        .on_click(tx.click(Act::Month(m)))
                })
        };
        let months = self.months.clone();
        let current = self.month.clone();
        let menu_tx = tx.clone();
        let label = format!("{}年{}月", &self.month[..4], &self.month[5..]);
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(step(
                "prev-month",
                "icons/chevron-left.svg",
                idx.checked_sub(1).and_then(|i| self.months.get(i)),
                "上个月",
            ))
            .child(
                div().occlude().child(
                    Button::new("month")
                        .outline()
                        .label(label)
                        .dropdown_caret(true)
                        .dropdown_menu(move |mut menu, _, _| {
                            for m in months.iter().rev() {
                                let tx = menu_tx.clone();
                                let key = m.clone();
                                menu = menu.item(
                                    PopupMenuItem::new(format!("{}年{}月", &m[..4], &m[5..]))
                                        .checked(*m == current)
                                        .on_click(move |_, window, cx| {
                                            tx.send(Act::Month(key.clone()), window, cx)
                                        }),
                                );
                            }
                            menu.max_h(px(420.)).scrollable(true)
                        }),
                ),
            )
            .child(step(
                "next-month",
                "icons/chevron-right.svg",
                self.months.get(idx + 1),
                "下个月",
            ))
    }

    fn source_picker(&self, tx: &Tx) -> impl IntoElement {
        let sources: Vec<&'static str> = [ledger::WX, ledger::ALI, ledger::BANK, ledger::THS]
            .into_iter()
            .filter(|s| self.report.rows.iter().any(|r| r.src == *s))
            .collect();
        let current = self.source;
        let tx = tx.clone();
        div().occlude().child(
            Button::new("source")
                .outline()
                .label(current.unwrap_or("所有来源"))
                .dropdown_caret(true)
                .dropdown_menu(move |mut menu, _, _| {
                    for s in std::iter::once(None).chain(sources.iter().map(|s| Some(*s))) {
                        let tx = tx.clone();
                        menu = menu.item(
                            PopupMenuItem::new(s.unwrap_or("所有来源"))
                                .checked(s == current)
                                .on_click(move |_, window, cx| tx.send(Act::Source(s), window, cx)),
                        );
                    }
                    menu
                }),
        )
    }

    pub(super) fn notice_bar(&self, tx: &Tx) -> Option<Div> {
        let n = self.notice.as_ref()?;
        let p = self.pal;
        let (fill, color) = match (n.error, p.dark) {
            (true, true) => (super::theme::hex(0x4a2a22), super::theme::hex(0xffb4a6)),
            (true, false) => (super::theme::hex(0xfdecea), super::theme::hex(0xa1361f)),
            (false, true) => (super::theme::hex(0x1f3a4d), p.link),
            (false, false) => (super::theme::hex(0xe3f1fb), p.link),
        };
        Some(
            div()
                .mb(px(8.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(12.))
                .px(px(14.))
                .py(px(8.))
                .rounded(px(7.))
                .bg(fill)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(color)
                        .child(n.text.clone()),
                )
                .child(link("dismiss", &p, "知道了").on_click(tx.click(Act::Dismiss))),
        )
    }

    pub(super) fn status(&self) -> impl IntoElement {
        let p = self.pal;
        let rep = &self.report;
        let text = if rep.rows.is_empty() {
            "尚未导入数据 · 仅在本机处理 · 人民币".to_owned()
        } else {
            format!(
                "{} 至 {}  /  {} 条流水 · {} 份账单 · {} 条工行配对 · {} 条银行待核 · 数据仅保存在本机",
                self.start,
                self.end,
                rep.rows.len(),
                rep.files.len(),
                rep.rows.iter().filter(|r| r.kind == "重复").count(),
                rep.rows.iter().filter(|r| r.kind == "待核").count()
            )
        };
        div()
            .h(px(30.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(16.))
            .text_size(px(12.))
            .text_color(p.muted)
            .child(
                div()
                    .px(px(6.))
                    .rounded(px(4.))
                    .bg(p.hover)
                    .text_size(px(11.5))
                    .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
            )
            .child(clip(text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_entries_come_from_ico() {
        for want in [32, 48, 128] {
            let bytes = ico_entry(want).unwrap();
            assert_eq!(&bytes[..6], &[0, 0, 1, 0, 1, 0]);
            let len = u32::from_le_bytes(bytes[14..18].try_into().unwrap()) as usize;
            assert_eq!(bytes.len(), 22 + len);
        }
    }
}
