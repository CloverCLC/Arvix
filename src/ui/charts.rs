//! Dashboard panels: metric cards, calendar heatmap, bar chart, donut chart and tables.

use chrono::{Datelike, NaiveDate};
use gpui::{
    AnyElement, Bounds, Context, Div, FontWeight, Hsla, InteractiveElement, IntoElement,
    MouseMoveEvent, ParentElement, PathBuilder, Pixels, Point, StatefulInteractiveElement, Styled,
    canvas, div, fill, point, prelude::FluentBuilder, px, relative, size, transparent_black, white,
};
use std::{collections::HashMap, f32::consts::TAU};

use super::format::{
    Sum, delta, expense_money, expense_short, group, kind_money, money, party_name, prev_period,
    short, signed_money, src_short, tip as sum_tip,
};
use super::theme::{SERIES, display, hex};
use super::widgets::{clip, link, muted, seg, swatch, tip, title};
use super::{Act, Arvix, Page, Pick, Tx, View};

const DONUT_R: f32 = 68.;
const DONUT_W: f32 = 18.;

/// A filled sparkline of `vals`, with a dot on the `sel`ected point.
fn spark(vals: Vec<f32>, sel: Option<usize>, tint: Hsla, dark: bool) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let n = vals.len();
            if n < 2 {
                return;
            }
            let lo = vals.iter().copied().fold(0., f32::min);
            let hi = vals.iter().copied().fold(0., f32::max);
            let span = if hi > lo { hi - lo } else { 1. };
            let bottom = b.origin.y + b.size.height;
            let pts: Vec<Point<Pixels>> = vals
                .iter()
                .enumerate()
                .map(|(j, v)| {
                    point(
                        b.origin.x + b.size.width * (j as f32 / (n - 1) as f32),
                        bottom - b.size.height * ((v - lo) / span),
                    )
                })
                .collect();
            let mut area = PathBuilder::fill();
            area.move_to(point(pts[0].x, bottom));
            for pt in &pts {
                area.line_to(*pt);
            }
            area.line_to(point(pts[n - 1].x, bottom));
            area.close();
            if let Ok(path) = area.build() {
                window.paint_path(path, tint.opacity(if dark { 0.12 } else { 0.08 }));
            }
            let mut line = PathBuilder::stroke(px(1.5));
            line.move_to(pts[0]);
            for pt in &pts[1..] {
                line.line_to(*pt);
            }
            if let Ok(path) = line.build() {
                window.paint_path(path, tint);
            }
            if let Some(j) = sel {
                window.paint_quad(
                    fill(Bounds::centered_at(pts[j], size(px(7.), px(7.))), tint)
                        .corner_radii(px(3.5)),
                );
            }
        },
    )
    .size_full()
}

/// The slice of a donut centred in `b` under `pos`, if any.
fn slice_at(b: Bounds<Pixels>, pos: Point<Pixels>, fracs: &[f32]) -> Option<usize> {
    let c = b.center();
    let (dx, dy) = (f32::from(pos.x - c.x), f32::from(pos.y - c.y));
    if ((dx * dx + dy * dy).sqrt() - DONUT_R).abs() > DONUT_W / 2. + 3. {
        return None;
    }
    let rel = (dy.atan2(dx) + TAU / 4.).rem_euclid(TAU);
    let mut acc = 0.;
    fracs.iter().position(|f| {
        acc += f * TAU;
        rel <= acc
    })
}

fn donut(fracs: Vec<f32>, hovered: Option<usize>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, window, _| {
            let c = b.center();
            let gap = if fracs.len() > 1 { 0.025 } else { 0. };
            let mut angle = -TAU / 4.;
            for (i, f) in fracs.iter().enumerate() {
                let sweep = f * TAU;
                let (a0, a1) = (
                    angle + gap / 2.,
                    angle + (sweep - gap / 2.).max(gap / 2. + 0.002),
                );
                angle += sweep;
                let steps = ((a1 - a0) / 0.03).ceil().max(2.) as usize;
                let width = if hovered == Some(i) {
                    DONUT_W + 5.
                } else {
                    DONUT_W
                };
                let mut path = PathBuilder::stroke(px(width));
                for k in 0..=steps {
                    let a = a0 + (a1 - a0) * k as f32 / steps as f32;
                    let pt = point(c.x + px(a.cos() * DONUT_R), c.y + px(a.sin() * DONUT_R));
                    if k == 0 {
                        path.move_to(pt);
                    } else {
                        path.line_to(pt);
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, hex(SERIES[i % SERIES.len()]));
                }
            }
        },
    )
    .size_full()
}

