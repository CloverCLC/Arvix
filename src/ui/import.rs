//! Import statements, and confirm a guessed layout before saving it.

use crate::ledger;
use crate::store::Store;
use gpui::{
    App, Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, Window, div, prelude::FluentBuilder, px,
};
use std::path::PathBuf;

use super::format;
use super::widgets;
use super::{Act, Arvix, Notice, Pending, Tx};

impl Arvix {
    pub(super) fn import(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        let Some(store) = &self.store else { return };
        let (found, failed) = Store::gather(paths);
        let maps = store.maps();
        let mut ready = Vec::new();
        let mut unknown = Vec::new();
        let mut rejected = failed;
        for path in found {
            match ledger::parse(&path, 0) {
                Ok(_) => ready.push(path),
                Err(err) if ledger::unknown_format(&err) => {
                    if maps.iter().any(|m| {
                        ledger::decode(&path)
                            .ok()
                            .is_some_and(|t| crate::ledger::guess::fits(&t, m))
                    }) {
                        ready.push(path);
                    } else {
                        match crate::ledger::guess::inspect(&path) {
                            Ok(guess) => unknown.push(Pending { path, guess }),
                            Err(e) => rejected.push(format!(
                                "{}：{e:#}",
                                path.file_name().unwrap_or_default().to_string_lossy()
                            )),
                        }
                    }
                }
                Err(err) => rejected.push(format!(
                    "{}：{err:#}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                )),
            }
        }
        if !unknown.is_empty() {
            self.pending = unknown;
        }
        if ready.is_empty() {
            if !rejected.is_empty() {
                self.notice = Some(Notice {
                    text: rejected
                        .iter()
                        .map(|msg| crate::lang::show_error(msg))
                        .collect::<Vec<_>>()
                        .join(crate::lang::tr("；", "；", "; ")),
                    error: true,
                });
            }
            cx.notify();
            return;
        }
        let was_empty = self.report.rows.is_empty();
        let mut r = store.import(&ready);
        r.failed.extend(rejected);
        let mut parts = vec![];
        if !r.added.is_empty() {
            parts.push(crate::lang::fill(
                crate::lang::tr("新增 {} 份账单", "新增 {} 份帳單", "Added {} statements"),
                &[&r.added.len().to_string()],
            ));
        }
        if !r.existing.is_empty() {
            parts.push(crate::lang::fill(
                crate::lang::tr(
                    "{} 份之前已导入，已跳过",
                    "{} 份之前已匯入，已跳過",
                    "{} already imported and skipped",
                ),
                &[&r.existing.len().to_string()],
            ));
        }
        if !r.failed.is_empty() {
            let failed = r
                .failed
                .iter()
                .map(|msg| crate::lang::show_error(msg))
                .collect::<Vec<_>>()
                .join(crate::lang::tr("；", "；", "; "));
            parts.push(crate::lang::fill(
                crate::lang::tr(
                    "{} 份无法导入：{}",
                    "{} 份無法匯入：{}",
                    "{} could not be imported: {}",
                ),
                &[&r.failed.len().to_string(), &failed],
            ));
        }
        self.notice = Some(Notice {
            text: parts.join(crate::lang::tr("，", "，", ", ")),
            error: r.added.is_empty() && !r.failed.is_empty(),
        });
        if !r.added.is_empty() {
            self.reload(was_empty);
        }
        cx.notify();
    }

    /// Asks for bill files (or a folder of them) and imports what is picked.
    pub(super) fn pick_files(&mut self, folder: bool, window: &mut Window, cx: &mut Context<Self>) {
        let dialog = rfd::AsyncFileDialog::new().set_parent(window);
        cx.spawn(async move |this, cx| {
            let paths: Vec<PathBuf> = if folder {
                dialog
                    .set_title(crate::lang::tr(
                        "选择包含账单的文件夹",
                        "選擇包含帳單的資料夾",
                        "Choose a folder of statements",
                    ))
                    .pick_folder()
                    .await
                    .into_iter()
                    .map(|f| f.path().to_path_buf())
                    .collect()
            } else {
                dialog
                    .set_title(crate::lang::tr(
                        "选择要导入的账单（可多选）",
                        "選擇要匯入的帳單（可多選）",
                        "Choose statements to import",
                    ))
                    .add_filter(
                        crate::lang::tr("账单表格", "帳單表格", "Statements"),
                        &["csv", "xls", "xlsx"],
                    )
                    .pick_files()
                    .await
                    .unwrap_or_default()
                    .iter()
                    .map(|f| f.path().to_path_buf())
                    .collect()
            };
            if !paths.is_empty() {
                this.update(cx, |this, cx| this.import(&paths, cx)).ok();
            }
        })
        .detach();
    }

    pub(super) fn cycle_guess(&mut self, field: &str) {
        let Some(pending) = self.pending.first_mut() else {
            return;
        };
        let n = pending.guess.map.header.len();
        if n == 0 {
            return;
        }
        let next = |cur: Option<usize>| Some(cur.map_or(0, |i| (i + 1) % n));
        let map = &mut pending.guess.map;
        match field {
            "date" => map.date = (map.date + 1) % n,
            "amount" => {
                map.amount = next(map.amount);
                map.income = None;
                map.expense = None;
            }
            "party" => map.party = next(map.party),
            "summary" => map.summary = next(map.summary),
            _ => {}
        }
        let path = pending.path.clone();
        let map = pending.guess.map.clone();
        if let Ok(table) = ledger::decode(&path)
            && let Ok(rows) = crate::ledger::guess::apply(&table, &map, 0)
        {
            pending.guess.preview = rows.into_iter().take(8).collect();
            pending.guess.sure = true;
            pending.guess.note = crate::lang::tr(
                "已按你改过的列重新识别，请再核对预览。",
                "已按你改過的列重新識別，請再核對預覽。",
                "Recognized again with the columns you chose. Check the preview.",
            )
            .into();
        } else {
            pending.guess.preview.clear();
            pending.guess.sure = false;
            pending.guess.note = crate::lang::tr(
                "这组列读不出流水，请继续改。",
                "這組列讀不出流水，請繼續改。",
                "These columns produced no transactions. Keep adjusting them.",
            )
            .into();
        }
    }

    pub(super) fn confirm_guess(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut pending) = self.pending.first().cloned() else {
            return;
        };
        let mut name = self.source_name.read(cx).value().trim().to_string();
        if name.is_empty() {
            name = pending.guess.map.source.clone();
        }
        if name.is_empty() {
            self.notice = Some(Notice {
                text: crate::lang::tr(
                    "请填写来源名称，例如招商银行",
                    "請填寫來源名稱，例如招商銀行",
                    "Enter a source name, for example China Merchants Bank",
                )
                .into(),
                error: true,
            });
            return;
        }
        pending.guess.map.source = name;
        let Some(store) = &self.store else { return };
        if let Err(e) = store.remember(pending.guess.map.clone()) {
            self.notice = Some(Notice {
                text: crate::lang::fill(
                    crate::lang::tr(
                        "保存识别规则失败：{}",
                        "儲存識別規則失敗：{}",
                        "Could not save the layout: {}",
                    ),
                    &[&crate::lang::show_error(&format!("{e:#}"))],
                ),
                error: true,
            });
            return;
        }
        self.pending.remove(0);
        if let Some(next) = self.pending.first() {
            let source = next.guess.map.source.clone();
            self.source_name
                .update(cx, |s, cx| s.set_value(source, window, cx));
        }
        let was_empty = self.report.rows.is_empty();
        let imported = store.import(std::slice::from_ref(&pending.path));
        self.notice = Some(Notice {
            text: if imported.added.is_empty() {
                imported
                    .failed
                    .iter()
                    .map(|msg| crate::lang::show_error(msg))
                    .collect::<Vec<_>>()
                    .join(crate::lang::tr("；", "；", "; "))
            } else {
                crate::lang::fill(
                    crate::lang::tr("已导入 {}", "已匯入 {}", "Imported {}"),
                    &[&imported.added.join(crate::lang::tr("、", "、", ", "))],
                )
            },
            error: imported.added.is_empty(),
        });
        if !imported.added.is_empty() {
            self.reload(was_empty);
        }
    }

    pub(super) fn guess_panel(&self, tx: &Tx, _cx: &App) -> Option<gpui::AnyElement> {
        let pending = self.pending.first()?;
        let p = self.pal;
        let file = pending
            .path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let more = self.pending.len().saturating_sub(1);
        let rows = pending.guess.preview.iter().map(|r| {
            div()
                .flex()
                .gap(px(10.))
                .text_size(px(12.5))
                .child(
                    div()
                        .w(px(88.))
                        .child(r.time.get(..10).unwrap_or(&r.time).to_owned()),
                )
                .child(
                    div()
                        .w(px(40.))
                        .child(crate::lang::raw_label(&r.raw).to_owned()),
                )
                .child(
                    div()
                        .w(px(72.))
                        .child(if r.kind == "支出" || r.raw == "支出" {
                            format::expense_money(r.amount)
                        } else {
                            format::money(r.amount)
                        }),
                )
                .child(
                    widgets::clip(if r.party.is_empty() {
                        r.cat.clone()
                    } else {
                        r.party.clone()
                    })
                    .flex_1(),
                )
        });
        let map = &pending.guess.map;
        let col = |i: Option<usize>| {
            i.and_then(|j| map.header.get(j))
                .cloned()
                .unwrap_or_else(|| crate::lang::tr("未识别", "未識別", "Unknown").to_owned())
        };
        Some(
            div()
                .id("guess")
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui::hsla(0., 0., 0., 0.35))
                .child(
                    widgets::card(&p)
                        .w(px(560.))
                        .gap(px(8.))
                        .child(widgets::title(
                            &p,
                            crate::lang::tr(
                                "发现一种新的账单格式",
                                "發現一種新的帳單格式",
                                "New statement layout",
                            ),
                        ))
                        .child(widgets::muted(&p, file, 12.5))
                        .child(widgets::muted(
                            &p,
                            if pending.guess.sure {
                                crate::lang::show_error(&pending.guess.note)
                            } else {
                                crate::lang::tr(
                                    "请核对预览，并确认来源名称。",
                                    "請核對預覽，並確認來源名稱。",
                                    "Check the preview and confirm the source name.",
                                )
                                .into()
                            },
                            13.,
                        ))
                        .when(more > 0, |d| {
                            d.child(widgets::muted(
                                &p,
                                crate::lang::fill(
                                    crate::lang::tr(
                                        "后面还有 {} 份需要确认",
                                        "後面還有 {} 份需要確認",
                                        "{} more still need confirmation",
                                    ),
                                    &[&more.to_string()],
                                ),
                                12.5,
                            ))
                        })
                        .child(gpui_component::input::Input::new(&self.source_name).h(px(34.)))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(8.))
                                .child(
                                    widgets::button(
                                        "guess-date",
                                        &p,
                                        crate::lang::fill(
                                            crate::lang::tr("日期：{}", "日期：{}", "Date: {}"),
                                            &[&col(Some(map.date))],
                                        ),
                                        false,
                                    )
                                    .on_click(tx.click(Act::GuessCol("date"))),
                                )
                                .child(
                                    widgets::button(
                                        "guess-amount",
                                        &p,
                                        crate::lang::fill(
                                            crate::lang::tr("金额：{}", "金額：{}", "Amount: {}"),
                                            &[&col(map.amount.or(map.income))],
                                        ),
                                        false,
                                    )
                                    .on_click(tx.click(Act::GuessCol("amount"))),
                                )
                                .child(
                                    widgets::button(
                                        "guess-party",
                                        &p,
                                        crate::lang::fill(
                                            crate::lang::tr("对方：{}", "對方：{}", "Party: {}"),
                                            &[&col(map.party)],
                                        ),
                                        false,
                                    )
                                    .on_click(tx.click(Act::GuessCol("party"))),
                                )
                                .child(
                                    widgets::button(
                                        "guess-summary",
                                        &p,
                                        crate::lang::fill(
                                            crate::lang::tr("摘要：{}", "摘要：{}", "Note: {}"),
                                            &[&col(map.summary)],
                                        ),
                                        false,
                                    )
                                    .on_click(tx.click(Act::GuessCol("summary"))),
                                ),
                        )
                        .child(widgets::muted(
                            &p,
                            crate::lang::tr(
                                "列不对时，点上面的按钮换一列。",
                                "列不對時，點上面的按鈕換一列。",
                                "If a column is wrong, click its button to pick another.",
                            ),
                            12.5,
                        ))
                        .children(rows)
                        .child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(
                                    widgets::button(
                                        "guess-ok",
                                        &p,
                                        crate::lang::tr(
                                            "按这个结果导入",
                                            "按這個結果匯入",
                                            "Import with this layout",
                                        ),
                                        true,
                                    )
                                    .on_click(tx.click(Act::GuessConfirm)),
                                )
                                .child(
                                    widgets::button(
                                        "guess-no",
                                        &p,
                                        crate::lang::tr("取消", "取消", "Cancel"),
                                        false,
                                    )
                                    .on_click(tx.click(Act::GuessCancel)),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}
