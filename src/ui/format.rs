//! Money formatting and per-day/per-category aggregation helpers.

use crate::ledger::Row;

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
}

impl Sum {
    pub(super) fn add(&mut self, r: &Row) {
        self.n += 1;
        match r.kind {
            "收入" => self.inc += r.amount,
            "支出" => self.out += r.amount,
            "退款" => self.back += r.amount,
            _ => {}
        }
    }
    pub(super) fn merge(&mut self, o: &Sum) {
        self.inc += o.inc;
        self.out += o.out;
        self.back += o.back;
        self.n += o.n;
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
        .replacen("{}", &money(s.out), 1)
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