impl Arvix {
    pub(super) fn metrics(&self, v: &View) -> impl IntoElement {
        let p = self.pal;
        let names = ["支出", "收入", "退款", "净额", "流水"];
        let tints = [p.expense, p.income, p.refund, p.purple, p.blue];
        let mut series: Vec<(String, Sum)> = vec![];
        for (k, s) in v
            .days
            .iter()
            .filter(|(k, _)| *k >= self.start && *k <= self.end)
        {
            // A year of days is too dense for a sparkline; it shows months.
            let key = if self.yearly { &k[..7] } else { k.as_str() };
            match series.last_mut() {
                Some((last, sum)) if last == key => sum.merge(s),
                _ => series.push((key.to_owned(), *s)),
            }
        }
        let sel = self.day.as_ref().and_then(|d| {
            let d = if self.yearly { &d[..7] } else { d.as_str() };
            series.iter().position(|(k, _)| k == d)
        });
        div()
            .h(px(132.))
            .flex_shrink_0()
            .flex()
            .bg(p.panel)
            .border_1()
            .border_color(p.line)
            .rounded(px(9.))
            .overflow_hidden()
            .children(names.iter().enumerate().map(|(i, name)| {
                let tint = tints[i];
                let vals: Vec<f32> = series
                    .iter()
                    .map(|(_, s)| {
                        if i == 4 {
                            s.n as f32
                        } else {
                            s.get(name) as f32
                        }
                    })
                    .collect();
                let value = if i == 4 {
                    v.view.len().to_string()
                } else {
                    kind_money(name, v.sum.get(name))
                };
                div()
                    .id(("metric", i))
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .tooltip(tip(crate::lang::fill(
                        crate::lang::tr("{} 每{}{}走势", "{} 每{}{}走勢", "{} {} {} trend"),
                        &[
                            self.period(),
                            if self.yearly {
                                crate::lang::tr("月", "月", "monthly")
                            } else {
                                crate::lang::tr("日", "日", "daily")
                            },
                            crate::lang::metric_label(name),
                        ],
                    )))
                    .when(i > 0, |d| {
                        d.child(
                            div()
                                .absolute()
                                .left_0()
                                .top(px(14.))
                                .bottom(px(14.))
                                .w(px(1.))
                                .bg(p.line),
                        )
                    })
                    .child(
                        div()
                            .absolute()
                            .left(px(10.))
                            .right(px(10.))
                            .bottom(px(10.))
                            .h(px(46.))
                            .child(spark(vals, sel, tint, p.dark)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(14.))
                            .left(px(16.))
                            .right(px(14.))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(div().size(px(6.)).rounded_full().bg(tint))
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_size(px(13.))
                                            .text_color(p.muted)
                                            .child(crate::lang::scope_metric(
                                                self.scope_word(),
                                                name,
                                            )),
                                    )
                                    .child(div().flex_1().h(px(1.)).bg(tint.opacity(0.3))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_end()
                                    .gap(px(5.))
                                    .child(
                                        div()
                                            .text_size(px(30.))
                                            .line_height(px(42.))
                                            .font_family(display())
                                            .font_weight(FontWeight::LIGHT)
                                            .text_color(p.ink)
                                            .whitespace_nowrap()
                                            .child(value),
                                    )
                                    .child(
                                        div()
                                            .pb(px(7.))
                                            .text_size(px(12.))
                                            .text_color(p.muted)
                                            .child(if i == 4 {
                                                crate::lang::tr("条", "條", "rows")
                                            } else {
                                                crate::lang::tr("元", "元", "CNY")
                                            }),
                                    ),
                            ),
                    )
            }))
    }

    /// The month's days as a calendar, or the year's as a GitHub-style grid of
    /// weeks. `width` is the card's width.
    fn overview(&self) -> bool {
        self.heat == "总览"
    }

    /// Pie and merchants stay on expenses or income. Overview only colors the calendar.
    fn analysis_heat(&self) -> &'static str {
        if self.heat == "收入" {
            "收入"
        } else {
            "支出"
        }
    }

    fn heat_amount(&self, s: &Sum) -> i64 {
        if self.overview() {
            s.net()
        } else {
            s.get(self.heat)
        }
    }

    fn heat_colors(&self, val: i64) -> [Hsla; 6] {
        let income = if self.overview() {
            val > 0
        } else {
            self.heat == "收入"
        };
        self.pal.heat[usize::from(income)]
    }

    pub(super) fn calendar(&self, v: &View, width: f32, tx: &Tx) -> impl IntoElement {
        let p = self.pal;
        let overview = self.overview();
        let mut vals: Vec<i64> = v
            .days
            .iter()
            .map(|(_, s)| {
                let val = self.heat_amount(s);
                if overview { val.abs() } else { val }
            })
            .filter(|x| *x > 0)
            .collect();
        vals.sort_unstable();
        let body = if self.yearly {
            self.year_grid(v, &vals, width, tx)
        } else {
            self.month_grid(v, &vals, tx)
        };
        let heat_tx = tx.clone();
        let heat_index = match self.heat {
            "收入" => 1,
            "总览" => 2,
            _ => 0,
        };
        let mut legend = div().flex().items_center().gap(px(4.)).child(
            muted(
                &p,
                if self.yearly {
                    crate::lang::tr(
                        "点击日期查看当天收支，再点一次返回全年",
                        "點擊日期查看當天收支，再點一次返回全年",
                        "Click a day to see that day. Click again to return to the year.",
                    )
                } else {
                    crate::lang::tr(
                        "点击日期查看当天收支，再点一次返回整月",
                        "點擊日期查看當天收支，再點一次返回整月",
                        "Click a day to see that day. Click again to return to the month.",
                    )
                },
                12.5,
            )
            .flex_1(),
        );
        if overview {
            legend = legend
                .child(muted(&p, crate::lang::tr("负", "負", "Negative"), 12.))
                .children(p.heat[0][1..].iter().map(|c| swatch(*c)))
                .child(muted(&p, crate::lang::tr("正", "正", "Positive"), 12.))
                .children(p.heat[1][1..].iter().map(|c| swatch(*c)));
        } else {
            let palette = self.heat_colors(1);
            legend = legend
                .child(muted(
                    &p,
                    if crate::lang::is_en() {
                        format!("Low {}", crate::lang::kind_label(self.heat).to_lowercase())
                    } else {
                        format!("{}少", crate::lang::kind_label(self.heat))
                    },
                    12.,
                ))
                .children(palette[1..].iter().map(|c| swatch(*c)))
                .child(muted(&p, crate::lang::tr("多", "多", "High"), 12.));
        }
        super::widgets::card(&p)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(title(
                        &p,
                        crate::lang::tr("收支热力图", "收支熱力圖", "Cash heatmap"),
                    ))
                    .child(muted(&p, self.scope_label(), 13.))
                    .child(div().flex_1())
                    .child(seg(
                        "heat",
                        &p,
                        &[
                            crate::lang::kind_label("支出"),
                            crate::lang::kind_label("收入"),
                            crate::lang::tr("总览", "總覽", "Overview"),
                        ],
                        heat_index,
                        move |i, window, cx| {
                            heat_tx.send(Act::Heat(["支出", "收入", "总览"][i]), window, cx)
                        },
                    )),
            )
            .child(body)
            .child(legend)
    }

    fn day_level(vals: &[i64], val: i64) -> usize {
        if val > 0 {
            (5 * vals.partition_point(|x| *x <= val)).div_ceil(vals.len())
        } else {
            0
        }
    }

    fn month_grid(&self, v: &View, vals: &[i64], tx: &Tx) -> Div {
        let p = self.pal;
        let first = NaiveDate::parse_from_str(&v.days[0].0, "%Y-%m-%d").unwrap();
        let offset = first.weekday().num_days_from_monday() as usize;
        let rows = (offset + v.days.len()).div_ceil(7);
        let mut grid = div().flex().flex_col().gap(px(5.));
        for row in 0..rows {
            let mut week = div().flex().gap(px(5.));
            for col in 0..7 {
                let pos = row * 7 + col;
                let cell: AnyElement = match pos.checked_sub(offset).filter(|i| *i < v.days.len()) {
                    None => div().flex_1().h(px(56.)).into_any_element(),
                    Some(i) => {
                        let (key, s) = &v.days[i];
                        let disabled = *key < self.start || *key > self.end;
                        let val = self.heat_amount(s);
                        let level =
                            Self::day_level(vals, if self.overview() { val.abs() } else { val });
                        let palette = self.heat_colors(val);
                        let color = if disabled {
                            p.muted.opacity(0.55)
                        } else if level >= 4 {
                            white()
                        } else {
                            p.ink
                        };
                        let selected = self.day.as_deref() == Some(key.as_str());
                        let accent = p.accent.opacity(0.7);
                        div()
                            .id(("day", i))
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .h(px(56.))
                            .rounded(px(6.))
                            .bg(if disabled { p.track } else { palette[level] })
                            .border_2()
                            .border_color(if selected { p.ink } else { transparent_black() })
                            .text_color(color)
                            .child(
                                div()
                                    .absolute()
                                    .top(px(2.))
                                    .left(px(6.))
                                    .text_size(px(13.))
                                    .child(key[8..].trim_start_matches('0').to_owned()),
                            )
                            .when(if self.overview() { val != 0 } else { val > 0 }, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .bottom(px(2.))
                                        .right(px(6.))
                                        .text_size(px(14.))
                                        .whitespace_nowrap()
                                        .child(if self.overview() {
                                            short(val)
                                        } else if self.heat == "支出" {
                                            expense_short(val)
                                        } else {
                                            short(val)
                                        }),
                                )
                            })
                            .tooltip(tip(if disabled {
                                format!(
                                    "{key}\n{}",
                                    crate::lang::tr(
                                        "超出已导入的日期范围",
                                        "超出已匯入的日期範圍",
                                        "Outside the imported date range",
                                    )
                                )
                            } else {
                                sum_tip(key, s)
                            }))
                            .when(!disabled, |d| {
                                d.cursor_pointer()
                                    .when(!selected, |d| d.hover(move |s| s.border_color(accent)))
                                    .on_click(tx.click(Act::Day(key.clone())))
                            })
                            .into_any_element()
                    }
                };
                week = week.child(cell);
            }
            grid = grid.child(week);
        }
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().flex().gap(px(5.)).children((0..7).map(|d| {
                div()
                    .flex_1()
                    .flex()
                    .justify_center()
                    .text_size(px(12.5))
                    .text_color(p.muted)
                    .child(crate::lang::weekday(d))
            })))
            .child(grid)
    }

    /// `v.days` as a year of week columns, sized to fit `width`.
    fn year_grid(&self, v: &View, vals: &[i64], width: f32, tx: &Tx) -> Div {
        let p = self.pal;
        let jan1 = NaiveDate::parse_from_str(&v.days[0].0, "%Y-%m-%d").unwrap();
        let year = jan1.year();
        let days = v.days.len();
        let offset = jan1.weekday().num_days_from_monday() as usize;
        let weeks = (offset + days).div_ceil(7);
        let gap = 3.;
        let label_w = if crate::lang::is_en() { 28. } else { 24. };
        let cell = ((width - 28. - label_w) / weeks as f32 - gap)
            .floor()
            .clamp(8., 22.);
        let step = cell + gap;
        let accent = p.accent.opacity(0.7);
        let mut columns = Vec::with_capacity(weeks);
        for w in 0..weeks {
            let mut column = div().flex().flex_col().gap(px(gap));
            for d in 0..7 {
                let Some(i) = (w * 7 + d).checked_sub(offset).filter(|i| *i < days) else {
                    column = column.child(div().size(px(cell)));
                    continue;
                };
                let (key, s) = &v.days[i];
                let disabled = *key < self.start || *key > self.end;
                let val = self.heat_amount(s);
                let level = Self::day_level(vals, if self.overview() { val.abs() } else { val });
                let palette = self.heat_colors(val);
                let selected = self.day.as_deref() == Some(key.as_str());
                column = column.child(
                    div()
                        .id(("year-day", i))
                        .size(px(cell))
                        .rounded(px(3.))
                        .bg(if disabled { p.track } else { palette[level] })
                        .when(selected, |d| d.border_2().border_color(p.ink))
                        .tooltip(tip(if disabled {
                            format!(
                                "{key}\n{}",
                                crate::lang::tr(
                                    "超出已导入的日期范围",
                                    "超出已匯入的日期範圍",
                                    "Outside the imported date range",
                                )
                            )
                        } else {
                            sum_tip(key, s)
                        }))
                        .when(!disabled, |d| {
                            d.cursor_pointer()
                                .hover(move |s| s.border_1().border_color(accent))
                                .on_click(tx.click(Act::Day(key.clone())))
                        }),
                );
            }
            columns.push(column);
        }
        let months = (1..=12).map(|m| {
            let first = NaiveDate::from_ymd_opt(year, m, 1).unwrap();
            let col = (offset + first.ordinal0() as usize) / 7;
            div()
                .absolute()
                .top_0()
                .left(px(label_w + col as f32 * step))
                .text_size(px(12.))
                .text_color(p.muted)
                .whitespace_nowrap()
                .child(crate::lang::month_text(m))
        });
        let weekdays = (0..7).map(|d| {
            div()
                .h(px(cell))
                .flex()
                .items_center()
                .text_size(px(11.))
                .text_color(p.muted)
                .child(crate::lang::weekday_short(d))
        });
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(div().relative().h(px(17.)).children(months))
            .child(
                div()
                    .flex()
                    .gap(px(gap))
                    .child(
                        div()
                            .w(px(label_w - gap))
                            .flex()
                            .flex_col()
                            .gap(px(gap))
                            .children(weekdays),
                    )
                    .children(columns),
            )
    }

    /// Income and expense per day of the month, or per month of the year.
    /// `width` is the card's width, to decide whether every label fits.
    pub(super) fn bars(&self, v: &View, plot_h: f32, width: f32, tx: &Tx) -> impl IntoElement {
        let p = self.pal;
        let year = &self.month[..4];
        let monthly = self.monthly || self.yearly;
        let series: Vec<(String, Sum, bool, String)> = if monthly {
            let mut sums = [Sum::default(); 12];
            for r in &self.report.rows {
                if r.time.starts_with(year)
                    && self.analysis_ok(r)
                    && let Ok(m) = r.time[5..7].parse::<usize>()
                {
                    sums[m - 1].add(r);
                }
            }
            sums.iter()
                .enumerate()
                .map(|(i, s)| {
                    let key = format!("{year}-{:02}", i + 1);
                    let ok = self.months.contains(&key);
                    (key, *s, ok, crate::lang::month_text((i + 1) as u32))
                })
                .collect()
        } else {
            v.days
                .iter()
                .map(|(k, s)| {
                    let ok = *k >= self.start && *k <= self.end;
                    (k.clone(), *s, ok, k[8..].trim_start_matches('0').to_owned())
                })
                .collect()
        };
        let max = series
            .iter()
            .map(|(_, s, _, _)| s.inc.max(s.out))
            .max()
            .unwrap_or(0)
            .max(1) as f64;
        let step = 10f64.powf((max / 4.0).log10().floor());
        let limit = ((max / (4.0 * step)).ceil() * 4.0 * step).max(4.0);
        let n = series.len().max(1);
        let slot = (width - 28. - 58.) / n as f32;
        let selected = if self.yearly {
            self.day.as_deref().map(|d| &d[..7])
        } else if self.monthly {
            Some(self.month.as_str())
        } else {
            self.day.as_deref()
        };
        let yearly = self.yearly;
        let height = |val: i64| ((val as f64 / limit) as f32 * plot_h).max(2.);
        let columns = series.iter().enumerate().map(|(i, (key, s, ok, _))| {
            let sel = selected == Some(key.as_str());
            let bar = |val: i64, color: Hsla| {
                div()
                    .w(relative(0.31))
                    .max_w(px(22.))
                    .rounded_t(px(3.))
                    .when(val > 0, |d| d.h(px(height(val))).bg(color))
            };
            let tx = tx.clone();
            let key = key.clone();
            div()
                .id(("bar", i))
                .flex_1()
                .min_w_0()
                .h_full()
                .mx(px(1.))
                .flex()
                .items_end()
                .justify_center()
                .gap(px(2.))
                .rounded(px(4.))
                .when(sel, |d| d.bg(p.hover))
                .tooltip(tip(sum_tip(&key, s)))
                .when(*ok, move |d| {
                    d.cursor_pointer().hover(move |s| s.bg(p.hover)).on_click(
                        move |_, window, cx| {
                            if monthly {
                                tx.send(Act::Month(key.clone()), window, cx);
                                tx.send(
                                    if yearly {
                                        Act::Yearly(false)
                                    } else {
                                        Act::Monthly(false)
                                    },
                                    window,
                                    cx,
                                );
                            } else {
                                tx.send(Act::Day(key.clone()), window, cx);
                            }
                        },
                    )
                })
                .child(bar(s.inc, p.income))
                .child(bar(s.out, p.expense))
        });
        let labels = series.iter().enumerate().map(|(i, (key, _, _, lab))| {
            let sel = selected == Some(key.as_str());
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .justify_center()
                .whitespace_nowrap()
                .text_size(px(12.))
                .text_color(if sel { p.link } else { p.muted })
                .when(slot >= 18. || i % 2 == 0, |d| d.child(lab.clone()))
        });
        let grid = (0..=4).map(|t| {
            let y = 10. + plot_h * (1. - t as f32 / 4.);
            div()
                .absolute()
                .left(px(58.))
                .right_0()
                .top(px(y))
                .h(px(1.))
                .bg(if t == 0 { p.line } else { p.line.opacity(0.7) })
        });
        let ticks = (0..=4).map(|t| {
            let y = 10. + plot_h * (1. - t as f32 / 4.);
            div()
                .absolute()
                .left_0()
                .w(px(48.))
                .top(px(y - 9.))
                .h(px(18.))
                .flex()
                .items_center()
                .justify_end()
                .text_size(px(12.))
                .text_color(p.muted)
                .child(short((limit * t as f64 / 4.0).round() as i64))
        });
        let head = if monthly {
            crate::lang::year_text(year)
        } else {
            crate::lang::year_month_text(&self.month)
        };
        let seg_tx = tx.clone();
        let yearly = self.yearly;
        super::widgets::card(&p)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(title(
                        &p,
                        format!(
                            "{} {}",
                            head,
                            crate::lang::tr("收支对比", "收支對比", "Income and expense")
                        ),
                    ))
                    .child(div().flex_1())
                    .child(swatch(p.income))
                    .child(muted(&p, crate::lang::kind_label("收入"), 12.5))
                    .child(swatch(p.expense).ml(px(6.)))
                    .child(muted(
                        &p,
                        crate::lang::tr("支出（元）", "支出（元）", "Expense (CNY)"),
                        12.5,
                    ))
                    .when(!yearly, |d| {
                        d.child(div().w(px(6.))).child(seg(
                            "bars",
                            &p,
                            &[
                                crate::lang::tr("按日", "按日", "Day"),
                                crate::lang::tr("按月", "按月", "Month"),
                            ],
                            usize::from(self.monthly),
                            move |i, window, cx| seg_tx.send(Act::Monthly(i == 1), window, cx),
                        ))
                    }),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(plot_h + 30.))
                    .children(grid)
                    .children(ticks)
                    .child(
                        div()
                            .absolute()
                            .left(px(58.))
                            .right_0()
                            .top(px(10.))
                            .h(px(plot_h))
                            .flex()
                            .children(columns),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(58.))
                            .right_0()
                            .top(px(plot_h + 14.))
                            .flex()
                            .children(labels),
                    ),
            )
    }

    pub(super) fn pie(&self, v: &View, tx: &Tx, cx: &mut Context<Self>) -> Div {
        let p = self.pal;
        let rows = &self.report.rows;
        let mut totals: HashMap<String, i64> = HashMap::new();
        for &i in &v.view {
            let r = &rows[i];
            if self.analysis_heat() == "支出" {
                if r.kind == "支出" && r.counted() {
                    *totals.entry(group(r, self.by_source)).or_default() += r.amount;
                } else if r.kind == "退款" && r.counted() && r.cat != "退款退回" {
                    *totals.entry(group(r, self.by_source)).or_default() -= r.amount;
                }
            } else if r.kind == self.analysis_heat() && r.counted() {
                *totals.entry(group(r, self.by_source)).or_default() += r.amount;
            }
        }
        totals.retain(|_, n| *n > 0);
        let mut arr: Vec<(String, i64, Vec<String>)> = totals
            .into_iter()
            .map(|(k, n)| (k.clone(), n, vec![k]))
            .collect();
        arr.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        if arr.len() > 7 {
            let rest: Vec<_> = arr.drain(6..).collect();
            arr.push((
                format!("其余 {} 类", rest.len()),
                rest.iter().map(|x| x.1).sum(),
                rest.into_iter().map(|x| x.0).collect(),
            ));
        }
        let total: i64 = arr.iter().map(|x| x.1).sum();
        let seg_tx = tx.clone();
        let head = div()
            .flex()
            .items_center()
            .child(title(
                &p,
                if crate::lang::is_en() {
                    format!(
                        "{} breakdown",
                        crate::lang::kind_label(self.analysis_heat())
                    )
                } else {
                    format!(
                        "{}{}",
                        crate::lang::kind_label(self.analysis_heat()),
                        crate::lang::tr("构成", "構成", " breakdown")
                    )
                },
            ))
            .child(div().flex_1())
            .child(seg(
                "by",
                &p,
                &[
                    crate::lang::tr("分类", "分類", "Category"),
                    crate::lang::tr("来源", "來源", "Source"),
                ],
                usize::from(self.by_source),
                move |i, window, cx| seg_tx.send(Act::BySource(i == 1), window, cx),
            ));
        if total == 0 {
            return div().flex().flex_col().gap(px(8.)).child(head).child(
                div().py(px(30.)).flex().justify_center().child(muted(
                    &p,
                    if crate::lang::is_en() {
                        format!(
                            "No counted {} for {}",
                            crate::lang::kind_label(self.analysis_heat()).to_lowercase(),
                            self.scope_word().to_lowercase()
                        )
                    } else {
                        format!(
                            "{}{}{}",
                            self.scope_word(),
                            crate::lang::tr("无已计", "無已計", ""),
                            crate::lang::kind_label(self.analysis_heat())
                        )
                    },
                    13.,
                )),
            );
        }
        let picks: Vec<Pick> = arr
            .iter()
            .map(|(name, _, names)| Pick {
                name: name.clone(),
                names: names.clone(),
                kind: self.analysis_heat(),
                by_source: self.by_source,
                by_party: false,
            })
            .collect();
        let fracs: Vec<f32> = arr.iter().map(|x| x.1 as f32 / total as f32).collect();
        let hovered = self.pie_hover.filter(|i| *i < arr.len());
        let pct = |n: i64| format!("{:.1}%", 100.0 * n as f64 / total as f64);
        let (label, amount) = match hovered {
            Some(i) => (
                format!(
                    "{} · {}",
                    crate::lang::group_label(&arr[i].0, self.by_source),
                    pct(arr[i].1)
                ),
                kind_money(self.analysis_heat(), arr[i].1),
            ),
            None => (
                if crate::lang::is_en() {
                    format!(
                        "{} {} (CNY)",
                        self.scope_word(),
                        crate::lang::kind_label(self.analysis_heat())
                    )
                } else {
                    format!(
                        "{}{}（元）",
                        self.scope_word(),
                        crate::lang::kind_label(self.analysis_heat())
                    )
                },
                kind_money(self.analysis_heat(), total),
            ),
        };
        let bounds = self.pie_bounds.clone();
        let hit_fracs = fracs.clone();
        let click_picks = picks.clone();
        let chart = div()
            .id("donut")
            .relative()
            .w_full()
            .h(px(196.))
            .child(
                canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .child(div().absolute().size_full().child(donut(fracs, hovered)))
            .child(
                div()
                    .absolute()
                    .size_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .child(
                        clip(label)
                            .max_w(px(112.))
                            .text_size(px(12.))
                            .text_color(p.muted),
                    )
                    .child(div().text_size(px(19.)).child(amount)),
            )
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                let hit = slice_at(this.pie_bounds.get(), e.position, &hit_fracs);
                if hit != this.pie_hover {
                    this.pie_hover = hit;
                    cx.notify();
                }
            }))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if !*hovered && this.pie_hover.is_some() {
                    this.pie_hover = None;
                    cx.notify();
                }
            }))
            .when(hovered.is_some(), |d| d.cursor_pointer())
            .on_click(cx.listener(move |this, _, window, cx| {
                if let Some(pick) = this.pie_hover.and_then(|i| click_picks.get(i)) {
                    this.act(Act::Pick(Some(pick.clone())), window, cx);
                }
            }));
        let legend = arr
            .iter()
            .zip(picks)
            .enumerate()
            .map(|(i, ((name, n, names), pick))| {
                let sel = self.pick.as_ref() == Some(&pick);
                let color = if sel { p.link } else { p.ink };
                div()
                    .id(("legend", i))
                    .h(px(28.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(6.))
                    .rounded(px(5.))
                    .cursor_pointer()
                    .when(sel || hovered == Some(i), |d| d.bg(p.hover))
                    .hover(move |s| s.bg(p.hover))
                    .tooltip(tip(crate::lang::fill(
                        crate::lang::tr(
                            "查看 {} 的明细",
                            "查看 {} 的明細",
                            "Show transactions for {}",
                        ),
                        &[&names
                            .iter()
                            .map(|n| crate::lang::group_label(n, self.by_source))
                            .collect::<Vec<_>>()
                            .join(crate::lang::tr("、", "、", ", "))],
                    )))
                    .on_click(tx.click(Act::Pick(Some(pick))))
                    .child(swatch(hex(SERIES[i % SERIES.len()])))
                    .child(
                        clip(crate::lang::group_label(name, self.by_source))
                            .flex_1()
                            .text_size(px(13.5))
                            .text_color(color),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(13.5))
                            .text_color(color)
                            .child(kind_money(self.analysis_heat(), *n)),
                    )
                    .child(
                        div()
                            .w(px(46.))
                            .flex_shrink_0()
                            .flex()
                            .justify_end()
                            .text_size(px(12.))
                            .text_color(p.muted)
                            .child(pct(*n)),
                    )
            });
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(head)
            .child(chart)
            .children(legend)
    }

    pub(super) fn top_entries(&self, v: &View, tx: &Tx) -> impl IntoElement {
        let p = self.pal;
        let rows = &self.report.rows;
        let mut totals: HashMap<String, (usize, i64, String, String)> = HashMap::new();
        for &i in &v.view {
            let r = &rows[i];
            if !r.counted() || !matches!(r.kind, "收入" | "支出" | "退款") {
                continue;
            }
            let name = party_name(r);
            let slot = totals
                .entry(name)
                .or_insert((0, 0, r.time.clone(), r.src.clone()));
            slot.0 += 1;
            match (self.analysis_heat(), r.kind) {
                ("收入", "收入") => slot.1 += r.amount,
                ("支出", "支出") => slot.1 += r.amount,
                ("支出", "退款") => slot.1 -= r.amount,
                _ => {}
            }
            if r.time > slot.2 {
                slot.2 = r.time.clone();
            }
        }
        let mut arr: Vec<(String, usize, i64, String, String)> = totals
            .into_iter()
            .filter(|(_, (_, amount, _, _))| *amount != 0)
            .map(|(name, (n, amount, last, src))| (name, n, amount, last, src))
            .collect();
        arr.sort_by(|a, b| b.2.abs().cmp(&a.2.abs()).then(a.0.cmp(&b.0)));
        let entries = arr
            .iter()
            .take(6)
            .enumerate()
            .map(|(i, (name, n, amount, last, src))| {
                let pick = Pick {
                    name: name.clone(),
                    names: vec![name.clone()],
                    kind: self.analysis_heat(),
                    by_source: false,
                    by_party: true,
                };
                let sel = self.pick.as_ref() == Some(&pick);
                div()
                    .id(("merchant", i))
                    .h(px(42.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(4.))
                    .rounded(px(5.))
                    .cursor_pointer()
                    .when(sel, |d| d.bg(p.hover))
                    .hover(move |s| s.bg(p.hover))
                    .on_click(tx.click(Act::Pick(Some(pick))))
                    .child(
                        div()
                            .w(px(46.))
                            .h(px(26.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(7.))
                            .bg(p.hover)
                            .text_size(px(12.))
                            .text_color(p.link)
                            .child(src_short(src).to_owned()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(clip(name.clone()).text_size(px(13.5)))
                            .child(
                                clip(crate::lang::fill(
                                    crate::lang::tr(
                                        "{} 次 · 最近 {}",
                                        "{} 次 · 最近 {}",
                                        "{} times · last {}",
                                    ),
                                    &[&n.to_string(), &last[..10.min(last.len())]],
                                ))
                                .text_size(px(12.))
                                .text_color(p.muted),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(14.5))
                            .text_color(if self.analysis_heat() == "收入" {
                                p.income
                            } else {
                                p.expense
                            })
                            .child(money(if self.analysis_heat() == "支出" {
                                -*amount
                            } else {
                                *amount
                            })),
                    )
            });
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .mb(px(4.))
                    .child(title(
                        &p,
                        crate::lang::tr("商户汇总", "商戶彙總", "Merchants"),
                    ))
                    .child(div().flex_1())
                    .child(
                        link(
                            "all-ledger",
                            &p,
                            crate::lang::tr("全部明细 →", "全部明細 →", "All transactions →"),
                        )
                        .on_click(tx.click(Act::Page(Page::Ledger))),
                    ),
            )
            .child(muted(
                &p,
                crate::lang::tr(
                    "按当前筛选范围的对方名称汇总，银行户名和钱包店名不会自动对齐。",
                    "按目前篩選範圍的對方名稱彙總，銀行戶名和錢包店名不會自動對齊。",
                    "Grouped by the party name in the current filter. Bank and wallet names are not normalized.",
                ),
                12.,
            ))
            .when(arr.is_empty(), |d| {
                d.child(muted(
                    &p,
                    crate::lang::tr("暂无收支", "暫無收支", "No income or expense"),
                    13.,
                ))
            })
            .children(entries)
    }

    /// This month against last month, or this year against last year.
    pub(super) fn period_compare(&self) -> impl IntoElement {
        let p = self.pal;
        let now = self.period_sum(self.period());
        let prev = prev_period(self.period())
            .map(|period| self.period_sum(&period))
            .unwrap_or_default();
        let (now_label, prev_label, delta_label, heading) = if self.yearly {
            (
                crate::lang::tr("本年", "本年", "This year"),
                crate::lang::tr("上年", "上年", "Last year"),
                crate::lang::tr("较上年", "較上年", "vs last year"),
                crate::lang::tr("本年与上年对比", "本年與上年對比", "This year vs last year"),
            )
        } else {
            (
                crate::lang::tr("本月", "本月", "This month"),
                crate::lang::tr("上月", "上月", "Last month"),
                crate::lang::tr("较上月", "較上月", "vs last month"),
                crate::lang::tr(
                    "本月与上月对比",
                    "本月與上月對比",
                    "This month vs last month",
                ),
            )
        };
        let names = ["收入", "支出", "退款", "净额"];
        let tints = [p.income, p.expense, p.refund, p.purple];
        let groups = names.iter().enumerate().map(|(i, name)| {
            let tint = tints[i];
            let a = if *name == "支出" {
                -now.get(name)
            } else {
                now.get(name)
            };
            let b = if *name == "支出" {
                -prev.get(name)
            } else {
                prev.get(name)
            };
            let d = delta(a, b);
            let peak = a.abs().max(b.abs()).max(1) as f32;
            let frac = |v: i64| {
                if v == 0 {
                    0.
                } else {
                    (v.abs() as f32 / peak).clamp(0.04, 1.)
                }
            };
            let delta_color = if d > 0 {
                p.income
            } else if d < 0 {
                p.expense
            } else {
                p.muted
            };
            let bar = |value: i64, color: Hsla| {
                div().h(px(7.)).w_full().rounded(px(3.)).bg(p.track).child(
                    div()
                        .h_full()
                        .w(relative(frac(value)))
                        .rounded(px(3.))
                        .bg(color),
                )
            };
            div()
                .id(("compare", i))
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(8.))
                .px(px(14.))
                .py(px(12.))
                .when(i > 0, |d| d.border_l_1().border_color(p.line))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(div().size(px(6.)).rounded_full().bg(tint))
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(p.muted)
                                .child(crate::lang::metric_label(name)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_end()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(p.muted)
                                        .child(now_label),
                                )
                                .child(
                                    div()
                                        .text_size(px(22.))
                                        .line_height(px(30.))
                                        .font_family(display())
                                        .font_weight(FontWeight::LIGHT)
                                        .text_color(p.ink)
                                        .whitespace_nowrap()
                                        .child(money(a)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_end()
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .text_color(p.muted)
                                        .child(prev_label),
                                )
                                .child(
                                    div()
                                        .text_size(px(14.))
                                        .text_color(p.muted)
                                        .whitespace_nowrap()
                                        .child(money(b)),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(bar(a, tint))
                        .child(bar(b, p.muted.opacity(0.45))),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(p.muted)
                                .child(delta_label),
                        )
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(delta_color)
                                .whitespace_nowrap()
                                .child(signed_money(d)),
                        ),
                )
        });
        super::widgets::card(&p)
            .gap(px(0.))
            .p(px(0.))
            .overflow_hidden()
            .child(
                div()
                    .px(px(14.))
                    .pt(px(12.))
                    .pb(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(title(&p, heading))
                    .child(div().flex_1())
                    .child(swatch(p.ink))
                    .child(muted(&p, now_label, 12.))
                    .child(swatch(p.muted.opacity(0.45)).ml(px(4.)))
                    .child(muted(&p, prev_label, 12.)),
            )
            .child(div().flex().w_full().children(groups))
    }

    pub(super) fn year_table(&self, tx: &Tx) -> impl IntoElement {
        let p = self.pal;
        let year = &self.month[..4];
        let mut sums = [Sum::default(); 12];
        for r in &self.report.rows {
            if r.time.starts_with(year)
                && self.analysis_ok(r)
                && let Ok(m) = r.time[5..7].parse::<usize>()
            {
                sums[m - 1].add(r);
            }
        }
        let fracs = [0.16, 0.21, 0.21, 0.21, 0.21];
        let cell = |i: usize, text: String, color: Hsla| {
            div()
                .w(relative(fracs[i]))
                .px(px(10.))
                .flex()
                .when(i > 0, |d| d.justify_end())
                .text_color(color)
                .whitespace_nowrap()
                .child(text)
        };
        let head = div()
            .h(px(28.))
            .flex()
            .items_center()
            .rounded(px(5.))
            .bg(p.track)
            .text_size(px(12.5))
            .children(
                [
                    crate::lang::tr("月份", "月份", "Month"),
                    crate::lang::kind_label("收入"),
                    crate::lang::kind_label("支出"),
                    crate::lang::kind_label("退款"),
                    crate::lang::metric_label("净额"),
                ]
                .iter()
                .enumerate()
                .map(|(i, n)| cell(i, (*n).into(), p.muted)),
            );
        let mut total = Sum::default();
        let rows: Vec<_> = sums
            .iter()
            .enumerate()
            .map(|(m, s)| {
                let key = format!("{year}-{:02}", m + 1);
                let ok = self.months.contains(&key);
                total.inc += s.inc;
                total.out += s.out;
                total.back += s.back;
                let dim = p.muted.opacity(0.6);
                let c = |color: Hsla| if ok { color } else { dim };
                let tx = tx.clone();
                div()
                    .id(("year", m))
                    .h(px(30.))
                    .flex()
                    .items_center()
                    .rounded(px(5.))
                    .text_size(px(13.5))
                    .when(key == self.month, |d| d.bg(p.hover))
                    .when(ok, |d| {
                        let key = key.clone();
                        d.cursor_pointer().hover(move |s| s.bg(p.hover)).on_click(
                            move |_, window, cx| {
                                tx.send(Act::Month(key.clone()), window, cx);
                                tx.send(Act::Page(Page::Calendar), window, cx);
                            },
                        )
                    })
                    .child(cell(0, crate::lang::month_text((m + 1) as u32), c(p.ink)))
                    .child(cell(1, money(s.inc), c(p.income)))
                    .child(cell(2, expense_money(s.out), c(p.expense)))
                    .child(cell(3, money(s.back), c(p.refund)))
                    .child(cell(
                        4,
                        money(s.net()),
                        c(if s.net() < 0 { p.expense } else { p.ink }),
                    ))
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                title(
                    &p,
                    format!(
                        "{} {}",
                        crate::lang::year_text(year),
                        crate::lang::tr("逐月汇总", "逐月彙總", "monthly totals")
                    ),
                )
                .mb(px(4.)),
            )
            .child(head)
            .children(rows)
            .child(super::widgets::rule(&p).my(px(6.)))
            .child(muted(
                &p,
                crate::lang::fill(
                    crate::lang::tr(
                        "全年收入 {} · 支出 {} · 退款 {} · 净额 {} 元",
                        "全年收入 {} · 支出 {} · 退款 {} · 淨額 {} 元",
                        "Year income {} · expense {} · refund {} · net {}",
                    ),
                    &[
                        &money(total.inc),
                        &expense_money(total.out),
                        &money(total.back),
                        &money(total.net()),
                    ],
                ),
                13.,
            ))
    }
}
