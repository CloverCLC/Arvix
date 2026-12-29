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
    SharedString, StatefulInteractiveElement, Styled, Window, WindowControlArea, div, img,
    prelude::FluentBuilder, px,
};
use gpui_component::button::{Button, ButtonGroup, ButtonVariants};
use gpui_component::input::Input;
use gpui_component::menu::{DropdownMenu, PopupMenuItem};
use gpui_component::popover::Popover;
use gpui_component::{Disableable, Icon, Selectable};
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use super::widgets::{clip, link, tip};
use super::{Act, Arvix, PAGES, Page, Tx};

const ICO: &[u8] = include_bytes!("../../assets/icon.ico");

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

/// The month of `year` to show when moving to it from `from`: the same month
/// if it has data, else the year's last month with data.
fn month_in_year(months: &[String], year: i32, from: &str) -> Option<String> {
    let same = format!("{year}-{}", &from[5..7]);
    if months.contains(&same) {
        return Some(same);
    }
    let prefix = year.to_string();
    months
        .iter()
        .rev()
        .find(|m| m.starts_with(&prefix))
        .cloned()
}

/// The height of the page tabs, and of the search box and the page bar's
/// buttons, which line up with them.
const BAR_H: f32 = 34.;
const CAPTION_W: f32 = 46.;
const CAPTION_H: f32 = 32.;

fn icon(path: &'static str) -> Icon {
    Icon::empty().path(path).size(px(14.))
}

