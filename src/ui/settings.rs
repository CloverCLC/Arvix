//! Settings page: Argus-style section list, search, and the welcome page
//! shown before anything is imported.

use crate::ledger::Row;
use crate::store::{self, Origin};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, img, prelude::FluentBuilder, px,
};
use gpui_component::Icon;
use gpui_component::input::Input;
use gpui_component::scroll::ScrollableElement;
use gpui_component::switch::Switch;

use super::chrome::logo;
use super::theme::{Appearance, Pal};
use super::widgets::{button, card, clip, danger_button, link, muted, rule, seg, tip};
use super::{Act, Arvix, SettingsSection, Tx, UpdateState};

const FONTS: [u8; 4] = [12, 13, 14, 15];

fn section(p: &Pal, section: SettingsSection) -> Div {
    div()
        .mt(px(4.))
        .mb(px(2.))
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.ink)
        .child(Icon::empty().path(section.icon()).size(px(15.)))
        .child(section.label())
}

fn hit(query: &str, words: &[&str]) -> bool {
    let query = query.trim();
    if query.is_empty() {
        return true;
    }
    let query = query.to_lowercase();
    words
        .iter()
        .any(|word| word.to_lowercase().contains(&query))
}

fn font_label(size: u8) -> &'static str {
    match size {
        12 => crate::lang::tr("较小", "較小", "Small"),
        14 => crate::lang::tr("较大", "較大", "Large"),
        15 => crate::lang::tr("更大", "更大", "Larger"),
        _ => crate::lang::tr("标准", "標準", "Default"),
    }
}

