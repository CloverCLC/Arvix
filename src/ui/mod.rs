//! Arvix main window: app state, actions and page layout.

mod charts;
mod chrome;
mod format;
mod import;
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
    Styled, Subscription, UniformListScrollHandle, WeakEntity, Window, actions, div,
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
    Language(crate::lang::Lang),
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
    guess: crate::ledger::guess::Guess,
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
        crate::lang::set(crate::lang::Lang::System);
        let (store, notice) = match Store::open() {
            Ok(s) => (Some(s), None),
            Err(e) => (
                None,
                Some(Notice {
                    text: crate::lang::fill(
                        crate::lang::tr(
                            "无法打开本机数据目录，导入的数据不会被保存：{}",
                            "無法開啟本機資料目錄，匯入的資料不會被儲存：{}",
                            "Cannot open the local data folder. Imports will not be saved: {}",
                        ),
                        &[&crate::lang::show_error(&format!("{e:#}"))],
                    ),
                    error: true,
                }),
            ),
        };
        let appearance = store
            .as_ref()
            .and_then(Store::theme)
            .map_or(Appearance::System, |s| Appearance::parse(&s));
        if let Some(store) = &store {
            crate::lang::set(store.lang());
        }
        let search = cx.new(|cx| {
            InputState::new(window, cx).placeholder(crate::lang::tr(
                "搜索对方、商品或分类",
                "搜尋對方、商品或分類",
                "Search party, item or category",
            ))
        });
        let source_name = cx.new(|cx| {
            InputState::new(window, cx).placeholder(crate::lang::tr(
                "来源名称，例如招商银行",
                "來源名稱，例如招商銀行",
                "Source name, for example China Merchants Bank",
            ))
        });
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
        self.search.update(cx, |s, cx| s.set_value("", window, cx));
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

    /// Moves the saved data to `to`.
    fn relocate(&mut self, to: &std::path::Path) {
        let Some(store) = &mut self.store else { return };
        self.notice = Some(match store.relocate(to) {
            Ok(()) => Notice {
                text: crate::lang::fill(
                    crate::lang::tr(
                        "数据已移到 {}，之后都保存在这里",
                        "資料已移到 {}，之後都保存在這裡",
                        "Data moved to {}. Future imports will be saved there.",
                    ),
                    &[&store.root.display().to_string()],
                ),
                error: false,
            },
            Err(e) => Notice {
                text: crate::lang::fill(
                    crate::lang::tr(
                        "更改保存位置失败：{}",
                        "變更儲存位置失敗：{}",
                        "Could not change the data folder: {}",
                    ),
                    &[&crate::lang::show_error(&format!("{e:#}"))],
                ),
                error: true,
            },
        });
        self.reload(false);
    }

    /// Asks for a folder to keep the saved data in.
    fn pick_data_dir(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dialog = rfd::AsyncFileDialog::new()
            .set_parent(window)
            .set_title(crate::lang::tr(
                "选择数据保存位置",
                "選擇資料儲存位置",
                "Choose where to save data",
            ));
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
                    self.picker_year
                        .set(self.month[..4].parse().unwrap_or(2000));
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
                            text: crate::lang::fill(
                                crate::lang::tr("已移除 {}", "已移除 {}", "Removed {}"),
                                &[&name.unwrap_or_default()],
                            ),
                            error: false,
                        },
                        Err(e) => Notice {
                            text: crate::lang::fill(
                                crate::lang::tr(
                                    "移除失败：{}",
                                    "移除失敗：{}",
                                    "Could not remove: {}",
                                ),
                                &[&crate::lang::show_error(&format!("{e:#}"))],
                            ),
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
                            text: crate::lang::tr(
                                "已清空所有导入数据，原始账单文件不受影响",
                                "已清空所有匯入資料，原始帳單檔案不受影響",
                                "Cleared imported data. Original statement files were not changed.",
                            )
                            .into(),
                            error: false,
                        },
                        Err(e) => Notice {
                            text: crate::lang::fill(
                                crate::lang::tr(
                                    "清空失败：{}",
                                    "清空失敗：{}",
                                    "Could not clear: {}",
                                ),
                                &[&crate::lang::show_error(&format!("{e:#}"))],
                            ),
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
            Act::Language(lang) => {
                crate::lang::set(lang);
                if let Some(store) = &self.store {
                    store.save_lang(lang);
                }
                self.search.update(cx, |s, cx| {
                    s.set_placeholder(
                        crate::lang::tr(
                            "搜索对方、商品或分类",
                            "搜尋對方、商品或分類",
                            "Search party, item or category",
                        ),
                        window,
                        cx,
                    )
                });
                self.source_name.update(cx, |s, cx| {
                    s.set_placeholder(
                        crate::lang::tr(
                            "来源名称，例如招商银行",
                            "來源名稱，例如招商銀行",
                            "Source name, for example China Merchants Bank",
                        ),
                        window,
                        cx,
                    )
                });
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
            (
                NaiveDate::from_ymd_opt(y, 1, 1),
                NaiveDate::from_ymd_opt(y + 1, 1, 1),
            )
        } else if m == 12 {
            (
                NaiveDate::from_ymd_opt(y, 12, 1),
                NaiveDate::from_ymd_opt(y + 1, 1, 1),
            )
        } else {
            (
                NaiveDate::from_ymd_opt(y, m, 1),
                NaiveDate::from_ymd_opt(y, m + 1, 1),
            )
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
        if self.yearly {
            &self.month[..4]
        } else {
            &self.month
        }
    }

    fn scope_word(&self) -> &'static str {
        match (self.day.is_some(), self.yearly) {
            (true, _) => crate::lang::tr("当日", "當日", "This day"),
            (false, true) => crate::lang::tr("本年", "本年", "This year"),
            (false, false) => crate::lang::tr("本月", "本月", "This month"),
        }
    }

    /// The selected day, year or month, for panel headings.
    fn scope_label(&self) -> String {
        match (&self.day, self.yearly) {
            (Some(d), _) => d.clone(),
            (None, true) => crate::lang::year_text(&self.month[..4]),
            (None, false) => crate::lang::year_month_text(&self.month),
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
