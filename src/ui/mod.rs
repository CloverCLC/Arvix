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

use format::{Sum, group, party_name};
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SettingsSection {
    Appearance,
    Display,
    Data,
    Updates,
    Notes,
    Shortcuts,
    About,
}

impl SettingsSection {
    const ALL: [Self; 7] = [
        Self::Appearance,
        Self::Display,
        Self::Data,
        Self::Updates,
        Self::Notes,
        Self::Shortcuts,
        Self::About,
    ];

    fn id(self) -> &'static str {
        match self {
            Self::Appearance => "settings-appearance",
            Self::Display => "settings-display",
            Self::Data => "settings-data",
            Self::Updates => "settings-updates",
            Self::Notes => "settings-notes",
            Self::Shortcuts => "settings-shortcuts",
            Self::About => "settings-about",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Appearance => crate::lang::tr("外观", "外觀", "Appearance"),
            Self::Display => crate::lang::tr("显示", "顯示", "Display"),
            Self::Data => crate::lang::tr("数据", "資料", "Data"),
            Self::Updates => crate::lang::tr("更新", "更新", "Updates"),
            Self::Notes => crate::lang::tr("统计口径", "統計口徑", "Counting"),
            Self::Shortcuts => crate::lang::tr("快捷键", "快捷鍵", "Shortcuts"),
            Self::About => crate::lang::tr("关于", "關於", "About"),
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Appearance => "icons/palette.svg",
            Self::Display => "icons/eye.svg",
            Self::Data => "icons/hard-drive.svg",
            Self::Updates => "icons/refresh-cw.svg",
            Self::Notes => "icons/calculator.svg",
            Self::Shortcuts => "icons/keyboard.svg",
            Self::About => "icons/info.svg",
        }
    }
}

#[derive(Clone)]
pub(super) enum UpdateState {
    Idle,
    Checking,
    Current,
    Available(crate::update::Remote),
    Downloading(crate::update::Remote),
    Ready {
        remote: crate::update::Remote,
        setup: std::path::PathBuf,
    },
    Failed(String),
}

const KINDS: [&str; 7] = ["收入", "支出", "退款", "划转", "待核", "重复", "不计"];

#[derive(Clone, PartialEq)]
struct Pick {
    name: String,
    names: Vec<String>,
    kind: &'static str,
    by_source: bool,
    by_party: bool,
}