fn row(
    p: &Pal,
    title: &'static str,
    desc: impl Into<SharedString>,
    control: impl IntoElement,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(16.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().text_size(px(13.5)).child(title))
                .child(muted(p, desc, 12.5)),
        )
        .child(control)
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
        row(
            &p,
            crate::lang::tr("界面语言", "介面語言", "Interface language"),
            crate::lang::tr(
                "切换后立即生效。账单里的原文保持不变。",
                "切換後立即生效。帳單裡的原文保持不變。",
                "Takes effect immediately. Statement text stays as imported.",
            ),
            seg("language", &p, &labels, cur, move |i, window, cx| {
                lang_tx.send(Act::Language(crate::lang::Lang::ALL[i]), window, cx)
            }),
        )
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

    fn show_section(&self, section: SettingsSection) -> bool {
        self.settings_q.trim().is_empty() && self.settings_section == section
            || !self.settings_q.trim().is_empty()
    }

    fn update_text(&self) -> String {
        match &self.update {
            UpdateState::Idle => {
                if crate::store::installed() {
                    crate::lang::tr(
                        "还没有检查。安装版发现新版本后，会在应用内下载安装包。",
                        "還沒有檢查。安裝版發現新版本後，會在應用內下載安裝包。",
                        "Not checked yet. An installed copy downloads the Setup package in the app.",
                    )
                } else {
                    crate::lang::tr(
                        "还没有检查。便携版发现新版本后，打开下载页替换程序即可。",
                        "還沒有檢查。便攜版發現新版本後，開啟下載頁替換程式即可。",
                        "Not checked yet. This portable copy opens the download page when a newer version is found.",
                    )
                }
                .into()
            }
            UpdateState::Checking => {
                crate::lang::tr("正在检查更新…", "正在檢查更新…", "Checking for updates…").into()
            }
            UpdateState::Current => crate::lang::fill(
                crate::lang::tr(
                    "已是最新版本 v{}",
                    "已是最新版本 v{}",
                    "Arvix {} is up to date",
                ),
                &[crate::update::current()],
            ),
            UpdateState::Available(remote) => crate::lang::fill(
                crate::lang::tr(
                    "发现新版本 v{}，当前是 v{}",
                    "發現新版本 v{}，目前是 v{}",
                    "Version {} is available. This copy is {}",
                ),
                &[&remote.version, crate::update::current()],
            ),
            UpdateState::Downloading(remote) => crate::lang::fill(
                crate::lang::tr(
                    "正在下载 v{} 的安装包…",
                    "正在下載 v{} 的安裝包…",
                    "Downloading Setup for {}…",
                ),
                &[&remote.version],
            ),
            UpdateState::Ready { remote, .. } => crate::lang::fill(
                crate::lang::tr(
                    "v{} 已准备好，重启后安装。",
                    "v{} 已準備好，重新啟動後安裝。",
                    "{} is ready. Restart to install.",
                ),
                &[&remote.version],
            ),
            UpdateState::Failed(err) => crate::lang::fill(
                crate::lang::tr("检查更新失败：{}", "檢查更新失敗：{}", "Could not check for updates: {}"),
                &[&crate::lang::show_error(err)],
            ),
        }
    }

    pub(super) fn settings(
        &self,
        tx: &Tx,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.pal;
        let q = self.settings_q.as_str();
        let searching = !q.trim().is_empty();
        let mut nav = div()
            .w(px(200.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                Input::new(&self.settings_search)
                    .cleanable(true)
                    .h(px(32.))
                    .text_size(px(13.)),
            );
        for section in SettingsSection::ALL {
            let selected = !searching && self.settings_section == section;
            nav = nav.child(
                div()
                    .id(section.id())
                    .h(px(32.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(6.))
                    .text_size(px(13.))
                    .text_color(if selected { p.ink } else { p.muted })
                    .when(selected, |d| d.bg(p.hover).font_weight(FontWeight::MEDIUM))
                    .when(!selected, |d| {
                        d.cursor_pointer()
                            .hover(move |s| s.bg(p.hover).text_color(p.ink))
                    })
                    .on_click(tx.click(Act::SettingsSection(section)))
                    .child(Icon::empty().path(section.icon()).size(px(15.)))
                    .child(section.label()),
            );
        }

        let mut shown = false;
        let mut body = div()
            .w_full()
            .max_w(px(960.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .pb(px(16.));

        if self.show_section(SettingsSection::Appearance)
            && hit(
                q,
                &[
                    "外观",
                    "外觀",
                    "appearance",
                    "主题",
                    "主題",
                    "theme",
                    "语言",
                    "語言",
                    "language",
                    "字号",
                    "字號",
                    "font",
                    "置顶",
                    "置頂",
                    "pin",
                ],
            )
        {
            let cur = Appearance::ALL
                .iter()
                .position(|m| *m == self.appearance)
                .unwrap_or(0);
            let theme_tx = tx.clone();
            let font_cur = FONTS.iter().position(|n| *n == self.font).unwrap_or(1);
            let font_tx = tx.clone();
            let pin_tx = tx.clone();
            let mut appearance = card(&p);
            if hit(
                q,
                &["主题", "主題", "theme", "浅色", "深色", "dark", "light"],
            ) || !searching
            {
                appearance = appearance.child(row(
                    &p,
                    crate::lang::tr("主题", "主題", "Theme"),
                    crate::lang::tr(
                        "窗口与图表的深浅色。跟随系统时随 Windows 的颜色模式自动切换。",
                        "視窗與圖表的深淺色。跟隨系統時隨 Windows 的顏色模式自動切換。",
                        "Light or dark windows and charts. System follows the Windows color mode.",
                    ),
                    seg(
                        "appearance",
                        &p,
                        &Appearance::ALL.map(Appearance::label),
                        cur,
                        move |i, window, cx| {
                            theme_tx.send(Act::Appearance(Appearance::ALL[i]), window, cx)
                        },
                    ),
                ));
            }
            if hit(q, &["语言", "語言", "language", "english", "中文"]) || !searching {
                appearance = appearance.child(self.language_panel(tx));
            }
            if hit(q, &["字号", "字號", "font", "字体", "字體"]) || !searching {
                appearance = appearance.child(row(
                    &p,
                    crate::lang::tr("界面字号", "介面字號", "Interface text size"),
                    crate::lang::tr(
                        "调整按钮、设置和说明文字的大小。",
                        "調整按鈕、設定和說明文字的大小。",
                        "Changes the size of buttons, settings and captions.",
                    ),
                    seg(
                        "font",
                        &p,
                        &FONTS.map(font_label),
                        font_cur,
                        move |i, window, cx| font_tx.send(Act::Font(FONTS[i]), window, cx),
                    ),
                ));
            }
            if hit(q, &["置顶", "置頂", "pin", "top"]) || !searching {
                appearance = appearance.child(row(
                    &p,
                    crate::lang::tr("窗口置顶", "視窗置頂", "Keep on top"),
                    crate::lang::tr(
                        "让窗口保持在其他窗口前面。下次打开时沿用这个选择。",
                        "讓視窗保持在其他視窗前面。下次開啟時沿用這個選擇。",
                        "Keep the window above others. The choice is remembered next time.",
                    ),
                    Switch::new("pin")
                        .checked(self.pinned)
                        .on_change(move |on, window, cx| pin_tx.send(Act::Pinned(*on), window, cx)),
                ));
            }
            shown = true;
            body = body
                .child(section(&p, SettingsSection::Appearance))
                .child(appearance);
        }

        if self.show_section(SettingsSection::Display)
            && hit(
                q,
                &[
                    "显示", "顯示", "display", "默认", "預設", "default", "按月", "按年", "month",
                    "year", "热力", "熱力", "heatmap", "支出", "收入", "总览", "總覽", "转账",
                    "红包",
                ],
            )
        {
            let yearly_tx = tx.clone();
            let heat_tx = tx.clone();
            let period = [
                crate::lang::tr("按月", "按月", "Month"),
                crate::lang::tr("按年", "按年", "Year"),
            ];
            let heat = [
                crate::lang::kind_label("支出"),
                crate::lang::kind_label("收入"),
                crate::lang::tr("总览", "總覽", "Overview"),
            ];
            let heat_index = match self.heat {
                "收入" => 1,
                "总览" => 2,
                _ => 0,
            };
            let mut display = card(&p);
            if hit(
                q,
                &["默认", "預設", "default", "按月", "按年", "month", "year"],
            ) || !searching
            {
                display = display.child(row(
                    &p,
                    crate::lang::tr("默认统计范围", "預設統計範圍", "Default period"),
                    crate::lang::tr(
                        "打开软件时，收支日历按月或按年汇总。",
                        "開啟軟體時，收支日曆按月或按年彙總。",
                        "Whether the cash calendar starts on the month or the year.",
                    ),
                    seg(
                        "period",
                        &p,
                        &period,
                        usize::from(self.yearly),
                        move |i, window, cx| yearly_tx.send(Act::DefaultYearly(i == 1), window, cx),
                    ),
                ));
            }
            if hit(
                q,
                &[
                    "热力", "熱力", "heatmap", "支出", "收入", "总览", "總覽", "expense", "income",
                    "overview",
                ],
            ) || !searching
            {
                display = display.child(row(
                    &p,
                    crate::lang::tr("默认热力图", "預設熱力圖", "Default heatmap"),
                    crate::lang::tr(
                        "打开软件时，日历热力图显示支出、收入或净额正负。",
                        "開啟軟體時，日曆熱力圖顯示支出、收入或淨額正負。",
                        "Whether the calendar heatmap starts on expenses, income, or the daily net.",
                    ),
                    seg(
                        "heat-default",
                        &p,
                        &heat,
                        heat_index,
                        move |i, window, cx| {
                            heat_tx.send(
                                Act::DefaultHeat(["支出", "收入", "总览"][i]),
                                window,
                                cx,
                            )
                        },
                    ),
                ));
            }
            if hit(
                q,
                &[
                    "转账", "轉帳", "红包", "紅包", "transfer", "gift", "口径", "口徑",
                ],
            ) || !searching
            {
                let xfer_tx = tx.clone();
                display = display.child(row(
                    &p,
                    crate::lang::tr("排除转账红包", "排除轉帳紅包", "Exclude transfers and gifts"),
                    crate::lang::tr(
                        "打开后，指标、热力图、柱状图、构成和商户汇总都不计入转账和红包。默认仍按现在的收支口径。",
                        "打開後，指標、熱力圖、柱狀圖、構成和商戶彙總都不計入轉帳和紅包。預設仍按現在的收支口徑。",
                        "When on, metrics, heatmap, bars, breakdown and merchants leave out transfers and red packets. Off keeps the current totals.",
                    ),
                    Switch::new("exclude-xfer")
                        .checked(self.exclude_xfer)
                        .on_change(move |on, window, cx| {
                            xfer_tx.send(Act::ExcludeXfer(*on), window, cx)
                        }),
                ));
            }
            shown = true;
            body = body
                .child(section(&p, SettingsSection::Display))
                .child(display);
        }

        if self.show_section(SettingsSection::Data)
            && hit(
                q,
                &[
                    "数据", "資料", "data", "导入", "匯入", "import", "保存", "儲存", "folder",
                    "清空", "clear",
                ],
            )
        {
            shown = true;
            body = body
                .child(section(&p, SettingsSection::Data))
                .child(card(&p).child(self.data_panel(tx)));
        }

        if self.show_section(SettingsSection::Updates)
            && hit(
                q,
                &[
                    "更新", "update", "检查", "檢查", "check", "github", "版本", "version",
                ],
            )
        {
            let auto_tx = tx.clone();
            let mut updates = card(&p).child(row(
                &p,
                crate::lang::tr("启动时检查更新", "啟動時檢查更新", "Check on startup"),
                crate::lang::tr(
                    "打开软件时向 GitHub 查询是否有新版本。不会发送账单。",
                    "開啟軟體時向 GitHub 查詢是否有新版本。不會傳送帳單。",
                    "Ask GitHub for a newer version at startup. Statements are not sent.",
                ),
                Switch::new("auto-updates")
                    .checked(self.auto_updates)
                    .on_change(move |on, window, cx| {
                        auto_tx.send(Act::AutoUpdates(*on), window, cx)
                    }),
            ));
            updates = updates.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(muted(&p, self.update_text(), 12.5).flex_1().min_w_0())
                    .child(
                        button(
                            "check-updates",
                            &p,
                            crate::lang::tr("检查更新", "檢查更新", "Check now"),
                            true,
                        )
                        .on_click(tx.click(Act::CheckUpdates)),
                    )
                    .when(matches!(self.update, UpdateState::Available(_)), |d| {
                        d.child(
                            button(
                                "download-update",
                                &p,
                                crate::lang::tr("打开下载", "開啟下載", "Download"),
                                false,
                            )
                            .on_click(tx.click(Act::DownloadUpdate)),
                        )
                    })
                    .when(matches!(self.update, UpdateState::Ready { .. }), |d| {
                        d.child(
                            button(
                                "install-update",
                                &p,
                                crate::lang::tr(
                                    "重启并更新",
                                    "重新啟動並更新",
                                    "Restart and update",
                                ),
                                true,
                            )
                            .on_click(tx.click(Act::InstallUpdate)),
                        )
                    }),
            );
            updates = updates.child(muted(
                &p,
                if crate::store::installed() {
                    crate::lang::tr(
                        "安装版会下载安装包。点“重启并更新”后需要管理员授权，完成后自动打开。",
                        "安裝版會下載安裝包。點「重新啟動並更新」後需要管理員授權，完成後自動開啟。",
                        "An installed copy downloads Setup. Restart and update asks for administrator permission, then opens Arvix again.",
                    )
                } else {
                    crate::lang::tr(
                        "便携版只提示新版本。下载后先关闭当前窗口，再用新的程序替换。",
                        "便攜版只提示新版本。下載後先關閉目前視窗，再用新的程式替換。",
                        "A portable copy only announces a new version. Close this window, then replace the program.",
                    )
                },
                12.5,
            ));
            shown = true;
            body = body
                .child(section(&p, SettingsSection::Updates))
                .child(updates);
        }

        if self.show_section(SettingsSection::Notes)
            && hit(
                q,
                &[
                    "统计", "統計", "口径", "口徑", "counting", "净额", "淨額", "net", "退款",
                    "refund",
                ],
            )
        {
            let notes = [
                crate::lang::tr(
                    "导入之后可以看花在哪、和上月差在哪。净额 = 收入 + 退款 - 支出。收入和支出包含普通转账、红包，不能直接视为工资和生活消费。支出按支付日计，退款按到账日单列。能对应到原支出的退款，分类分析时回冲原分类；对应不上的单独列为退款退回。",
                    "匯入之後可以看花在哪、和上月差在哪。淨額 = 收入 + 退款 - 支出。收入和支出包含普通轉帳、紅包，不能直接視為工資和生活消費。支出按支付日計，退款按到帳日單列。能對應到原支出的退款，分類分析時回沖原分類；對應不上的單獨列為退款退回。",
                    "After import you can see where money went and how this month differs from last month. Net = income + refunds - expenses. Income and expenses include ordinary transfers and red packets, so they are not the same as salary and living costs. Expenses use the payment date; refunds are listed on the date they arrive. A refund that can be tied to the original expense is charged back to that category; unmatched refunds stay in Refund.",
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
                    "分类按原账单和关键词推断，请以原始记录为准。可以改分析分类、以及是否计入汇总；修正保存在本机，不会改原始账单副本。",
                    "分類按原帳單和關鍵詞推斷，請以原始記錄為準。可以改分析分類、以及是否計入彙總；修正保存在本機，不會改原始帳單副本。",
                    "Categories come from the statement and keyword rules. Check the original record when it matters. You can change the analysis category and whether a row counts; corrections stay on this computer and do not rewrite the imported copies.",
                ),
            ];
            shown = true;
            body = body.child(section(&p, SettingsSection::Notes)).child(
                card(&p)
                    .gap(px(6.))
                    .children(notes.map(|n| muted(&p, n, 13.))),
            );
        }

        if self.show_section(SettingsSection::Shortcuts)
            && hit(
                q,
                &[
                    "快捷键",
                    "快捷鍵",
                    "shortcut",
                    "ctrl",
                    "导入",
                    "搜索",
                    "搜尋",
                    "置顶",
                ],
            )
        {
            let keys = [
                (
                    crate::lang::tr("导入账单", "匯入帳單", "Import statements"),
                    "Ctrl+O",
                ),
                (
                    crate::lang::tr(
                        "搜索对方、商品或分类",
                        "搜尋對方、商品或分類",
                        "Search party, item or category",
                    ),
                    "Ctrl+F",
                ),
                (
                    crate::lang::tr(
                        "在设置页搜索设置项",
                        "在設定頁搜尋設定項",
                        "Search settings",
                    ),
                    "Ctrl+F",
                ),
                (
                    crate::lang::tr("置顶窗口", "置頂視窗", "Keep the window on top"),
                    crate::lang::tr(
                        "标题栏置顶按钮",
                        "標題列置頂按鈕",
                        "Pin button on the title bar",
                    ),
                ),
            ];
            body = body.child(section(&p, SettingsSection::Shortcuts));
            let mut list = card(&p).gap(px(8.));
            for (name, key) in keys {
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(div().flex_1().text_size(px(13.5)).child(name))
                        .child(muted(&p, key, 12.5)),
                );
            }
            shown = true;
            body = body.child(list);
        }

        if self.show_section(SettingsSection::About)
            && hit(
                q,
                &[
                    "关于",
                    "關於",
                    "about",
                    "版本",
                    "version",
                    "github",
                    "许可",
                    "許可",
                    "license",
                    "arvix",
                    "卸载",
                    "解除安裝",
                    "uninstall",
                ],
            )
        {
            shown = true;
            body = body.child(section(&p, SettingsSection::About));
            body = body.child(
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
                                    .child(div().text_size(px(15.)).child(format!(
                                        "Arvix  v{}",
                                        env!("CARGO_PKG_VERSION")
                                    )))
                                    .child(muted(
                                        &p,
                                        crate::lang::tr(
                                            "本地运行的收支分析工具，账单只保存在本机。导入之后可以看花在哪、和上月差在哪。",
                                            "本機執行的收支分析工具，帳單只保存在本機。匯入之後可以看花在哪、和上月差在哪。",
                                            "A local spending analysis tool. Statements stay on this computer. After import you can see where money went and how this month differs from last month.",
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
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                link(
                                    "about-updates",
                                    &p,
                                    crate::lang::tr("检查更新", "檢查更新", "Check for updates"),
                                )
                                .on_click(tx.click(Act::OpenUpdates)),
                            )
                            .child(
                                link(
                                    "about-github",
                                    &p,
                                    crate::lang::tr("GitHub 仓库", "GitHub 倉庫", "GitHub repository"),
                                )
                                .on_click(tx.click(Act::OpenRepo)),
                            )
                            .child(
                                link(
                                    "about-releases",
                                    &p,
                                    crate::lang::tr("发布页", "發布頁", "Releases"),
                                )
                                .on_click(tx.click(Act::OpenReleases)),
                            )
                            .child(
                                link(
                                    "about-license",
                                    &p,
                                    "AGPL-3.0",
                                )
                                .on_click(tx.click(Act::OpenLicense)),
                            ),
                    )
                    .when(crate::store::installed(), |card| {
                        card.child(row(
                            &p,
                            crate::lang::tr("卸载 Arvix", "解除安裝 Arvix", "Uninstall Arvix"),
                            crate::lang::tr(
                                "打开卸载程序。账单和设置默认保留，卸载时可以勾选一并删除。",
                                "開啟解除安裝程式。帳單和設定預設保留，解除安裝時可以勾選一併刪除。",
                                "Opens the uninstaller. Statements and settings stay unless you choose to delete them.",
                            ),
                            button(
                                "uninstall",
                                &p,
                                crate::lang::tr("卸载", "解除安裝", "Uninstall"),
                                false,
                            )
                            .on_click(tx.click(Act::Uninstall)),
                        ))
                    }),
            );
        }

        if searching && !shown {
            body = body.child(muted(
                &p,
                crate::lang::tr(
                    "没有匹配的设置项",
                    "沒有符合的設定項",
                    "No matching settings",
                ),
                13.,
            ));
        }

        div().size_full().flex().gap(px(16.)).child(nav).child(
            div()
                .id("settings-scroll")
                .flex_1()
                .min_w_0()
                .overflow_y_scrollbar()
                .child(body),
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
                                "导入微信、支付宝、工商银行、建设银行或同花顺导出的账单，软件会自动去重、识别退款与内部划转并完成对账。导入之后可以看花在哪、和上月差在哪。导入的数据保存在本机，下次打开自动载入；之后再导入新账单会与已有数据合并，重复的流水不会重复计算。",
                                "匯入微信、支付寶、工商銀行、建設銀行或同花順匯出的帳單，軟體會自動去重、識別退款與內部劃轉並完成對帳。匯入之後可以看花在哪、和上月差在哪。匯入的資料保存在本機，下次開啟自動載入；之後再匯入新帳單會與已有資料合併，重複的流水不會重複計算。",
                                "Import statements exported by WeChat, Alipay, ICBC, CCB or Tonghuashun. Arvix removes duplicates, recognizes refunds and internal transfers, and reconciles the accounts. After import you can see where money went and how this month differs from last month. Imported data stays on this computer and loads again next time. New files are merged, and repeated rows are not counted twice.",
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
