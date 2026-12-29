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
    fn language_panel(&self, tx: &Tx) -> Div {
        let p = self.pal;
        let cur = crate::lang::Lang::ALL
            .iter()
            .position(|lang| *lang == crate::lang::choice())
            .unwrap_or(0);
        let lang_tx = tx.clone();
        let labels = crate::lang::Lang::ALL.map(crate::lang::Lang::native);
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
                    .child(div().text_size(px(13.5)).child(crate::lang::tr(
                        "界面语言",
                        "介面語言",
                        "Interface language",
                    )))
                    .child(muted(
                        &p,
                        crate::lang::tr(
                            "切换后立即生效。账单里的原文保持不变。",
                            "切換後立即生效。帳單裡的原文保持不變。",
                            "Takes effect immediately. Statement text stays as imported.",
                        ),
                        12.5,
                    )),
            )
            .child(seg("language", &p, &labels, cur, move |i, window, cx| {
                lang_tx.send(Act::Language(crate::lang::Lang::ALL[i]), window, cx)
            }))
    }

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
            .child(div().flex_1().min_w_0().child(crate::lang::fill(
                crate::lang::tr(
                    "已保存 {} 份账单 · {} 条流水 · 跨文件重复 {} 条已忽略 · 银行配对 {} 条",
                    "已儲存 {} 份帳單 · {} 條流水 · 跨檔案重複 {} 條已忽略 · 銀行配對 {} 條",
                    "Saved {} files · {} transactions · {} cross-file duplicates ignored · {} bank matches",
                ),
                &[
                    &rep.files.len().to_string(),
                    &rep.rows.len().to_string(),
                    &rep.duplicates.to_string(),
                    &paired.to_string(),
                ],
            )))
            .child(muted(
                &p,
                if open {
                    crate::lang::tr("收起", "收起", "Collapse").to_owned()
                } else {
                    crate::lang::fill(
                        crate::lang::tr("展开 {} 份账单", "展開 {} 份帳單", "Show {} files"),
                        &[&rep.files.len().to_string()],
                    )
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
                    .child(
                        muted(
                            &p,
                            crate::lang::fill(
                                crate::lang::tr("保存位置：{}", "儲存位置：{}", "Saved in {}"),
                                &[&store.root.display().to_string()],
                            ),
                            12.5,
                        )
                        .min_w_0(),
                    )
                    .child(small(
                        "open-dir",
                        crate::lang::tr("打开文件夹", "開啟資料夾", "Open folder"),
                        Act::OpenDir,
                    ))
                    .when(movable, |d| {
                        d.child(small(
                            "move-data",
                            crate::lang::tr("更改位置", "變更位置", "Change folder"),
                            Act::MoveData,
                        ))
                    })
                    .when(movable && !at_default, |d| {
                        d.child(small(
                            "default-data",
                            crate::lang::tr("恢复默认位置", "恢復預設位置", "Use default folder"),
                            Act::DefaultData,
                        ))
                    })
                    .when(!movable, |d| {
                        d.child(muted(
                            &p,
                            crate::lang::tr(
                                "由 ARVIX_HOME 环境变量指定",
                                "由 ARVIX_HOME 環境變數指定",
                                "Set by the ARVIX_HOME environment variable",
                            ),
                            12.5,
                        ))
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
                    .child(crate::lang::show_error(msg)),
            );
        }
        for (i, name) in rep.files.iter().enumerate() {
            let mine: Vec<&Row> = rep.rows.iter().filter(|r| r.file == i).collect();
            let span = match (mine.first(), mine.last()) {
                (Some(a), Some(b)) => crate::lang::fill(
                    crate::lang::tr("{} 至 {}", "{} 至 {}", "{} to {}"),
                    &[&a.time[..10], &b.time[..10]],
                ),
                _ => crate::lang::tr("无新增流水", "無新增流水", "No new transactions").into(),
            };
            let src = mine
                .first()
                .map(|r| crate::lang::src_label(&r.src))
                .unwrap_or("");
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
                                crate::lang::fill(
                                    crate::lang::tr(
                                        "{} · {} 条 · {}",
                                        "{} · {} 條 · {}",
                                        "{} · {} rows · {}",
                                    ),
                                    &[src, &mine.len().to_string(), &span],
                                ),
                                12.,
                            )),
                    )
                    .child(
                        button(
                            ("remove", i),
                            &p,
                            crate::lang::tr("移除", "移除", "Remove"),
                            false,
                        )
                        .tooltip(tip(crate::lang::tr(
                            "从软件中移除这份账单，原始文件不受影响",
                            "從軟體中移除這份帳單，原始檔案不受影響",
                            "Remove this statement from Arvix. The original file is kept.",
                        )))
                        .on_click(tx.click(Act::Remove(rep.paths[i].clone()))),
                    ),
            );
        }
        if rep.files.is_empty() && rep.skipped.is_empty() {
            panel = panel.child(muted(
                &p,
                crate::lang::tr(
                    "还没有导入任何账单",
                    "還沒有匯入任何帳單",
                    "No statements imported yet",
                ),
                13.,
            ));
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
                        .child(crate::lang::tr(
                            "将删除软件保存的账单副本，原始文件不受影响",
                            "將刪除軟體儲存的帳單副本，原始檔案不受影響",
                            "This deletes Arvix copies only. Original files stay.",
                        )),
                )
                .child(
                    danger_button(
                        "clear-yes",
                        &p,
                        crate::lang::tr("确定清空", "確定清空", "Clear"),
                    )
                    .on_click(tx.click(Act::ClearAll)),
                )
                .child(
                    button(
                        "clear-no",
                        &p,
                        crate::lang::tr("取消", "取消", "Cancel"),
                        false,
                    )
                    .on_click(tx.click(Act::ConfirmClear(false))),
                );
        } else if !rep.files.is_empty() {
            clear = clear.child(
                button(
                    "clear",
                    &p,
                    crate::lang::tr("清空全部数据", "清空全部資料", "Clear all data"),
                    false,
                )
                .on_click(tx.click(Act::ConfirmClear(true))),
            );
        }
        div()
            .mt(px(6.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                button(
                    "import-files",
                    &p,
                    crate::lang::tr("＋ 导入账单", "＋ 匯入帳單", "+ Import"),
                    true,
                )
                .on_click(tx.click(Act::Import)),
            )
            .child(
                button(
                    "import-folder",
                    &p,
                    crate::lang::tr("导入文件夹", "匯入資料夾", "Import folder"),
                    false,
                )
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
            crate::lang::tr(
                "净额 = 收入 + 退款 - 支出。收入和支出包含普通转账、红包，不能直接视为工资和生活消费。支出按支付日计，退款按到账日单列。",
                "淨額 = 收入 + 退款 - 支出。收入和支出包含普通轉帳、紅包，不能直接視為工資和生活消費。支出按支付日計，退款按到帳日單列。",
                "Net = income + refunds - expenses. Income and expenses include ordinary transfers and red packets, so they are not the same as salary and living costs. Expenses use the payment date; refunds are listed on the date they arrive.",
            ),
            crate::lang::tr(
                "钱包存取、提现、已识别的本人互转、小荷包转入转出和投资划转不计入收支；平台标为不计收支的共享支付、他人代付不计入个人支出。",
                "錢包存取、提現、已識別的本人互轉、小荷包轉入轉出和投資劃轉不計入收支；平台標為不計收支的共享支付、他人代付不計入個人支出。",
                "Wallet top-ups, withdrawals, recognized transfers to yourself, pocket transfers and investment moves are excluded. Shared payments and payments made by others are not counted as personal spending.",
            ),
            crate::lang::tr(
                "同一来源按交易号去重，无交易号时按完整行和出现次序去重，所以重复导入同一时间段的账单不会重复计算。",
                "同一來源按交易號去重，無交易號時按完整列和出現次序去重，所以重複匯入同一時段的帳單不會重複計算。",
                "Rows are deduplicated by transaction id within a source, or by the full row and its occurrence when there is no id. Importing the same period again does not count it twice.",
            ),
            crate::lang::tr(
                "工商银行、建设银行与微信、支付宝、同花顺按日期、方向、金额及渠道和卡号做一对一匹配，匹配上的银行记录标为“银行配对”，以平台记录为准；能看出是微信或支付宝、但平台账期内找不到对应记录的银行流水标为“待核对”，暂不汇总。建行导出里渠道经常被遮挡，对不上的刷卡消费仍按银行记录计入。",
                "工商銀行、建設銀行與微信、支付寶、同花順按日期、方向、金額及渠道和卡號做一對一匹配，匹配上的銀行記錄標為「銀行配對」，以平台記錄為準；能看出是微信或支付寶、但平台帳期內找不到對應記錄的銀行流水標為「待核對」，暫不彙總。建行匯出裡渠道經常被遮擋，對不上的刷卡消費仍按銀行記錄計入。",
                "Bank rows are matched one-to-one with WeChat, Alipay and Tonghuashun by date, direction, amount, channel and card. A matched bank row is marked as a bank match and the platform row is kept. A bank row that looks like WeChat or Alipay but has no match inside that platform's period is left unmatched and excluded from totals. CCB exports often hide the channel, so unmatched card spending is still counted from the bank row.",
            ),
            crate::lang::tr(
                "分类按原账单和关键词推断，请以原始记录为准。",
                "分類按原帳單和關鍵詞推斷，請以原始記錄為準。",
                "Categories come from the statement and keyword rules. Check the original record when it matters.",
            ),
        ];
        div()
            .w_full()
            .max_w(px(960.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .pb(px(16.))
            .child(section(&p, crate::lang::tr("外观", "外觀", "Appearance")))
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
                                .child(div().text_size(px(13.5)).child(crate::lang::tr(
                                    "主题", "主題", "Theme",
                                )))
                                .child(muted(
                                    &p,
                                    crate::lang::tr(
                                        "窗口与图表的深浅色。跟随系统时随 Windows 的颜色模式自动切换。",
                                        "視窗與圖表的深淺色。跟隨系統時隨 Windows 的顏色模式自動切換。",
                                        "Light or dark windows and charts. System follows the Windows color mode.",
                                    ),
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
            .child(section(&p, crate::lang::tr("语言", "語言", "Language")))
            .child(card(&p).child(self.language_panel(tx)))
            .child(section(&p, crate::lang::tr("数据", "資料", "Data")))
            .child(card(&p).child(self.data_panel(tx)))
            .child(section(
                &p,
                crate::lang::tr("统计口径", "統計口徑", "How totals are counted"),
            ))
            .child(
                card(&p)
                    .gap(px(6.))
                    .children(notes.map(|n| muted(&p, n, 13.))),
            )
            .child(section(&p, crate::lang::tr("关于", "關於", "About")))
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
                                    .child(muted(
                                        &p,
                                        crate::lang::tr(
                                            "本地运行的收支对账工具，账单只保存在本机。",
                                            "本機執行的收支對帳工具，帳單只保存在本機。",
                                            "A local reconciliation tool. Statements stay on this computer.",
                                        ),
                                        12.5,
                                    )),
                            ),
                    )
                    .child(muted(
                        &p,
                        crate::lang::tr(
                            "支持微信支付账单（XLSX）、支付宝账单（CSV）、工商银行明细（CSV）、建设银行活期明细（XLS）、同花顺资金流水（XLS）。",
                            "支援微信支付帳單（XLSX）、支付寶帳單（CSV）、工商銀行明細（CSV）、建設銀行活期明細（XLS）、同花順資金流水（XLS）。",
                            "Supports WeChat Pay (XLSX), Alipay (CSV), ICBC (CSV), CCB (XLS) and Tonghuashun (XLS).",
                        ),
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
                    .child(div().mt(px(6.)).text_size(px(22.)).child(crate::lang::tr(
                        "还没有导入流水",
                        "還沒有匯入流水",
                        "No transactions yet",
                    )))
                    .child(
                        muted(
                            &p,
                            crate::lang::tr(
                                "导入微信、支付宝、工商银行、建设银行或同花顺导出的账单，软件会自动去重、识别退款与内部划转并完成对账。导入的数据保存在本机，下次打开自动载入；之后再导入新账单会与已有数据合并，重复的流水不会重复计算。",
                                "匯入微信、支付寶、工商銀行、建設銀行或同花順匯出的帳單，軟體會自動去重、識別退款與內部劃轉並完成對帳。匯入的資料保存在本機，下次開啟自動載入；之後再匯入新帳單會與已有資料合併，重複的流水不會重複計算。",
                                "Import statements exported by WeChat, Alipay, ICBC, CCB or Tonghuashun. Arvix removes duplicates, recognizes refunds and internal transfers, and reconciles the accounts. Imported data stays on this computer and loads again next time. New files are merged, and repeated rows are not counted twice.",
                            ),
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
                                button(
                                    "empty-import",
                                    &p,
                                    crate::lang::tr("选择账单文件", "選擇帳單檔案", "Choose files"),
                                    true,
                                )
                                    .h(px(36.))
                                    .w(px(136.))
                                    .text_size(px(14.))
                                    .on_click(tx.click(Act::Import)),
                            )
                            .child(
                                button(
                                    "empty-folder",
                                    &p,
                                    crate::lang::tr("导入整个文件夹", "匯入整個資料夾", "Import a folder"),
                                    false,
                                )
                                    .h(px(36.))
                                    .w(px(136.))
                                    .text_size(px(14.))
                                    .on_click(tx.click(Act::ImportFolder)),
                            ),
                    )
                    .child(
                        line(crate::lang::tr(
                            "也可以把账单文件或文件夹直接拖进窗口 · Ctrl+O 快速导入",
                            "也可以把帳單檔案或資料夾直接拖進視窗 · Ctrl+O 快速匯入",
                            "Or drop files or a folder on the window · Ctrl+O to import",
                        ))
                        .mt(px(8.)),
                    )
                    .child(rule(&p).my(px(10.)))
                    .child(line(crate::lang::tr(
                        "微信支付账单（XLSX） · 支付宝账单（CSV）",
                        "微信支付帳單（XLSX） · 支付寶帳單（CSV）",
                        "WeChat Pay (XLSX) · Alipay (CSV)",
                    )))
                    .child(line(crate::lang::tr(
                        "工商银行明细（CSV） · 建设银行活期明细（XLS）",
                        "工商銀行明細（CSV） · 建設銀行活期明細（XLS）",
                        "ICBC (CSV) · CCB (XLS)",
                    )))
                    .child(line(crate::lang::tr(
                        "同花顺资金流水（XLS）",
                        "同花順資金流水（XLS）",
                        "Tonghuashun cash flow (XLS)",
                    )))
                    .child(line(crate::lang::tr(
                        "其他表格会先自动识别并预览，确认后记住，下次同样表头直接导入",
                        "其他表格會先自動識別並預覽，確認後記住，下次同樣表頭直接匯入",
                        "Other sheets are recognized and previewed first. After you confirm, the same header imports directly next time.",
                    ))),
            )
    }
}
