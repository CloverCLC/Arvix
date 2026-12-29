//! Arvix main window: app state, actions and page layout.

mod charts;
mod chrome;
mod format;
mod settings;
mod table;
mod theme;
mod widgets;

use crate::ledger::{self, Report, Row};
use crate::store::Store;
use chrono::{Days, NaiveDate};
use gpui::{
    App, AppContext, Bounds, ClickEvent, Context, Entity, ExternalPaths, FocusHandle,
    InteractiveElement, IntoElement, KeyBinding, MouseButton, ParentElement, Pixels, Render,
    StatefulInteractiveElement, Styled, Subscription, UniformListScrollHandle, WeakEntity, Window,
    actions, div,
    prelude::FluentBuilder, px,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::scroll::ScrollableElement;
use std::{cell::Cell, path::PathBuf, rc::Rc};

use format::{Sum, group};
use theme::{Appearance, Pal, pal};

actions!(arvix, [Find, OpenFiles]);

pub fn init(cx: &mut App) {
    theme::init_fonts(cx);
    cx.bind_keys([
        KeyBinding::new("ctrl-f", Find, None),
        KeyBinding::new("ctrl-o", OpenFiles, None),
    ]);
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Calendar,
    Ledger,
    Trend,
    Pending,
    Settings,
}

const PAGES: [(Page, &str); 5] = [
    (Page::Calendar, "收支日历"),
    (Page::Ledger, "流水明细"),
    (Page::Trend, "收支趋势"),
    (Page::Pending, "待核对"),
    (Page::Settings, "设置"),
];

const KINDS: [&str; 7] = ["收入", "支出", "退款", "划转", "待核", "重复", "不计"];

#[derive(Clone, PartialEq)]
struct Pick {
    name: String,
    names: Vec<String>,
    kind: &'static str,
    by_source: bool,
}

impl Pick {
    fn matches(&self, r: &Row) -> bool {
        r.kind == self.kind && self.names.contains(&group(r, self.by_source))
    }
}

#[derive(Clone)]
enum Act {
    Day(String),
    Month(String),
    Page(Page),
    Heat(&'static str),
    Yearly(bool),
    MonthPicker(bool),
    BySource(bool),
    Monthly(bool),
    Pick(Option<Pick>),
    Kind(Option<&'static str>),
    Source(Option<String>),
    GuessConfirm,
    GuessCancel,
    GuessCol(&'static str),
    SearchAll(bool),
    ClearFilters,
    Import,
    ImportFolder,
    ConfirmClear(bool),
    Remove(PathBuf),
    ClearAll,
    OpenDir,
    DataOpen(bool),
    MoveData,
    DefaultData,
    Appearance(Appearance),
    Pin,
    Dismiss,
}

/// Sends actions to the window's state from event handlers.
#[derive(Clone)]
struct Tx(WeakEntity<Arvix>);

impl Tx {
    fn send(&self, act: Act, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |this, cx| this.act(act, window, cx)).ok();
    }

    fn click(&self, act: Act) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let tx = self.clone();
        move |_, window, cx| tx.send(act.clone(), window, cx)
    }
}

#[derive(Clone)]
struct Pending {
    path: PathBuf,
    guess: crate::guess::Guess,
}

struct Notice {
    text: String,
    error: bool,
}

struct View {
    view: Vec<usize>,
    days: Vec<(String, Sum)>,
    sum: Sum,
}

pub struct Arvix {
    store: Option<Store>,
    report: Report,
    months: Vec<String>,
    start: String,
    end: String,
    month: String,
    day: Option<String>,
    page: Page,
    heat: &'static str,
    /// Whether the dashboard covers the whole year of `month` rather than the month.
    yearly: bool,
    month_open: bool,
    /// The year the month picker shows; shared with the popover, whose arrows change it.
    picker_year: Rc<Cell<i32>>,
    by_source: bool,
    monthly: bool,
    source: Option<String>,
    kind: Option<&'static str>,
    pick: Option<Pick>,
    search: Entity<InputState>,
    query: String,
    search_all: bool,
    appearance: Appearance,
    pal: Pal,
    pinned: bool,
    notice: Option<Notice>,
    confirm_clear: bool,
    /// Whether settings list the imported files.
    data_open: bool,
    /// Unknown statements waiting for the user to confirm the guessed columns.
    pending: Vec<Pending>,
    source_name: Entity<InputState>,
    focus: FocusHandle,
    /// Rows of the transaction list, newest first, as last rendered.
    list: Rc<Vec<usize>>,
    /// The filters `list` was built with; scrolled back to the top when they change.
    list_key: String,
    rows_scroll: UniformListScrollHandle,
    pie_bounds: Rc<Cell<Bounds<Pixels>>>,
    pie_hover: Option<usize>,
    _subscriptions: Vec<Subscription>,
}

impl Arvix {
    pub fn new(initial: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (store, notice) = match Store::open() {
            Ok(s) => (Some(s), None),
            Err(e) => (
                None,
                Some(Notice {
                    text: format!("无法打开本机数据目录，导入的数据不会被保存：{e:#}"),
                    error: true,
                }),
            ),
        };
        let appearance = store
            .as_ref()
            .and_then(Store::theme)
            .map_or(Appearance::System, |s| Appearance::parse(&s));
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索对方、商品或分类"));
        let source_name = cx.new(|cx| InputState::new(window, cx).placeholder("来源名称，例如招商银行"));
        let subscriptions = vec![
            cx.subscribe_in(&search, window, Self::on_search),
            cx.observe_window_appearance(window, |this, window, cx| {
                if this.appearance == Appearance::System {
                    this.apply_theme(window, cx);
                }
            }),
        ];
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut app = Self {
            store,
            report: Report::default(),
            months: vec![],
            start: String::new(),
            end: String::new(),
            month: String::new(),
            day: None,
            page: Page::Calendar,
            heat: "支出",
            yearly: false,
            month_open: false,
            picker_year: Rc::default(),
            by_source: false,
            monthly: false,
            source: None,
            kind: None,
            pick: None,
            search,
            query: String::new(),
            search_all: false,
            appearance,
            pal: pal(false),
            pinned: false,
            notice,
            confirm_clear: false,
            data_open: false,
            pending: vec![],
            source_name,
            focus,
            list: Rc::default(),
            list_key: String::new(),
            rows_scroll: UniformListScrollHandle::new(),
            pie_bounds: Rc::default(),
            pie_hover: None,
            _subscriptions: subscriptions,
        };
        app.apply_theme(window, cx);
        app.reload(true);
        if !initial.is_empty() {
            app.import(&initial, cx);
        }
        app
    }

    fn apply_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dark = self.appearance.is_dark(window);
        self.pal = pal(dark);
        theme::apply(dark, window, cx);
        cx.notify();
    }

    fn on_search(
        &mut self,
        state: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(event, InputEvent::Change) {
            return;
        }
        self.query = state.read(cx).value().to_string();
        if !self.query.is_empty() && !matches!(self.page, Page::Ledger | Page::Pending) {
            self.page = Page::Ledger;
            self.monthly = false;
            self.pick = None;
            self.kind = None;
        }
        cx.notify();
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.query.is_empty() {
            return;
        }
        self.query.clear();
        self.search
            .update(cx, |s, cx| s.set_value("", window, cx));
    }

    fn reload(&mut self, jump_latest: bool) {
        let files = self.store.as_ref().map(Store::files).unwrap_or_default();
        let maps = self.store.as_ref().map(Store::maps).unwrap_or_default();
        self.report = ledger::build_with(&files, &maps);
        let rows = &self.report.rows;
        self.months.clear();
        let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
            self.start.clear();
            self.end.clear();
            self.month.clear();
            self.day = None;
            return;
        };
        self.start = first.time[..10].to_owned();
        self.end = last.time[..10].to_owned();
        let (mut y, mut m): (i32, u32) = (
            self.start[..4].parse().unwrap_or(2000),
            self.start[5..7].parse().unwrap_or(1),
        );
        loop {
            let key = format!("{y:04}-{m:02}");
            let done = key.as_str() >= &self.end[..7];
            self.months.push(key);
            if done {
                break;
            }
            (y, m) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
        }
        if jump_latest || !self.months.contains(&self.month) {
            self.month = self.months.last().cloned().unwrap_or_default();
            self.day = None;
        }
        if self
            .source
            .as_ref()
            .is_some_and(|s| !rows.iter().any(|r| r.src == *s))
        {
            self.source = None;
        }
        self.pick = None;
    }

    fn import(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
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
                            .is_some_and(|t| crate::guess::fits(&t, m))
                    }) {
                        ready.push(path);
                    } else {
                        match crate::guess::inspect(&path) {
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

    /// Moves the saved data to `to`.
    fn relocate(&mut self, to: &std::path::Path) {
        let Some(store) = &mut self.store else { return };
        self.notice = Some(match store.relocate(to) {
            Ok(()) => Notice {
                text: format!("数据已移到 {}，之后都保存在这里", store.root.display()),
                error: false,
            },
            Err(e) => Notice {
                text: format!("更改保存位置失败：{e:#}"),
                error: true,
            },
        });
        self.reload(false);
    }

    /// Asks for a folder to keep the saved data in.
    fn pick_data_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dialog = rfd::AsyncFileDialog::new()
            .set_parent(window)
            .set_title("选择数据保存位置");
        cx.spawn(async move |this, cx| {
            if let Some(folder) = dialog.pick_folder().await {
                let path = folder.path().to_path_buf();
                this.update(cx, |this, cx| {
                    this.relocate(&path);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// Asks for bill files (or a folder of them) and imports what is picked.
    fn pick_files(&mut self, folder: bool, window: &mut Window, cx: &mut Context<Self>) {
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

    fn act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        match act {
            Act::Day(d) => {
                if matches!(self.page, Page::Pending | Page::Trend) {
                    self.page = Page::Calendar;
                    self.monthly = false;
                }
                self.month = d[..7].to_owned();
                self.day = if self.day.as_deref() == Some(&d) {
                    None
                } else {
                    Some(d)
                };
                self.pick = None;
                self.kind = None;
                self.clear_search(window, cx);
            }
            Act::Month(m) => {
                if self.months.contains(&m) {
                    self.month = m;
                    self.day = None;
                    self.pick = None;
                    if self.page == Page::Pending {
                        self.page = Page::Calendar;
                    }
                }
                self.month_open = false;
            }
            Act::MonthPicker(open) => {
                self.month_open = open;
                if open {
                    self.picker_year.set(self.month[..4].parse().unwrap_or(2000));
                }
            }
            Act::Page(page) => {
                self.page = page;
                self.kind = None;
                self.pick = None;
                self.monthly = page == Page::Trend;
                self.confirm_clear = false;
                self.clear_search(window, cx);
            }
            Act::Heat(h) => {
                self.heat = h;
                self.pick = None;
                self.kind = None;
            }
            Act::Yearly(y) => {
                self.yearly = y;
                self.day = None;
                self.pick = None;
                self.kind = None;
            }
            Act::BySource(b) => {
                self.by_source = b;
                self.pick = None;
                self.kind = None;
            }
            Act::Monthly(m) => self.monthly = m,
            Act::Pick(p) => {
                self.pick = if p == self.pick { None } else { p };
                self.kind = None;
            }
            Act::Kind(k) => {
                self.kind = k;
                self.pick = None;
            }
            Act::Source(s) => {
                self.source = s;
                self.pick = None;
            }
            Act::SearchAll(b) => self.search_all = b,
            Act::ClearFilters => {
                self.pick = None;
                self.kind = None;
                self.clear_search(window, cx);
            }
            Act::Import => self.pick_files(false, window, cx),
            Act::ImportFolder => self.pick_files(true, window, cx),
            Act::ConfirmClear(b) => self.confirm_clear = b,
            Act::Remove(path) => {
                if let Some(store) = &self.store {
                    let name = path.file_name().map(|n| n.to_string_lossy().to_string());
                    self.notice = Some(match store.remove(&path) {
                        Ok(()) => Notice {
                            text: format!("已移除 {}", name.unwrap_or_default()),
                            error: false,
                        },
                        Err(e) => Notice {
                            text: format!("移除失败：{e:#}"),
                            error: true,
                        },
                    });
                    self.reload(false);
                }
            }
            Act::ClearAll => {
                if let Some(store) = &self.store {
                    self.notice = Some(match store.clear() {
                        Ok(()) => Notice {
                            text: "已清空所有导入数据，原始账单文件不受影响".into(),
                            error: false,
                        },
                        Err(e) => Notice {
                            text: format!("清空失败：{e:#}"),
                            error: true,
                        },
                    });
                    self.confirm_clear = false;
                    self.reload(true);
                }
            }
            Act::DataOpen(open) => self.data_open = open,
            Act::MoveData => self.pick_data_dir(window, cx),
            Act::DefaultData => {
                if let Some(root) = crate::store::default_root() {
                    self.relocate(&root);
                }
            }
            Act::OpenDir => {
                if let Some(store) = &self.store {
                    cx.open_with_system(&store.root);
                }
            }
            Act::Appearance(m) => {
                self.appearance = m;
                if let Some(store) = &self.store {
                    store.save_theme(m.key());
                }
                self.apply_theme(window, cx);
            }
            Act::Pin => {
                self.pinned = !self.pinned;
                chrome::keep_on_top(window, self.pinned);
            }
            Act::Dismiss => self.notice = None,
            Act::GuessCancel => self.pending.clear(),
            Act::GuessCol(field) => self.cycle_guess(field),
            Act::GuessConfirm => self.confirm_guess(window, cx),
        }
        cx.notify();
    }

    fn cycle_guess(&mut self, field: &str) {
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
            && let Ok(rows) = crate::guess::apply(&table, &map, 0)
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

    fn confirm_guess(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    fn src_ok(&self, r: &Row) -> bool {
        self.source.as_deref().is_none_or(|s| r.src == s)
    }

    fn compute(&self) -> View {
        let rows = &self.report.rows;
        let (y, m) = (
            self.month[..4].parse::<i32>().unwrap_or(2000),
            self.month[5..7].parse::<u32>().unwrap_or(1),
        );
        let (first, next) = if self.yearly {
            (NaiveDate::from_ymd_opt(y, 1, 1), NaiveDate::from_ymd_opt(y + 1, 1, 1))
        } else if m == 12 {
            (NaiveDate::from_ymd_opt(y, 12, 1), NaiveDate::from_ymd_opt(y + 1, 1, 1))
        } else {
            (NaiveDate::from_ymd_opt(y, m, 1), NaiveDate::from_ymd_opt(y, m + 1, 1))
        };
        let (first, next) = (first.unwrap(), next.unwrap());
        let count = (next - first).num_days() as usize;
        let mut days: Vec<(String, Sum)> = (0..count)
            .map(|i| {
                let date = first + Days::new(i as u64);
                (date.format("%Y-%m-%d").to_string(), Sum::default())
            })
            .collect();
        let mut view = vec![];
        let mut sum = Sum::default();
        let period = self.period();
        let scope = self.day.as_deref().unwrap_or(period);
        for (i, r) in rows.iter().enumerate() {
            if !r.time.starts_with(period) || !self.src_ok(r) {
                continue;
            }
            if let (Ok(m), Ok(d)) = (r.time[5..7].parse::<u32>(), r.time[8..10].parse::<u32>())
                && let Some(date) = NaiveDate::from_ymd_opt(y, m, d)
                && let Ok(at) = usize::try_from((date - first).num_days())
                && at < count
            {
                days[at].1.add(r);
            }
            if r.time.starts_with(scope) {
                view.push(i);
                sum.add(r);
            }
        }
        View { view, days, sum }
    }

    /// The prefix of the dates the dashboard covers: `2026` or `2026-12`.
    fn period(&self) -> &str {
        if self.yearly { &self.month[..4] } else { &self.month }
    }

    fn scope_word(&self) -> &'static str {
        match (self.day.is_some(), self.yearly) {
            (true, _) => "当日",
            (false, true) => "本年",
            (false, false) => "本月",
        }
    }

    /// The selected day, year or month, for panel headings.
    fn scope_label(&self) -> String {
        match (&self.day, self.yearly) {
            (Some(d), _) => d.clone(),
            (None, true) => format!("{}年", &self.month[..4]),
            (None, false) => self.month.clone(),
        }
    }

    /// The page under the page bar.
    fn body(&mut self, tx: &Tx, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.page == Page::Settings {
            return div()
                .id("settings-scroll")
                .size_full()
                .overflow_y_scrollbar()
                .child(self.settings(tx, cx))
                .into_any_element();
        }
        if self.report.rows.is_empty() {
            return self.empty(tx).into_any_element();
        }
        let v = self.compute();
        // The content box: the window less its 16 px margins.
        let total = f32::from(window.viewport_size().width) - 32.;
        let gap = px(10.);
        match self.page {
            Page::Calendar => {
                let side = (total * 0.29).clamp(310., 400.);
                let main = total - side - 10.;
                let ledger = self.ledger(&v, Some(460.), tx, cx);
                div()
                    .id("calendar-scroll")
                    .size_full()
                    .overflow_y_scrollbar()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(gap)
                            .pb(px(4.))
                            .child(self.metrics(&v))
                            .child(
                                div()
                                    .flex()
                                    .gap(gap)
                                    .items_start()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(gap)
                                            .flex_1()
                                            .min_w_0()
                                            .child(self.calendar(&v, main, tx))
                                            .child(self.bars(&v, 170., main, tx)),
                                    )
                                    .child(
                                        widgets::card(&self.pal)
                                            .w(px(side))
                                            .flex_shrink_0()
                                            .child(self.pie(&v, tx, cx))
                                            .child(widgets::rule(&self.pal))
                                            .child(self.top_entries(&v, tx)),
                                    ),
                            )
                            .child(ledger),
                    )
                    .into_any_element()
            }
            Page::Trend => {
                let side = (total * 0.36).clamp(320., 460.);
                div()
                    .id("trend-scroll")
                    .size_full()
                    .overflow_y_scrollbar()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(gap)
                            .pb(px(4.))
                            .child(self.metrics(&v))
                            .child(self.bars(&v, 300., total, tx))
                            .child(
                                div()
                                    .flex()
                                    .gap(gap)
                                    .items_start()
                                    .child(
                                        widgets::card(&self.pal)
                                            .w(px(side))
                                            .flex_shrink_0()
                                            .child(self.pie(&v, tx, cx)),
                                    )
                                    .child(
                                        widgets::card(&self.pal)
                                            .flex_1()
                                            .min_w_0()
                                            .child(self.year_table(tx)),
                                    ),
                            ),
                    )
                    .into_any_element()
            }
            Page::Ledger => div()
                .size_full()
                .flex()
                .flex_col()
                .gap(gap)
                .child(self.metrics(&v))
                .child(self.ledger(&v, None, tx, cx))
                .into_any_element(),
            _ => div()
                .size_full()
                .flex()
                .flex_col()
                .child(self.ledger(&v, None, tx, cx))
                .into_any_element(),
        }
    }
}

impl Render for Arvix {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(pending) = self.pending.first()
            && self.source_name.read(cx).value().is_empty()
            && !pending.guess.map.source.is_empty()
        {
            let source = pending.guess.map.source.clone();
            self.source_name
                .update(cx, |s, cx| s.set_value(source, window, cx));
        }
        let p = self.pal;
        let tx = Tx(cx.entity().downgrade());
        let mut root = div()
            .id("arvix")
            .key_context("Arvix")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .bg(p.bg)
            .text_color(p.ink)
            .font_family(theme::sans())
            .text_size(px(13.))
            .on_action(cx.listener(|this, _: &Find, window, cx| {
                if !this.report.rows.is_empty() {
                    this.search.update(cx, |s, cx| s.focus(window, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &OpenFiles, window, cx| {
                this.pick_files(false, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if window.focused(cx).is_none() {
                        this.focus.focus(window, cx);
                    }
                }),
            )
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                this.import(paths.paths(), cx);
            }))
            .drag_over::<ExternalPaths>(move |style, _, _, _| style.bg(p.hover_strong));
        root.text_style().font_fallbacks = Some(theme::fallbacks());
        root.text_style().font_features = Some(theme::tabular());
        let body = self.body(&tx, window, cx);
        root = root
            .child(self.title_bar(&tx, window, cx))
            .child(self.page_bar(&tx, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .px(px(16.))
                    .pt(px(2.))
                    .pb(px(4.))
                    .when_some(self.notice_bar(&tx), |d, n| d.child(n))
                    .child(div().flex_1().min_h_0().child(body)),
            )
            .child(self.status());
        if let Some(panel) = self.guess_panel(&tx, cx) {
            root = root.child(panel);
        }
        root
    }
}

impl Arvix {
    fn guess_panel(&self, tx: &Tx, _cx: &App) -> Option<gpui::AnyElement> {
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
                .child(div().w(px(88.)).child(r.time.get(..10).unwrap_or(&r.time).to_owned()))
                .child(div().w(px(40.)).child(r.raw.clone()))
                .child(div().w(px(72.)).child(format::money(r.amount)))
                .child(widgets::clip(if r.party.is_empty() { r.cat.clone() } else { r.party.clone() }).flex_1())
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
                            d.child(widgets::muted(&p, format!("后面还有 {more} 份需要确认"), 12.5))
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
