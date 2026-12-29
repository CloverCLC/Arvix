//! Money formatting and per-day/per-category aggregation helpers.

use crate::ledger::Row;

/// Expense totals are stored as positive amounts and shown with a leading minus.
pub(super) fn expense_money(c: i64) -> String {
    money(-c.abs())
}

/// Compact expense amounts on the calendar heatmap.
pub(super) fn expense_short(c: i64) -> String {
    short(-c.abs())
}

/// Show a stored total. Expense amounts keep a leading minus.
pub(super) fn kind_money(kind: &str, c: i64) -> String {
    if kind == "支出" {
        expense_money(c)
    } else {
        money(c)
    }
}

pub(super) fn money(c: i64) -> String {
    let abs = c.unsigned_abs();
    let int = (abs / 100).to_string();
    let mut s = String::new();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i).is_multiple_of(3) {
            s.push(',');
        }
        s.push(ch);
    }
    format!("{}{s}.{:02}", if c < 0 { "-" } else { "" }, abs % 100)
}

pub(super) fn trim(s: String) -> String {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        s
    }
}

pub(super) fn short(c: i64) -> String {
    let y = c as f64 / 100.0;
    if crate::lang::tr("万", "萬", "") == "" && y.abs() >= 1000.0 {
        trim(format!("{:.1}", y / 1000.0)) + "k"
    } else if y.abs() >= 10000.0 {
        trim(format!("{:.2}", y / 10000.0)) + crate::lang::tr("万", "萬", "")
    } else if y.abs() >= 1000.0 {
        format!("{y:.0}")
    } else {
        trim(format!("{y:.2}"))
    }
}

pub(super) fn label(kind: &str) -> &str {
    crate::lang::kind_label(kind)
}

pub(super) fn src_short(src: &str) -> &str {
    crate::lang::src_short(src)
}

#[derive(Default, Clone, Copy)]
pub(super) struct Sum {
    pub(super) inc: i64,
    pub(super) out: i64,
    pub(super) back: i64,
    pub(super) n: usize,
    pub(super) pending: i64,
    pub(super) xfer: i64,
    pub(super) dup: i64,
}

impl Sum {
    pub(super) fn add(&mut self, r: &Row) {
        self.n += 1;
        match r.kind {
            "待核" => self.pending += r.amount,
            "划转" => self.xfer += r.amount,
            "重复" => self.dup += r.amount,
            _ => {}
        }
        if !r.counted() {
            return;
        }
        match r.kind {
            "收入" => self.inc += r.amount,
            "支出" => self.out += r.amount,
            "退款" => self.back += r.amount,
            _ if r.raw == "收入" => self.inc += r.amount,
            _ => self.out += r.amount,
        }
    }
    pub(super) fn merge(&mut self, o: &Sum) {
        self.inc += o.inc;
        self.out += o.out;
        self.back += o.back;
        self.n += o.n;
        self.pending += o.pending;
        self.xfer += o.xfer;
        self.dup += o.dup;
    }
    pub(super) fn net(&self) -> i64 {
        self.inc + self.back - self.out
    }
    pub(super) fn get(&self, k: &str) -> i64 {
        match k {
            "收入" => self.inc,
            "支出" => self.out,
            "退款" => self.back,
            _ => self.net(),
        }
    }
}

pub(super) fn tip(key: &str, s: &Sum) -> String {
    format!(
        "{key}\n{}",
        format!(
            "{}",
            crate::lang::tr(
                "收入 {}\n支出 {}\n退款 {}\n净额 {}\n共 {} 条流水",
                "收入 {}\n支出 {}\n退款 {}\n淨額 {}\n共 {} 條流水",
                "Income {}\nExpense {}\nRefund {}\nNet {}\n{} transactions",
            )
        )
        .replacen("{}", &money(s.inc), 1)
        .replacen("{}", &expense_money(s.out), 1)
        .replacen("{}", &money(s.back), 1)
        .replacen("{}", &money(s.net()), 1)
        .replacen("{}", &s.n.to_string(), 1)
    )
}