/// A button caption at the tabs' text size; `Button::label` is fixed smaller.
fn bar_text(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(14.))
        .whitespace_nowrap()
        .child(text.into())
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
        let search_w = (width * 0.34).clamp(320., 440.);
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
            .tooltip(tip(if self.pinned {
                crate::lang::tr("取消置顶", "取消置頂", "Unpin")
            } else {
                crate::lang::tr("置顶显示", "置頂顯示", "Keep on top")
            }))
            .on_click(tx.click(Act::Pin))
            .child(
                icon(if self.pinned {
                    "icons/pin-off.svg"
                } else {
                    "icons/pin.svg"
                })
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
            .disabled(!has_data)
            .h(px(BAR_H))
            .text_size(px(14.));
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
                    .pl(px(14.))
                    .gap(px(10.))
                    .child(img(logo(28)).size(px(28.)).flex_shrink_0())
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::MEDIUM)
                            .child("Arvix"),
                    ),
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
        let tabs = PAGES.iter().map(|&(page, _)| {
            let name = crate::lang::page_name(match page {
                Page::Calendar => "calendar",
                Page::Ledger => "ledger",
                Page::Trend => "trend",
                Page::Pending => "pending",
                Page::Settings => "settings",
            });
            let sel = self.page == page;
            div()
                .id(name)
                .occlude()
                .relative()
                .h(px(BAR_H))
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
                            .min_w(px(18.))
                            .h(px(18.))
                            .px(px(5.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(4.))
                            .border_1()
                            .border_color(p.refund)
                            .bg(p.refund.opacity(if p.dark { 0.18 } else { 0.14 }))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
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
                        link(
                            "whole-month",
                            &p,
                            if self.yearly {
                                crate::lang::tr("返回全年", "返回全年", "Back to year")
                            } else {
                                crate::lang::tr("返回整月", "返回整月", "Back to month")
                            },
                        )
                        .mr(px(6.))
                        .on_click(tx.click(Act::Month(self.month.clone()))),
                    );
            }
            if self.page != Page::Pending {
                let period_tx = tx.clone();
                let period = |id: &'static str, label: &'static str, on: bool| {
                    Button::new(id)
                        .child(bar_text(label))
                        .h(px(BAR_H))
                        .selected(on)
                        .when(on, |b| b.bg(p.accent.opacity(0.16)).text_color(p.link))
                };
                right = right
                    .child(
                        div().occlude().child(
                            ButtonGroup::new("period")
                                .outline()
                                .child(period(
                                    "by-month",
                                    crate::lang::tr("按月", "按月", "Month"),
                                    !self.yearly,
                                ))
                                .child(period(
                                    "by-year",
                                    crate::lang::tr("按年", "按年", "Year"),
                                    self.yearly,
                                ))
                                .on_click(move |clicks, window, cx| {
                                    period_tx.send(Act::Yearly(clicks.contains(&1)), window, cx)
                                }),
                        ),
                    )
                    .child(self.month_picker(tx));
            }
            right = right.child(self.source_picker(tx));
            right = right.child(div().w(px(4.)));
        }
        right = right.child(
            div().occlude().child(
                Button::new("import")
                    .primary()
                    .icon(icon("icons/plus.svg"))
                    .child(bar_text(crate::lang::tr("导入账单", "匯入帳單", "Import")))
                    .h(px(BAR_H))
                    .tooltip(crate::lang::tr(
                        "选择账单文件（Ctrl+O），也可以直接拖进窗口",
                        "選擇帳單檔案（Ctrl+O），也可以直接拖進視窗",
                        "Choose statement files (Ctrl+O), or drop them on the window",
                    ))
                    .on_click(tx.click(Act::Import)),
            ),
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

    /// Steps to the previous or next month (or year) with data, around a
    /// button that opens a page of month (or year) cells.
    fn month_picker(&self, tx: &Tx) -> impl IntoElement {
        let yearly = self.yearly;
        let idx = self
            .months
            .iter()
            .position(|m| *m == self.month)
            .unwrap_or(0);
        let this_year: i32 = self.month[..4].parse().unwrap_or(2000);
        let (prev, next) = if yearly {
            (
                self.months[..idx]
                    .iter()
                    .rev()
                    .find(|m| !m.starts_with(&self.month[..4]))
                    .and_then(|m| month_in_year(&self.months, m[..4].parse().ok()?, &self.month)),
                self.months[idx..]
                    .iter()
                    .find(|m| !m.starts_with(&self.month[..4]))
                    .and_then(|m| month_in_year(&self.months, m[..4].parse().ok()?, &self.month)),
            )
        } else {
            (
                idx.checked_sub(1).and_then(|i| self.months.get(i)).cloned(),
                self.months.get(idx + 1).cloned(),
            )
        };
        let step =
            |id: &'static str, path: &'static str, target: Option<String>, hint: &'static str| {
                div().occlude().child(
                    Button::new(id)
                        .outline()
                        .icon(icon(path))
                        .size(px(BAR_H))
                        .tooltip(hint)
                        .disabled(target.is_none())
                        .when_some(target, |b, m| b.on_click(tx.click(Act::Month(m)))),
                )
            };
        let months: Rc<Vec<String>> = Rc::new(self.months.clone());
        let current = self.month.clone();
        let year = self.picker_year.clone();
        let (pick_tx, open_tx) = (tx.clone(), tx.clone());
        let label = if yearly {
            crate::lang::year_text(&this_year.to_string())
        } else {
            crate::lang::year_month_text(&self.month)
        };
        let popover = Popover::new("month-popover")
            .open(self.month_open)
            .on_open_change(move |open, window, cx| {
                open_tx.send(Act::MonthPicker(*open), window, cx)
            })
            .trigger(
                Button::new("month")
                    .outline()
                    .icon(icon("icons/calendar.svg"))
                    .child(bar_text(label))
                    .h(px(BAR_H))
                    .dropdown_caret(true),
            )
            .content(move |_, _, cx| {
                let first = months
                    .first()
                    .map_or(this_year, |m| m[..4].parse().unwrap_or(this_year));
                let last = months
                    .last()
                    .map_or(this_year, |m| m[..4].parse().unwrap_or(this_year));
                if yearly {
                    let cells = (first..=last).map(|y| {
                        let target = month_in_year(&months, y, &current);
                        let tx = pick_tx.clone();
                        let b = Button::new(("pick-year", y as usize))
                            .child(bar_text(crate::lang::year_text(&y.to_string())))
                            .w_full();
                        let b = if y == this_year {
                            b.primary()
                        } else {
                            b.ghost()
                        };
                        div()
                            .w(px(76.))
                            .child(b.disabled(target.is_none()).when_some(target, |b, m| {
                                b.on_click(move |_, window, cx| {
                                    tx.send(Act::Month(m.clone()), window, cx)
                                })
                            }))
                    });
                    return div()
                        .w(px(244.))
                        .flex()
                        .flex_wrap()
                        .gap(px(8.))
                        .children(cells);
                }
                let y = year.get();
                let shift = |id: &'static str, path: &'static str, to: i32, ok: bool| {
                    let year = year.clone();
                    Button::new(id)
                        .ghost()
                        .icon(icon(path))
                        .disabled(!ok)
                        .on_click(cx.listener(move |_, _, _, cx| {
                            year.set(to);
                            cx.notify();
                        }))
                };
                let cells = (1..=12).map(|m| {
                    let key = format!("{y}-{m:02}");
                    let has = months.contains(&key);
                    let tx = pick_tx.clone();
                    let b = Button::new(("pick-month", m as usize))
                        .child(bar_text(crate::lang::month_text(m)))
                        .w_full();
                    let b = if key == current {
                        b.primary()
                    } else {
                        b.ghost()
                    };
                    div()
                        .w(px(76.))
                        .child(b.disabled(!has).on_click(move |_, window, cx| {
                            tx.send(Act::Month(key.clone()), window, cx)
                        }))
                });
                div()
                    .w(px(244.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .child(shift(
                                "prev-year",
                                "icons/chevron-left.svg",
                                y - 1,
                                y > first,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .justify_center()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(crate::lang::year_text(&y.to_string())),
                            )
                            .child(shift(
                                "next-year",
                                "icons/chevron-right.svg",
                                y + 1,
                                y < last,
                            )),
                    )
                    .child(div().flex().flex_wrap().gap(px(8.)).children(cells))
            });
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(step(
                "prev-month",
                "icons/chevron-left.svg",
                prev,
                if yearly {
                    crate::lang::tr("上一年", "上一年", "Previous year")
                } else {
                    crate::lang::tr("上个月", "上個月", "Previous month")
                },
            ))
            .child(div().occlude().child(popover))
            .child(step(
                "next-month",
                "icons/chevron-right.svg",
                next,
                if yearly {
                    crate::lang::tr("下一年", "下一年", "Next year")
                } else {
                    crate::lang::tr("下个月", "下個月", "Next month")
                },
            ))
    }

    fn source_picker(&self, tx: &Tx) -> impl IntoElement {
        let mut sources: Vec<String> = [
            ledger::WX,
            ledger::ALI,
            ledger::BANK,
            ledger::CCB,
            ledger::THS,
        ]
        .into_iter()
        .filter(|s| self.report.rows.iter().any(|r| r.src == *s))
        .map(str::to_owned)
        .collect();
        for row in &self.report.rows {
            if !sources.iter().any(|s| s == &row.src) {
                sources.push(row.src.clone());
            }
        }
        let current = self.source.clone();
        let tx = tx.clone();
        div().occlude().child(
            Button::new("source")
                .outline()
                .child(bar_text(
                    current
                        .as_deref()
                        .map(crate::lang::src_label)
                        .unwrap_or(crate::lang::tr("所有来源", "所有來源", "All sources"))
                        .to_owned(),
                ))
                .h(px(BAR_H))
                .dropdown_caret(true)
                .dropdown_menu(move |mut menu, _, _| {
                    let all = tx.clone();
                    menu = menu.item(
                        PopupMenuItem::new(crate::lang::tr("所有来源", "所有來源", "All sources"))
                            .checked(current.is_none())
                            .on_click(move |_, window, cx| all.send(Act::Source(None), window, cx)),
                    );
                    for s in &sources {
                        let tx = tx.clone();
                        let name = s.clone();
                        menu = menu.item(
                            PopupMenuItem::new(crate::lang::src_label(s).to_owned())
                                .checked(current.as_deref() == Some(s.as_str()))
                                .on_click(move |_, window, cx| {
                                    tx.send(Act::Source(Some(name.clone())), window, cx)
                                }),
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
                .child(
                    link(
                        "dismiss",
                        &p,
                        crate::lang::tr("知道了", "知道了", "Dismiss"),
                    )
                    .on_click(tx.click(Act::Dismiss)),
                ),
        )
    }

    pub(super) fn status(&self, tx: &Tx) -> impl IntoElement {
        let p = self.pal;
        let rep = &self.report;
        let text = if rep.rows.is_empty() {
            crate::lang::tr(
                "尚未导入数据 · 仅在本机处理 · 人民币",
                "尚未匯入資料 · 僅在本機處理 · 人民幣",
                "No statements yet · Processed locally · CNY",
            )
            .to_owned()
        } else {
            crate::lang::fill(
                crate::lang::tr(
                    "{} 至 {}  /  {} 条流水 · {} 份账单 · 银行配对 {} · 银行待核 {} · 数据仅保存在本机",
                    "{} 至 {}  /  {} 條流水 · {} 份帳單 · 銀行配對 {} · 銀行待核 {} · 資料僅保存在本機",
                    "{} to {}  /  {} transactions · {} files · bank matches {} · unmatched {} · Stored locally",
                ),
                &[
                    &self.start,
                    &self.end,
                    &rep.rows.len().to_string(),
                    &rep.files.len().to_string(),
                    &format!(
                        "{}（{} 元）",
                        rep.rows.iter().filter(|r| r.kind == "重复").count(),
                        super::format::money(
                            rep.rows
                                .iter()
                                .filter(|r| r.kind == "重复")
                                .map(|r| r.amount)
                                .sum()
                        )
                    ),
                    &format!(
                        "{}（{} 元）",
                        rep.rows.iter().filter(|r| r.kind == "待核").count(),
                        super::format::money(
                            rep.rows
                                .iter()
                                .filter(|r| r.kind == "待核")
                                .map(|r| r.amount)
                                .sum()
                        )
                    ),
                ],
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
            .when_some(
                match &self.update {
                    super::UpdateState::Available(remote)
                    | super::UpdateState::Downloading(remote) => {
                        Some((remote.version.clone(), false))
                    }
                    super::UpdateState::Ready { remote, .. } => {
                        Some((remote.version.clone(), true))
                    }
                    _ => None,
                },
                |d, (version, ready)| {
                    d.child(
                        link(
                            "status-update",
                            &p,
                            crate::lang::fill(
                                if ready {
                                    crate::lang::tr("安装 v{}", "安裝 v{}", "Install {}")
                                } else {
                                    crate::lang::tr("发现新版本 v{}", "發現新版本 v{}", "Update {}")
                                },
                                &[&version],
                            ),
                        )
                        .text_size(px(12.))
                        .on_click(tx.click(Act::OpenUpdates)),
                    )
                },
            )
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