impl Pick {
    fn matches(&self, r: &Row) -> bool {
        if self.by_party {
            self.names.contains(&party_name(r))
        } else {
            r.kind == self.kind && self.names.contains(&group(r, self.by_source))
        }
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
    Pinned(bool),
    Font(u8),
    DefaultYearly(bool),
    DefaultHeat(&'static str),
    ExcludeXfer(bool),
    AutoUpdates(bool),
    Select(Option<usize>),
    EditCat(String),
    EditInclude(bool),
    RestoreFix,
    SettingsSection(SettingsSection),
    CheckUpdates,
    OpenUpdates,
    DownloadUpdate,
    InstallUpdate,
    OpenRepo,
    OpenReleases,
    OpenLicense,
    Uninstall,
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
    settings_search: Entity<InputState>,
    settings_q: String,
    settings_section: SettingsSection,
    appearance: Appearance,
    pal: Pal,
    pinned: bool,
    font: u8,
    auto_updates: bool,
    exclude_xfer: bool,
    /// Index of the ledger row being corrected, if any.
    selected: Option<usize>,
    update: UpdateState,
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
        let prefs = crate::store::Prefs::load();
        theme::set_font(prefs.font);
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
        let settings_search = cx.new(|cx| {
            InputState::new(window, cx).placeholder(crate::lang::tr(
                "搜索设置",
                "搜尋設定",
                "Search settings",
            ))
        });
        let subscriptions = vec![
            cx.subscribe_in(&search, window, Self::on_search),
            cx.subscribe_in(&settings_search, window, Self::on_settings_search),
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
            heat: match prefs.heat.as_str() {
                "收入" => "收入",
                "总览" => "总览",
                _ => "支出",
            },
            yearly: prefs.yearly,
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
            settings_search,
            settings_q: String::new(),
            settings_section: SettingsSection::Appearance,
            appearance,
            pal: pal(false),
            pinned: prefs.pinned,
            font: prefs.font,
            auto_updates: prefs.updates,
            exclude_xfer: prefs.exclude_xfer,
            selected: None,
            update: UpdateState::Idle,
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
        if app.pinned {
            chrome::keep_on_top(window, true);
        }
        app.reload(true);
        if !initial.is_empty() {
            app.import(&initial, cx);
        }
        if app.auto_updates {
            app.check_updates(false, cx);
        }
        app
    }

    fn apply_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dark = self.appearance.is_dark(window);
        self.pal = pal(dark);
        theme::set_font(self.font);
        theme::apply(dark, window, cx);
        cx.notify();
    }

    fn on_settings_search(
        &mut self,
        state: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(event, InputEvent::Change) {
            return;
        }
        self.settings_q = state.read(cx).value().to_string();
        cx.notify();
    }

    fn check_updates(&mut self, manual: bool, cx: &mut Context<Self>) {
        if matches!(
            self.update,
            UpdateState::Checking | UpdateState::Downloading(_)
        ) {
            return;
        }
        self.update = UpdateState::Checking;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async { crate::update::check() })
                .await;
            this.update(cx, |this, cx| {
                this.update = match result {
                    Ok(remote)
                        if crate::update::is_newer(&remote.version, crate::update::current()) =>
                    {
                        if manual {
                            this.notice = Some(Notice {
                                text: crate::lang::fill(
                                    crate::lang::tr(
                                        "发现新版本 v{}",
                                        "發現新版本 v{}",
                                        "Version {} is available",
                                    ),
                                    &[&remote.version],
                                ),
                                error: false,
                            });
                        }
                        if crate::store::installed() && remote.setup.is_some() {
                            let remote_dl = remote.clone();
                            this.update = UpdateState::Downloading(remote);
                            cx.notify();
                            cx.spawn(async move |this, cx| {
                                let result = cx
                                    .background_executor()
                                    .spawn({
                                        let remote_dl = remote_dl.clone();
                                        async move { crate::update::download_setup(&remote_dl) }
                                    })
                                    .await;
                                this.update(cx, |this, cx| {
                                    this.update = match result {
                                        Ok(setup) => UpdateState::Ready {
                                            remote: remote_dl,
                                            setup,
                                        },
                                        Err(err) => UpdateState::Failed(err),
                                    };
                                    cx.notify();
                                })
                                .ok();
                            })
                            .detach();
                            return;
                        }
                        UpdateState::Available(remote)
                    }
                    Ok(_) => {
                        if manual {
                            this.notice = Some(Notice {
                                text: crate::lang::fill(
                                    crate::lang::tr(
                                        "已是最新版本 v{}",
                                        "已是最新版本 v{}",
                                        "Arvix {} is up to date",
                                    ),
                                    &[crate::update::current()],
                                )
                                .into(),
                                error: false,
                            });
                        }
                        UpdateState::Current
                    }
                    Err(err) => {
                        if manual {
                            this.notice = Some(Notice {
                                text: crate::lang::fill(
                                    crate::lang::tr(
                                        "检查更新失败：{}",
                                        "檢查更新失敗：{}",
                                        "Could not check for updates: {}",
                                    ),
                                    &[&crate::lang::show_error(&err)],
                                ),
                                error: true,
                            });
                        }
                        UpdateState::Failed(err)
                    }
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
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
        if let Some(store) = &self.store {
            ledger::apply_fixes(&mut self.report.rows, &store.fixes());
        }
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
        if self.selected.is_some_and(|i| i >= self.report.rows.len()) {
            self.selected = None;
        }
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
                self.monthly = page == Page::Trend;
                self.confirm_clear = false;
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
                self.selected = None;
                if self.page == Page::Trend && self.pick.is_some() {
                    self.page = Page::Ledger;
                    self.monthly = false;
                }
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
                self.settings_search.update(cx, |s, cx| {
                    s.set_placeholder(
                        crate::lang::tr("搜索设置", "搜尋設定", "Search settings"),
                        window,
                        cx,
                    )
                });
            }
            Act::Pin => {
                self.pinned = !self.pinned;
                chrome::keep_on_top(window, self.pinned);
                crate::store::save_prefs(|prefs| prefs.pinned = self.pinned);
            }
            Act::Pinned(on) => {
                self.pinned = on;
                chrome::keep_on_top(window, self.pinned);
                crate::store::save_prefs(|prefs| prefs.pinned = on);
            }
            Act::Font(size) => {
                self.font = size.clamp(12, 16);
                crate::store::save_prefs(|prefs| prefs.font = self.font);
                self.apply_theme(window, cx);
            }
            Act::DefaultYearly(yearly) => {
                self.yearly = yearly;
                self.day = None;
                crate::store::save_prefs(|prefs| prefs.yearly = yearly);
            }
            Act::DefaultHeat(heat) => {
                self.heat = heat;
                crate::store::save_prefs(|prefs| prefs.heat = heat.to_owned());
            }
            Act::ExcludeXfer(on) => {
                self.exclude_xfer = on;
                crate::store::save_prefs(|prefs| prefs.exclude_xfer = on);
            }
            Act::Select(i) => self.selected = i,
            Act::EditCat(cat) => self.save_edit(Some(cat), None),
            Act::EditInclude(on) => self.save_edit(None, Some(on)),
            Act::RestoreFix => self.restore_edit(),
            Act::AutoUpdates(on) => {
                self.auto_updates = on;
                crate::store::save_prefs(|prefs| prefs.updates = on);
            }
            Act::SettingsSection(section) => {
                self.settings_section = section;
                self.settings_q.clear();
                self.settings_search
                    .update(cx, |s, cx| s.set_value("", window, cx));
            }
            Act::CheckUpdates => self.check_updates(true, cx),
            Act::OpenUpdates => {
                self.page = Page::Settings;
                self.settings_section = SettingsSection::Updates;
                self.settings_q.clear();
                self.settings_search
                    .update(cx, |s, cx| s.set_value("", window, cx));
            }
            Act::DownloadUpdate => {
                if let UpdateState::Available(remote) = &self.update {
                    cx.open_url(remote.download_url(crate::store::installed()));
                }
            }
            Act::InstallUpdate => {
                if let UpdateState::Ready { setup, .. } = &self.update {
                    match crate::update::launch_setup(setup) {
                        Ok(()) => cx.quit(),
                        Err(err) => {
                            self.notice = Some(Notice {
                                text: crate::lang::show_error(&err),
                                error: true,
                            });
                        }
                    }
                }
            }
            Act::OpenRepo => cx.open_url(crate::update::REPO),
            Act::OpenReleases => cx.open_url(crate::update::RELEASES),
            Act::OpenLicense => cx.open_url("https://github.com/CloverCLC/Arvix/blob/main/LICENSE"),
            Act::Uninstall => match crate::update::launch_uninstaller() {
                Ok(()) => cx.quit(),
                Err(err) => {
                    self.notice = Some(Notice {
                        text: crate::lang::show_error(&err),
                        error: true,
                    });
                }
            },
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

    /// Rows that feed metrics, heatmap, bars, composition and merchant totals.
    fn analysis_ok(&self, r: &Row) -> bool {
        self.src_ok(r)
            && format::in_scope(r, self.exclude_xfer)
            && self.pick.as_ref().is_none_or(|p| p.matches(r))
    }

    fn save_edit(&mut self, cat: Option<String>, include: Option<bool>) {
        let Some(i) = self.selected else { return };
        let Some(row) = self.report.rows.get(i) else {
            return;
        };
        let Some((src, key)) = row.edit_id() else {
            self.notice = Some(Notice {
                text: crate::lang::tr(
                    "这笔流水没有稳定键，不能保存修正",
                    "這筆流水沒有穩定鍵，不能儲存修正",
                    "This row has no stable key, so the correction cannot be saved",
                )
                .into(),
                error: true,
            });
            return;
        };
        let src = src.to_owned();
        let key = key.to_owned();
        let Some(store) = &self.store else { return };
        let mut fix = store
            .fixes()
            .get(&(src.clone(), key.clone()))
            .cloned()
            .unwrap_or_default();
        if let Some(cat) = cat {
            fix.cat = Some(cat);
        }
        if let Some(include) = include {
            fix.include = Some(include);
        }
        self.notice = Some(match store.save_fix(&src, &key, fix) {
            Ok(()) => Notice {
                text: crate::lang::tr(
                    "修正已保存，重新打开后仍会沿用",
                    "修正已儲存，重新開啟後仍會沿用",
                    "Correction saved. It will still apply after reload.",
                )
                .into(),
                error: false,
            },
            Err(e) => Notice {
                text: crate::lang::fill(
                    crate::lang::tr(
                        "保存修正失败：{}",
                        "儲存修正失敗：{}",
                        "Could not save the correction: {}",
                    ),
                    &[&crate::lang::show_error(&format!("{e:#}"))],
                ),
                error: true,
            },
        });
        self.reload(false);
    }

    fn restore_edit(&mut self) {
        let Some(i) = self.selected else { return };
        let Some(row) = self.report.rows.get(i) else {
            return;
        };
        let Some((src, key)) = row.edit_id() else {
            return;
        };
        let src = src.to_owned();
        let key = key.to_owned();
        let Some(store) = &self.store else { return };
        let _ = store.save_fix(&src, &key, ledger::Fix::default());
        self.reload(false);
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
            if !r.time.starts_with(period) || !self.analysis_ok(r) {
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

    fn period_sum(&self, period: &str) -> Sum {
        let mut sum = Sum::default();
        for r in &self.report.rows {
            if r.time.starts_with(period) && self.analysis_ok(r) {
                sum.add(r);
            }
        }
        sum
    }

    fn pending_totals(&self) -> (i64, i64, i64) {
        let mut pending = 0;
        let mut xfer = 0;
        let mut dup = 0;
        for r in &self.report.rows {
            if !self.src_ok(r) {
                continue;
            }
            match r.kind {
                "待核" => pending += r.amount,
                "划转" => xfer += r.amount,
                "重复" => dup += r.amount,
                _ => {}
            }
        }
        (pending, xfer, dup)
    }

    /// Short leftover note for calendar, trends and the transaction list.
    fn scope_hint(&self, v: &View) -> Option<gpui::AnyElement> {
        let p = self.pal;
        let mut parts: Vec<String> = vec![];
        if v.sum.pending > 0 || v.sum.xfer > 0 || v.sum.dup > 0 {
            parts.push(
                crate::lang::tr(
                    "待核、划转和银行配对未计入合计，金额见待核对与底部状态栏",
                    "待核、劃轉和銀行配對未計入合計，金額見待核對與底部狀態列",
                    "Unmatched, transfers and bank matches are left out. Amounts are on Unmatched and the status bar.",
                )
                .into(),
            );
        }
        if self.exclude_xfer {
            parts.push(
                crate::lang::tr(
                    "已排除转账红包",
                    "已排除轉帳紅包",
                    "Transfers and red packets excluded",
                )
                .into(),
            );
        }
        if let Some(pick) = &self.pick {
            parts.push(crate::lang::fill(
                crate::lang::tr("当前筛选：{}", "目前篩選：{}", "Filtered: {}"),
                &[&crate::lang::group_label(
                    &pick.name,
                    pick.by_source && !pick.by_party,
                )],
            ));
        }
        if parts.is_empty() {
            None
        } else {
            Some(widgets::muted(&p, parts.join("  ·  "), 12.5).into_any_element())
        }
    }

    /// Detailed leftover amounts for the unmatched page.
    fn pending_notes(&self) -> impl gpui::IntoElement {
        let p = self.pal;
        let (pending, xfer, dup) = self.pending_totals();
        let mut parts = vec![crate::lang::fill(
            crate::lang::tr(
                "未计入：待核 {} 元 · 划转 {} 元 · 银行配对 {} 元",
                "未計入：待核 {} 元 · 劃轉 {} 元 · 銀行配對 {} 元",
                "Left out: unmatched {} · transfers {} · bank matches {}",
            ),
            &[
                &format::money(pending),
                &format::money(xfer),
                &format::money(dup),
            ],
        )];
        if self.exclude_xfer {
            parts.push(
                crate::lang::tr(
                    "已排除转账红包",
                    "已排除轉帳紅包",
                    "Transfers and red packets excluded",
                )
                .into(),
            );
        }
        widgets::muted(&p, parts.join("  ·  "), 12.5)
    }

    /// The page under the page bar.
    fn body(&mut self, tx: &Tx, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.page == Page::Settings {
            return self.settings(tx, window, cx).into_any_element();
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
                            .when_some(self.scope_hint(&v), |d, n| d.child(n))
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
            Page::Trend => div()
                .id("trend-scroll")
                .size_full()
                .overflow_y_scrollbar()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(gap)
                        .pb(px(4.))
                        .child(self.period_compare())
                        .when_some(self.scope_hint(&v), |d, n| d.child(n))
                        .child(self.bars(&v, 300., total, tx))
                        .child(widgets::card(&self.pal).child(self.year_table(tx))),
                )
                .into_any_element(),
            Page::Ledger => div()
                .size_full()
                .flex()
                .flex_col()
                .gap(gap)
                .when_some(self.scope_hint(&v), |d, n| d.child(n))
                .child(self.ledger(&v, None, tx, cx))
                .into_any_element(),
            _ => div()
                .size_full()
                .flex()
                .flex_col()
                .gap(gap)
                .child(self.pending_notes())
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
            .text_size(px(theme::font()))
            .on_action(cx.listener(|this, _: &Find, window, cx| {
                if this.page == Page::Settings {
                    this.settings_search.update(cx, |s, cx| s.focus(window, cx));
                } else if !this.report.rows.is_empty() {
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
            .child(self.status(&tx));
        if let Some(panel) = self.guess_panel(&tx, cx) {
            root = root.child(panel);
        }
        root
    }
}
