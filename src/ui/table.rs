//! Transaction list with a fixed header and virtualised rows.

use gpui::{
    Context, Div, InteractiveElement, IntoElement, ParentElement, ScrollStrategy, SharedString,
    Stateful, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px, relative,
    uniform_list,
};
use gpui_component::button::Button;
use gpui_component::checkbox::Checkbox;
use gpui_component::menu::{DropdownMenu, PopupMenuItem};
use gpui_component::scroll::ScrollableElement;
use std::{ops::Range, rc::Rc};

use super::format::{Sum, label, money};
use super::theme::Pal;
use super::widgets::{button, card, clip, link, muted, tip, title};
use super::{Act, Arvix, KINDS, Page, Tx, View};

const ROW_H: f32 = 46.;

/// The five columns: date, source, party, category and amount.
fn columns(cells: [Div; 5]) -> Div {
    let [date, src, party, cat, amount] = cells;
    div()
        .w_full()
        .flex()
        .items_center()
        .child(date.w(px(104.)).flex_shrink_0().pl(px(12.)))
        .child(src.w(px(84.)).flex_shrink_0().pr(px(14.)))
        .child(party.flex_1().min_w_0().pr(px(18.)))
        .child(
            cat.w(relative(0.2))
                .min_w(px(150.))
                .max_w(px(240.))
                .flex_shrink_0()
                .pr(px(14.)),
        )
        .child(
            amount
                .w(relative(0.2))
                .min_w(px(190.))
                .max_w(px(300.))
                .flex_shrink_0()
                .pr(px(12.))
                .items_end(),
        )
}

/// A cell of a main line over a muted second line.
fn two_lines(p: &Pal, main: impl Into<SharedString>, sub: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .child(clip(main).w_full().text_size(px(13.5)))
        .child(clip(sub).w_full().text_size(px(12.)).text_color(p.muted))
}

