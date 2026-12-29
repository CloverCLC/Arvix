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

use super::format::{Sum, expense_money, label, money};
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
        let mut pending_amount = 0i64;
        for &i in &list {
            sum.add(&rows[i]);
            if rows[i].kind == "待核" {
                pending_amount += rows[i].amount;
            }
        }
        let count = list.len();
        self.list = Rc::new(list);

        let head = if pending {
            crate::lang::tr(
                "全部账期 · 待核对",
                "全部帳期 · 待核對",
                "All periods · Unmatched",
            )
            .to_owned()
        } else if self.search_all && !kw.is_empty() {
            crate::lang::tr(
                "全部日期 · 搜索结果",
                "全部日期 · 搜尋結果",
                "All dates · Search results",
            )
            .to_owned()
        } else {
            format!(
                "{} · {}",
                self.scope_label(),
                crate::lang::tr("流水明细", "流水明細", "Transactions")
            )
        };
        let mut tools = div().flex().items_center().gap(px(8.));
        if !pending && !kw.is_empty() {
            let all = self.search_all;
            let tx = tx.clone();
            tools = tools.child(
                div().occlude().child(
                    Checkbox::new("search-all")
                        .label(crate::lang::tr(
                            "搜索全部日期",
                            "搜尋全部日期",
                            "Search all dates",
                        ))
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
                        .label(current.map(label).unwrap_or(crate::lang::tr(
                            "全部类型",
                            "全部類型",
                            "All types",
                        )))
                        .dropdown_caret(true)
                        .dropdown_menu(move |mut menu, _, _| {
                            for k in std::iter::once(None).chain(KINDS.iter().map(|k| Some(*k))) {
                                let tx = tx.clone();
                                menu =
                                    menu.item(
                                        PopupMenuItem::new(k.map(label).unwrap_or(
                                            crate::lang::tr("全部类型", "全部類型", "All types"),
                                        ))
                                        .checked(k == current)
                                        .on_click(
                                            move |_, window, cx| tx.send(Act::Kind(k), window, cx),
                                        ),
                                    );
                            }
                            menu
                        }),
                ),
            );
        }
        if self.pick.is_some() || self.kind.is_some() || !self.query.is_empty() {
            tools = tools.child(
                button(
                    "clear-filters",
                    &p,
                    crate::lang::tr("清除筛选", "清除篩選", "Clear filters"),
                    false,
                )
                .on_click(tx.click(Act::ClearFilters)),
            );
        }
        let summary = if pending {
            crate::lang::fill(
                crate::lang::tr(
                    "{} 条银行记录，合计 {} 元，在平台账期内未找到同日同额的对应流水，暂不计入收支，不代表资金损失。点击日期可查看当天所有来源。",
                    "{} 條銀行記錄，合計 {} 元，在平台帳期內未找到同日同額的對應流水，暫不計入收支，不代表資金損失。點擊日期可查看當天所有來源。",
                    "{} bank rows totaling {} have no matching platform record on the same day and amount. They are left out of totals. Click a date to see every source that day.",
                ),
                &[&count.to_string(), &money(pending_amount)],
            )
        } else {
            crate::lang::fill(
                crate::lang::tr(
                    "{} 条  /  收入 {}  ·  支出 {}  ·  退款 {}  ·  净额 {} 元",
                    "{} 條  /  收入 {}  ·  支出 {}  ·  退款 {}  ·  淨額 {} 元",
                    "{} rows  /  Income {}  ·  Expense {}  ·  Refund {}  ·  Net {}",
                ),
                &[
                    &count.to_string(),
                    &money(sum.inc),
                    &expense_money(sum.out),
                    &money(sum.back),
                    &money(sum.net()),
                ],
            )
        };
        let header = columns(
            [
                crate::lang::tr("日期 / 时间", "日期 / 時間", "Date / time"),
                crate::lang::tr("来源", "來源", "Source"),
                crate::lang::tr("对方 / 说明", "對方 / 說明", "Party / note"),
                crate::lang::tr("分类 / 支付方式", "分類 / 支付方式", "Category / method"),
                crate::lang::tr("金额（元）", "金額（元）", "Amount (CNY)"),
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
                .child(muted(
                    &p,
                    crate::lang::tr(
                        "没有符合条件的流水",
                        "沒有符合條件的流水",
                        "No matching transactions",
                    ),
                    13.,
                ))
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
                            link(
                                "unpick",
                                &p,
                                format!("{} ×", crate::lang::group_label(&f.name, f.by_source)),
                            )
                            .on_click(tx.click(Act::Pick(None))),
                        )
                    }),
            )
            .child(header)
            .when(!pending, |d| d.child(self.edit_bar(tx)))
            .child(body)
    }

    fn edit_bar(&self, tx: &Tx) -> Div {
        let p = self.pal;
        let Some(idx) = self.selected else {
            return muted(
                &p,
                crate::lang::tr(
                    "点选一笔流水后，可以改分类或是否计入汇总。修正保存在本机，重新打开后仍会沿用。",
                    "點選一筆流水後，可以改分類或是否計入彙總。修正保存在本機，重新開啟後仍會沿用。",
                    "Select a row to change its category or whether it counts. Corrections stay on this computer.",
                ),
                12.5,
            );
        };
        let Some(row) = self.report.rows.get(idx) else {
            return div();
        };
        if row.edit_id().is_none() {
            return muted(
                &p,
                crate::lang::tr(
                    "这笔流水没有稳定键，不能保存修正。",
                    "這筆流水沒有穩定鍵，不能儲存修正。",
                    "This row has no stable key, so it cannot be corrected.",
                ),
                12.5,
            );
        }
        let mut cats: Vec<String> = [
            "餐饮美食",
            "交通出行",
            "日用百货",
            "住房租赁",
            "医疗健康",
            "教育培训",
            "文化休闲",
            "转账红包",
            "退款退回",
            "未分类",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        for r in &self.report.rows {
            if !r.cat.is_empty() && !cats.iter().any(|c| c == &r.cat) {
                cats.push(r.cat.clone());
            }
        }
        let current = row.cat.clone();
        let counted = row.counted();
        let cat_tx = tx.clone();
        let include_tx = tx.clone();
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(muted(
                &p,
                crate::lang::fill(
                    crate::lang::tr("正在修正：{}", "正在修正：{}", "Editing {}"),
                    &[&format!(
                        "{} {}",
                        &row.time[..10.min(row.time.len())],
                        if row.party.is_empty() {
                            &row.cat
                        } else {
                            &row.party
                        }
                    )],
                ),
                12.5,
            ))
            .child(
                div().occlude().child(
                    Button::new("edit-cat")
                        .outline()
                        .label(crate::lang::cat_label(&current).to_owned())
                        .dropdown_caret(true)
                        .dropdown_menu(move |mut menu, _, _| {
                            for cat in &cats {
                                let tx = cat_tx.clone();
                                let name = cat.clone();
                                menu = menu.item(
                                    PopupMenuItem::new(crate::lang::cat_label(cat).to_owned())
                                        .checked(cat == &current)
                                        .on_click(move |_, window, cx| {
                                            tx.send(Act::EditCat(name.clone()), window, cx)
                                        }),
                                );
                            }
                            menu
                        }),
                ),
            )
            .child(
                button(
                    "edit-include",
                    &p,
                    if counted {
                        crate::lang::tr("不计入汇总", "不計入彙總", "Leave out of totals")
                    } else {
                        crate::lang::tr("计入汇总", "計入彙總", "Count in totals")
                    },
                    false,
                )
                .on_click(include_tx.click(Act::EditInclude(!counted))),
            )
            .child(
                button(
                    "edit-restore",
                    &p,
                    crate::lang::tr("恢复规则结果", "恢復規則結果", "Restore rules"),
                    false,
                )
                .on_click(tx.click(Act::RestoreFix)),
            )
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
        let reason = crate::lang::reason(&r.reason);
        let note: Vec<&str> = [label(r.kind), &r.status, reason.as_str()]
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
            "{}",
            crate::lang::fill(
                crate::lang::tr(
                    "{} · {}\n{}\n{}\n来源文件：{} 第 {} 行",
                    "{} · {}\n{}\n{}\n來源檔案：{} 第 {} 列",
                    "{} · {}\n{}\n{}\nFile: {} line {}",
                ),
                &[
                    &r.time,
                    crate::lang::src_label(&r.src),
                    &who,
                    desc,
                    file,
                    &r.line.to_string(),
                ],
            )
        );
        columns([
            div()
                .flex()
                .flex_col()
                .child(
                    div().flex().child(
                        link(("date", idx), &p, date.clone())
                            .text_size(px(13.5))
                            .tooltip(tip(crate::lang::tr(
                                "在日历中查看这一天",
                                "在日曆中查看這一天",
                                "Show this day on the calendar",
                            )))
                            .on_click(tx.click(Act::Day(date))),
                    ),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(p.muted)
                        .child(r.time.get(11..).unwrap_or("").to_owned()),
                ),
            two_lines(
                &p,
                crate::lang::src_label(&r.src).to_owned(),
                crate::lang::raw_label(&r.raw).to_owned(),
            ),
            two_lines(&p, who, desc.to_owned()),
            two_lines(
                &p,
                crate::lang::cat_label(&r.cat).to_owned(),
                method.to_owned(),
            ),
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
        .when(self.selected == Some(idx), |d| d.bg(p.hover))
        .hover(move |s| s.bg(p.hover.opacity(0.7)))
        .cursor_pointer()
        .on_click(tx.click(Act::Select(Some(idx))))
        .tooltip(tip(hint))
    }
}