pub(super) fn group(r: &Row, by_source: bool) -> String {
    if by_source {
        r.src.to_owned()
    } else if r.cat.is_empty() {
        "未分类".into()
    } else {
        r.cat.clone()
    }
}

/// Party shown in merchant totals. Empty names fall back to the category.
pub(super) fn party_name(r: &Row) -> String {
    if r.party.is_empty() || r.party == "/" {
        if r.cat.is_empty() {
            "未分类".into()
        } else {
            r.cat.clone()
        }
    } else {
        r.party.clone()
    }
}

pub(super) fn in_scope(r: &Row, exclude_xfer: bool) -> bool {
    !(exclude_xfer && crate::ledger::is_xfer_gift(r))
}

/// Previous calendar month of `YYYY-MM`, or previous year of `YYYY`.
pub(super) fn prev_period(period: &str) -> Option<String> {
    if period.len() == 4 {
        let year: i32 = period.parse().ok()?;
        return Some(format!("{:04}", year - 1));
    }
    if period.len() < 7 {
        return None;
    }
    let year: i32 = period[..4].parse().ok()?;
    let month: u32 = period[5..7].parse().ok()?;
    Some(if month == 1 {
        format!("{:04}-12", year - 1)
    } else {
        format!("{year:04}-{:02}", month - 1)
    })
}

pub(super) fn delta(now: i64, prev: i64) -> i64 {
    now - prev
}

pub(super) fn signed_money(c: i64) -> String {
    if c > 0 {
        format!("+{}", money(c))
    } else {
        money(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::Row;

    fn row(kind: &'static str, cat: &str, amount: i64) -> Row {
        Row {
            kind,
            cat: cat.into(),
            amount,
            raw: if kind == "收入" { "收入" } else { "支出" }.into(),
            ..Row::default()
        }
    }

    #[test]
    fn exclude_xfer_leaves_living_costs() {
        let gift = row("支出", "转账红包", 5000);
        let meal = row("支出", "餐饮美食", 1800);
        assert!(!in_scope(&gift, true));
        assert!(in_scope(&meal, true));
        assert!(in_scope(&gift, false));
        let mut sum = Sum::default();
        for r in [&gift, &meal] {
            if in_scope(r, true) {
                sum.add(r);
            }
        }
        assert_eq!(sum.out, 1800);
        let mut all = Sum::default();
        all.add(&gift);
        all.add(&meal);
        assert_eq!(all.out, 6800);
    }

    #[test]
    fn overlay_can_drop_a_row_from_totals() {
        let mut meal = row("支出", "餐饮美食", 1800);
        meal.include = Some(false);
        let mut sum = Sum::default();
        sum.add(&meal);
        assert_eq!(sum.out, 0);
        assert_eq!(sum.n, 1);
    }

    #[test]
    fn month_and_year_deltas() {
        assert_eq!(prev_period("2026-01").as_deref(), Some("2025-12"));
        assert_eq!(prev_period("2026-12").as_deref(), Some("2026-11"));
        assert_eq!(prev_period("2026").as_deref(), Some("2025"));
        assert_eq!(delta(1200, 800), 400);
        assert_eq!(signed_money(-250), "-2.50");
        assert_eq!(signed_money(250), "+2.50");
        assert_eq!(expense_money(250), "-2.50");
        assert_eq!(expense_money(0), "0.00");
        assert_eq!(kind_money("支出", 1800), "-18.00");
        assert_eq!(kind_money("收入", 1800), "18.00");
        assert_eq!(expense_short(48725), "-487.25");
    }

    #[test]
    fn pending_and_transfer_amounts_are_kept() {
        let mut pending = row("待核", "消费", 9900);
        pending.raw = "支出".into();
        let xfer = row("划转", "充值", 2000);
        let mut sum = Sum::default();
        sum.add(&pending);
        sum.add(&xfer);
        assert_eq!(sum.out, 0);
        assert_eq!(sum.pending, 9900);
        assert_eq!(sum.xfer, 2000);
    }
}