impl Arvix {
    pub(super) fn ledger(
        &mut self,
        v: &View,
        height: Option<f32>,
        tx: &Tx,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.pal;
        let rows = &self.report.rows;
        let pending = self.page == Page::Pending;
        let kw = self.query.trim().to_lowercase();
        let base: Vec<usize> = if pending {
            (0..rows.len())
                .filter(|&i| rows[i].kind == "待核" && self.src_ok(&rows[i]))
                .collect()
        } else if self.search_all && !kw.is_empty() {
            (0..rows.len()).filter(|&i| self.src_ok(&rows[i])).collect()
        } else {
            v.view.clone()
        };
        let mut list: Vec<usize> = base
            .into_iter()
            .filter(|&i| {
                let r = &rows[i];
                self.pick.as_ref().is_none_or(|f| f.matches(r))
                    && self.kind.is_none_or(|k| k == r.kind)
                    && (kw.is_empty()
                        || [
                            &r.cat, &r.party, &r.desc, &r.method, &r.status, &r.time, &r.reason,
                        ]
                        .iter()
                        .any(|s| s.to_lowercase().contains(&kw))
                        || r.src.contains(&kw))
            })
            .collect();
        list.reverse();
        let mut sum = Sum::default();
        for &i in &list {
            sum.add(&rows[i]);
        }
        let count = list.len();
        self.list = Rc::new(list);

        let head = if pending {
            "全部账期 · 待核对".to_owned()
        } else if self.search_all && !kw.is_empty() {
            "全部日期 · 搜索结果".to_owned()
        } else {
            format!("{} · 流水明细", self.scope_label())
        };
        let mut tools = div().flex().items_center().gap(px(8.));
        if !pending && !kw.is_empty() {
            let all = self.search_all;
            let tx = tx.clone();
            tools = tools.child(
                div().occlude().child(
                    Checkbox::new("search-all")
                        .label("搜索全部日期")
                        .checked(all)
                        .on_click(move |checked: &bool, window, cx| {
                            tx.send(Act::SearchAll(*checked), window, cx)
                        }),
                ),
            );
        }
        if !pending {
            let current = self.kind;
            let tx = tx.clone();
            tools = tools.child(
                div().occlude().child(
                    Button::new("kind")
                        .outline()
                        .label(current.map(label).unwrap_or("全部类型"))
                        .dropdown_caret(true)
                        .dropdown_menu(move |mut menu, _, _| {
                            for k in std::iter::once(None).chain(KINDS.iter().map(|k| Some(*k))) {
                                let tx = tx.clone();
                                menu = menu.item(
                                    PopupMenuItem::new(k.map(label).unwrap_or("全部类型"))
                                        .checked(k == current)
                                        .on_click(move |_, window, cx| {
                                            tx.send(Act::Kind(k), window, cx)
                                        }),
                                );
                            }
                            menu
                        }),
                ),
            );
        }
        if self.pick.is_some() || self.kind.is_some() || !self.query.is_empty() {
            tools = tools.child(
                button("clear-filters", &p, "清除筛选", false)
                    .on_click(tx.click(Act::ClearFilters)),
            );
        }
        let summary = if pending {
            format!(
                "{count} 条银行记录在平台账期内未找到同日同额的对应流水，暂不计入收支，不代表资金损失。点击日期可查看当天所有来源。"
            )
        } else {
            format!(
                "{count} 条  /  收入 {}  ·  支出 {}  ·  退款 {}  ·  净额 {} 元",
                money(sum.inc),
                money(sum.out),
                money(sum.back),
                money(sum.net())
            )
        };
        let header = columns(
            [
                "日期 / 时间",
                "来源",
                "对方 / 说明",
                "分类 / 支付方式",
                "金额（元）",
            ]
            .map(|n| div().flex().flex_col().child(n)),
        )
        .h(px(30.))
        .flex_shrink_0()
        .rounded(px(5.))
        .bg(p.track)
        .text_size(px(12.5))
        .text_color(p.muted);
        let body = if count == 0 {
            div()
                .py(px(30.))
                .flex()
                .justify_center()
                .child(muted(&p, "没有符合条件的流水", 13.))
                .into_any_element()
        } else {
            let key = format!(
                "{}-{}-{:?}-{}-{:?}-{:?}-{:?}-{}",
                self.page as u8,
                self.period(),
                self.day,
                self.query,
                self.kind,
                self.source,
                self.pick.as_ref().map(|f| &f.name),
                self.search_all
            );
            if key != self.list_key {
                self.list_key = key;
                self.rows_scroll.scroll_to_item(0, ScrollStrategy::Top);
            }
            let list = uniform_list(
                "rows",
                count,
                cx.processor(|this, range: Range<usize>, _, cx| {
                    let tx = Tx(cx.entity().downgrade());
                    let list = this.list.clone();
                    range
                        .filter_map(|i| list.get(i).map(|&row| this.ledger_row(row, &tx)))
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.rows_scroll)
            .size_full();
            div()
                .relative()
                .when_some(height, |d, h| d.h(px(h)))
                .when(height.is_none(), |d| d.flex_1().min_h_0())
                .child(list)
                .vertical_scrollbar(&self.rows_scroll)
                .into_any_element()
        };
        card(&p)
            .when(height.is_none(), |d| d.flex_1().min_h_0())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(title(&p, head))
                    .child(div().flex_1())
                    .child(tools),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(muted(&p, summary, 13.).min_w_0())
                    .when_some(self.pick.as_ref(), |d, f| {
                        d.child(
                            link("unpick", &p, format!("{} ×", f.name))
                                .on_click(tx.click(Act::Pick(None))),
                        )
                    }),
            )
            .child(header)
            .child(body)
    }

    fn ledger_row(&self, idx: usize, tx: &Tx) -> Stateful<Div> {
        let p = self.pal;
        let r = &self.report.rows[idx];
        let who = if r.party.is_empty() || r.party == "/" {
            r.cat.clone()
        } else {
            r.party.clone()
        };
        let desc = if r.desc == "/" { "" } else { &r.desc };
        let method = if r.method == "/" { "" } else { &r.method };
        let (sign, color) = match r.kind {
            "收入" => ("+", p.income),
            "支出" => ("-", p.expense),
            "退款" => ("+", p.refund),
            _ => ("", p.muted),
        };
        let note: Vec<&str> = [label(r.kind), &r.status, &r.reason]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect();
        let file = self
            .report
            .files
            .get(r.file)
            .map(String::as_str)
            .unwrap_or("");
        let date = r.time[..10].to_owned();
        let hint = format!(
            "{} · {}\n{}\n{}\n来源文件：{file} 第 {} 行",
            r.time, r.src, who, desc, r.line
        );
        columns([
            div()
                .flex()
                .flex_col()
                .child(
                    div().flex().child(
                        link(("date", idx), &p, date.clone())
                            .text_size(px(13.5))
                            .tooltip(tip("在日历中查看这一天"))
                            .on_click(tx.click(Act::Day(date))),
                    ),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(p.muted)
                        .child(r.time.get(11..).unwrap_or("").to_owned()),
                ),
            two_lines(&p, r.src.clone(), r.raw.clone()),
            two_lines(&p, who, desc.to_owned()),
            two_lines(&p, r.cat.clone(), method.to_owned()),
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(14.5))
                        .text_color(color)
                        .whitespace_nowrap()
                        .child(format!("{sign}{}", money(r.amount))),
                )
                .child(
                    clip(note.join(" · "))
                        .max_w_full()
                        .text_size(px(12.))
                        .text_color(p.muted),
                ),
        ])
        .id(("row", idx))
        .h(px(ROW_H))
        .border_b_1()
        .border_color(p.line)
        .hover(move |s| s.bg(p.hover.opacity(0.7)))
        .tooltip(tip(hint))
    }
}
