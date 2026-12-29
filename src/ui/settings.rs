//! Settings page (appearance, imported files, reconciliation notes, about)
//! and the welcome page shown before anything is imported.

use crate::ledger::Row;
use crate::store::{self, Origin};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, img, prelude::FluentBuilder, px,
};
use gpui_component::Icon;

use super::chrome::logo;
use super::theme::{Appearance, Pal};
use super::widgets::{button, card, clip, danger_button, link, muted, rule, seg, tip};
use super::{Act, Arvix, Tx};

fn section(p: &Pal, text: &'static str) -> Div {
    div()
        .mt(px(10.))
        .mb(px(2.))
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.ink)
        .child(text)
}

impl Arvix {
    fn data_panel(&self, tx: &Tx) -> Div {
        let p = self.pal;
        let rep = &self.report;
        let paired = rep.rows.iter().filter(|r| r.kind == "重复").count();
        let open = self.data_open;
        let head = div()
            .id("data-toggle")
            .flex()
            .items_center()
            .gap(px(8.))
            .cursor_pointer()
            .on_click(tx.click(Act::DataOpen(!open)))
            .child(
                Icon::empty()
                    .path(if open {
                        "icons/chevron-down.svg"
                    } else {
                        "icons/chevron-right.svg"
                    })
                    .size(px(14.))
                    .text_color(p.muted),
            )
            .child(div().flex_1().min_w_0().child(format!(
                "已保存 {} 份账单 · {} 条流水 · 跨文件重复 {} 条已忽略 · 银行配对 {} 条",
                rep.files.len(),
                rep.rows.len(),
                rep.duplicates,
                paired
            )))
            .child(muted(
                &p,
                if open {
                    "收起".to_owned()
                } else {
                    format!("展开 {} 份账单", rep.files.len())
                },
                12.5,
            ));
        let mut panel = div().flex().flex_col().gap(px(6.)).child(head);
        if let Some(store) = &self.store {
            let small = |id: &'static str, text: &'static str, act: Act| {
                link(id, &p, text)
                    .text_size(px(12.5))
                    .on_click(tx.click(act))
            };
            let movable = store.origin != Origin::Env;
            let at_default = store::default_root().is_none_or(|d| d == store.root);
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(muted(&p, format!("保存位置：{}", store.root.display()), 12.5).min_w_0())
                    .child(small("open-dir", "打开文件夹", Act::OpenDir))
                    .when(movable, |d| {
                        d.child(small("move-data", "更改位置", Act::MoveData))
                    })
                    .when(movable && !at_default, |d| {
                        d.child(small("default-data", "恢复默认位置", Act::DefaultData))
                    })
                    .when(!movable, |d| {
                        d.child(muted(&p, "由 ARVIX_HOME 环境变量指定", 12.5))
                    }),
            );
        }
        if !open {
            return panel.child(self.data_actions(tx));
        }
        for msg in &rep.skipped {
            panel = panel.child(
                div()
                    .text_size(px(13.))
                    .text_color(p.refund)
                    .child(msg.clone()),
            );
        }
        for (i, name) in rep.files.iter().enumerate() {
            let mine: Vec<&Row> = rep.rows.iter().filter(|r| r.file == i).collect();
            let span = match (mine.first(), mine.last()) {
                (Some(a), Some(b)) => format!("{} 至 {}", &a.time[..10], &b.time[..10]),
                _ => "无新增流水".into(),
            };
            let src = mine.first().map(|r| r.src.as_str()).unwrap_or("");
            panel = panel.child(rule(&p)).child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .id(("file", i))
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .tooltip(tip(name.clone()))
                            .child(clip(name.clone()).text_size(px(13.5)))
                            .child(muted(
                                &p,
                                format!("{src} · {} 条 · {span}", mine.len()),
                                12.,
                            )),
                    )
                    .child(
                        button(("remove", i), &p, "移除", false)
                            .tooltip(tip("从软件中移除这份账单，原始文件不受影响"))
                            .on_click(tx.click(Act::Remove(rep.paths[i].clone()))),
                    ),
            );
        }
        if rep.files.is_empty() && rep.skipped.is_empty() {
            panel = panel.child(muted(&p, "还没有导入任何账单", 13.));
        }
        panel.child(self.data_actions(tx))
    }

    fn data_actions(&self, tx: &Tx) -> Div {
        let p = self.pal;
        let rep = &self.report;
        let mut clear = div().flex().items_center().gap(px(8.));
        if self.confirm_clear {
            clear = clear
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(p.refund)
                        .child("将删除软件保存的账单副本，原始文件不受影响"),
                )
                .child(danger_button("clear-yes", &p, "确定清空").on_click(tx.click(Act::ClearAll)))
                .child(
                    button("clear-no", &p, "取消", false)
                        .on_click(tx.click(Act::ConfirmClear(false))),
                );
        } else if !rep.files.is_empty() {
            clear = clear.child(
                button("clear", &p, "清空全部数据", false)
                    .on_click(tx.click(Act::ConfirmClear(true))),
            );
        }
        div()
            .mt(px(6.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(button("import-files", &p, "＋ 导入账单", true).on_click(tx.click(Act::Import)))
            .child(
                button("import-folder", &p, "导入文件夹", false)
                    .on_click(tx.click(Act::ImportFolder)),
            )
            .child(div().flex_1())
            .child(clear)
    }

    pub(super) fn settings(&self, tx: &Tx, _: &mut Context<Self>) -> impl IntoElement {
        let p = self.pal;
        let cur = Appearance::ALL
            .iter()
            .position(|m| *m == self.appearance)
            .unwrap_or(0);
        let theme_tx = tx.clone();
        let notes = [
            "净额 = 收入 + 退款 - 支出。收入和支出包含普通转账、红包，不能直接视为工资和生活消费。支出按支付日计，退款按到账日单列。",
            "钱包存取、提现、已识别的本人互转、小荷包转入转出和投资划转不计入收支；平台标为不计收支的共享支付、他人代付不计入个人支出。",
            "同一来源按交易号去重，无交易号时按完整行和出现次序去重，所以重复导入同一时间段的账单不会重复计算。",
            "工商银行、建设银行与微信、支付宝、同花顺按日期、方向、金额及渠道和卡号做一对一匹配，匹配上的银行记录标为“银行配对”，以平台记录为准；能看出是微信或支付宝、但平台账期内找不到对应记录的银行流水标为“待核对”，暂不汇总。建行导出里渠道经常被遮挡，对不上的刷卡消费仍按银行记录计入。",
            "分类按原账单和关键词推断，请以原始记录为准。",
        ];
        div()
            .w_full()
            .max_w(px(960.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .pb(px(16.))
            .child(section(&p, "外观"))
            .child(
                card(&p).child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(16.))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(div().text_size(px(13.5)).child("主题"))
                                .child(muted(
                                    &p,
                                    "窗口与图表的深浅色。跟随系统时随 Windows 的颜色模式自动切换。",
                                    12.5,
                                )),
                        )
                        .child(seg(
                            "appearance",
                            &p,
                            &Appearance::ALL.map(Appearance::label),
                            cur,
                            move |i, window, cx| {
                                theme_tx.send(Act::Appearance(Appearance::ALL[i]), window, cx)
                            },
                        )),
                ),
            )
            .child(section(&p, "数据"))
            .child(card(&p).child(self.data_panel(tx)))
            .child(section(&p, "统计口径"))
            .child(
                card(&p)
                    .gap(px(6.))
                    .children(notes.map(|n| muted(&p, n, 13.))),
            )
            .child(section(&p, "关于"))
            .child(
                card(&p)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(img(logo(44)).size(px(44.)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(15.))
                                            .child(format!("Arvix  v{}", env!("CARGO_PKG_VERSION"))),
                                    )
                                    .child(muted(&p, "本地运行的收支对账工具，账单只保存在本机。", 12.5)),
                            ),
                    )
                    .child(muted(
                        &p,
                        "支持微信支付账单（XLSX）、支付宝账单（CSV）、工商银行明细（CSV）、建设银行活期明细（XLS）、同花顺资金流水（XLS）。",
                        12.5,
                    )),
            )
    }

    pub(super) fn empty(&self, tx: &Tx) -> impl IntoElement {
        let p = self.pal;
        let line = |t: &'static str| muted(&p, SharedString::from(t), 12.5);
        div()
            .id("empty")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .pt(px(48.))
            .child(
                card(&p)
                    .w(px(560.))
                    .px(px(40.))
                    .py(px(34.))
                    .rounded(px(12.))
                    .items_center()
                    .gap(px(6.))
                    .child(img(logo(56)).size(px(56.)))
                    .child(div().mt(px(6.)).text_size(px(22.)).child("还没有导入流水"))
                    .child(
                        muted(
                            &p,
                            "导入微信、支付宝、工商银行、建设银行或同花顺导出的账单，软件会自动去重、识别退款与内部划转并完成对账。导入的数据保存在本机，下次打开自动载入；之后再导入新账单会与已有数据合并，重复的流水不会重复计算。",
                            13.5,
                        )
                        .text_center(),
                    )
                    .child(
                        div()
                            .mt(px(14.))
                            .flex()
                            .gap(px(10.))
                            .child(
                                button("empty-import", &p, "选择账单文件", true)
                                    .h(px(36.))
                                    .w(px(136.))
                                    .text_size(px(14.))
                                    .on_click(tx.click(Act::Import)),
                            )
                            .child(
                                button("empty-folder", &p, "导入整个文件夹", false)
                                    .h(px(36.))
                                    .w(px(136.))
                                    .text_size(px(14.))
                                    .on_click(tx.click(Act::ImportFolder)),
                            ),
                    )
                    .child(line("也可以把账单文件或文件夹直接拖进窗口 · Ctrl+O 快速导入").mt(px(8.)))
                    .child(rule(&p).my(px(10.)))
                    .child(line("微信支付账单（XLSX） · 支付宝账单（CSV）"))
                    .child(line("工商银行明细（CSV） · 建设银行活期明细（XLS）"))
                    .child(line("同花顺资金流水（XLS）"))
                    .child(line("其他表格会先自动识别并预览，确认后记住，下次同样表头直接导入")),
            )
    }
}
