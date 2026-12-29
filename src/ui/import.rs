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
                    text: rejected.join("；"),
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
            parts.push(format!("新增 {} 份账单", r.added.len()));
        }
        if !r.existing.is_empty() {
            parts.push(format!("{} 份之前已导入，已跳过", r.existing.len()));
        }
        if !r.failed.is_empty() {
            parts.push(format!(
                "{} 份无法导入：{}",
                r.failed.len(),
                r.failed.join("；")
            ));
        }
        self.notice = Some(Notice {
            text: parts.join("，"),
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
                    .set_title("选择包含账单的文件夹")
                    .pick_folder()
                    .await
                    .into_iter()
                    .map(|f| f.path().to_path_buf())
                    .collect()
            } else {
                dialog
                    .set_title("选择要导入的账单（可多选）")
                    .add_filter("账单表格", &["csv", "xls", "xlsx"])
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
            pending.guess.note = "已按你改过的列重新识别，请再核对预览。".into();
        } else {
            pending.guess.preview.clear();
            pending.guess.sure = false;
            pending.guess.note = "这组列读不出流水，请继续改。".into();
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
                text: "请填写来源名称，例如招商银行".into(),
                error: true,
            });
            return;
        }
        pending.guess.map.source = name;
        let Some(store) = &self.store else { return };
        if let Err(e) = store.remember(pending.guess.map.clone()) {
            self.notice = Some(Notice {
                text: format!("保存识别规则失败：{e:#}"),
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
                imported.failed.join("；")
            } else {
                format!("已导入 {}", imported.added.join("、"))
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
                .child(div().w(px(40.)).child(r.raw.clone()))
                .child(div().w(px(72.)).child(format::money(r.amount)))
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
                .unwrap_or_else(|| "未识别".into())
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
                        .child(widgets::title(&p, "发现一种新的账单格式"))
                        .child(widgets::muted(&p, file, 12.5))
                        .child(widgets::muted(
                            &p,
                            if pending.guess.sure {
                                pending.guess.note.clone()
                            } else {
                                "请核对预览，并确认来源名称。".into()
                            },
                            13.,
                        ))
                        .when(more > 0, |d| {
                            d.child(widgets::muted(
                                &p,
                                format!("后面还有 {more} 份需要确认"),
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
                                        format!("日期：{}", col(Some(map.date))),
                                        false,
                                    )
                                    .on_click(tx.click(Act::GuessCol("date"))),
                                )
                                .child(
                                    widgets::button(
                                        "guess-amount",
                                        &p,
                                        format!("金额：{}", col(map.amount.or(map.income))),
                                        false,
                                    )
                                    .on_click(tx.click(Act::GuessCol("amount"))),
                                )
                                .child(
                                    widgets::button(
                                        "guess-party",
                                        &p,
                                        format!("对方：{}", col(map.party)),
                                        false,
                                    )
                                    .on_click(tx.click(Act::GuessCol("party"))),
                                )
                                .child(
                                    widgets::button(
                                        "guess-summary",
                                        &p,
                                        format!("摘要：{}", col(map.summary)),
                                        false,
                                    )
                                    .on_click(tx.click(Act::GuessCol("summary"))),
                                ),
                        )
                        .child(widgets::muted(&p, "列不对时，点上面的按钮换一列。", 12.5))
                        .children(rows)
                        .child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(
                                    widgets::button("guess-ok", &p, "按这个结果导入", true)
                                        .on_click(tx.click(Act::GuessConfirm)),
                                )
                                .child(
                                    widgets::button("guess-no", &p, "取消", false)
                                        .on_click(tx.click(Act::GuessCancel)),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}
