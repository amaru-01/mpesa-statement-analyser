//! One self-contained HTML page: inline CSS and inline SVG, no JavaScript, no
//! external requests. Open it offline in any browser.

use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;

use crate::analysis::{Report, Total};
use crate::fmt::money;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn f(d: Decimal) -> f64 {
    d.to_f64().unwrap_or(0.0)
}

fn pct(part: Decimal, whole: Decimal) -> f64 {
    if whole.is_zero() {
        0.0
    } else {
        f(part) * 100.0 / f(whole)
    }
}

/// Horizontal bars as plain HTML (labels stay selectable and readable by screen readers).
fn bars(title: &str, rows: &[(String, Total)], limit: usize, class: &str) -> String {
    let shown: Vec<_> = rows.iter().take(limit).collect();
    let max = shown
        .iter()
        .map(|(_, t)| t.amount)
        .max()
        .unwrap_or(Decimal::ONE);
    let total: Decimal = rows.iter().map(|(_, t)| t.amount).sum();
    let mut h = format!(
        "<section><h2>{}</h2><div class=\"bars {class}\">",
        esc(title)
    );
    if shown.is_empty() {
        h.push_str("<p class=\"muted\">Nothing to show.</p>");
    }
    for (name, t) in shown {
        h.push_str(&format!(
            "<div class=\"bar\"><div class=\"lbl\" title=\"{n}\">{n}</div>\
             <div class=\"track\"><div class=\"fill\" style=\"width:{w:.1}%\"></div></div>\
             <div class=\"val\">{a} <span class=\"muted\">· {c}× · {p:.1}%</span></div></div>",
            n = esc(name),
            w = pct(t.amount, max).max(0.5),
            a = money(t.amount),
            c = t.count,
            p = pct(t.amount, total),
        ));
    }
    h.push_str("</div></section>");
    h
}

fn monthly_svg(r: &Report) -> String {
    let n = r.months.len().max(1);
    let (w, h, left, bottom, top) = (760.0, 280.0, 56.0, 34.0, 14.0);
    let max = r
        .months
        .values()
        .flat_map(|m| [m.money_in, m.money_out])
        .max()
        .map(f)
        .unwrap_or(1.0)
        .max(1.0);
    let plot_h = h - bottom - top;
    let slot = (w - left - 8.0) / n as f64;
    let bw = (slot * 0.36).min(34.0);
    let mut s = format!(
        "<svg viewBox=\"0 0 {w} {h}\" role=\"img\" aria-label=\"Money in and out by month\">"
    );
    for i in 0..=4 {
        let y = top + plot_h * (1.0 - i as f64 / 4.0);
        s.push_str(&format!(
            "<line x1=\"{left}\" x2=\"{}\" y1=\"{y:.1}\" y2=\"{y:.1}\" class=\"grid\"/>\
             <text x=\"{}\" y=\"{:.1}\" class=\"axis\" text-anchor=\"end\">{}</text>",
            w - 8.0,
            left - 6.0,
            y + 4.0,
            short(max * i as f64 / 4.0)
        ));
    }
    for (i, (month, m)) in r.months.iter().enumerate() {
        let cx = left + slot * (i as f64 + 0.5);
        for (k, (v, cls)) in [(m.money_in, "in"), (m.money_out, "out")]
            .into_iter()
            .enumerate()
        {
            let bh = plot_h * f(v) / max;
            let x = cx - bw - 1.0 + k as f64 * (bw + 2.0);
            s.push_str(&format!(
                "<rect x=\"{x:.1}\" y=\"{:.1}\" width=\"{bw:.1}\" height=\"{bh:.1}\" rx=\"2\" class=\"{cls}\"><title>{} {}: {}</title></rect>",
                top + plot_h - bh,
                esc(month),
                if k == 0 { "in" } else { "out" },
                money(v)
            ));
        }
        s.push_str(&format!(
            "<text x=\"{cx:.1}\" y=\"{}\" class=\"axis\" text-anchor=\"middle\">{}</text>",
            h - 12.0,
            esc(month)
        ));
    }
    s.push_str("</svg>");
    s
}

fn short(v: f64) -> String {
    if v >= 1_000_000.0 {
        format!("{:.1}M", v / 1_000_000.0)
    } else if v >= 1_000.0 {
        format!("{:.0}k", v / 1_000.0)
    } else {
        format!("{v:.0}")
    }
}

fn stat(label: &str, value: &str, sub: &str) -> String {
    format!(
        "<div class=\"stat\"><div class=\"muted\">{}</div><div class=\"num\">{}</div><div class=\"muted\">{}</div></div>",
        esc(label),
        esc(value),
        esc(sub)
    )
}

pub fn render_body(r: &Report) -> String {
    let period = r
        .period
        .map(|(a, b)| format!("{} → {}", a.format("%d %b %Y"), b.format("%d %b %Y")))
        .unwrap_or_default();
    let spend: Decimal = r.spending.iter().map(|(_, t)| t.amount).sum();
    let fee_pct = pct(r.fees.amount, spend + r.fees.amount);
    let fz = &r.fuliza;

    let mut checks = String::new();
    let c = &r.balance_check;
    if c.rows_checked > 0 {
        let ok = c.mismatches == 0;
        checks.push_str(&format!(
            "<li class=\"{}\">{}</li>",
            if ok { "ok" } else { "bad" },
            if ok {
                format!("Balances reconcile ({} checks)", c.rows_checked)
            } else {
                format!(
                    "{} of {} balance checks failed: rows may be missing or misread",
                    c.mismatches, c.rows_checked
                )
            }
        ));
    }
    if let Some(s) = &r.summary_check {
        checks.push_str(&format!(
            "<li class=\"{}\">{}</li>",
            if s.matches() { "ok" } else { "bad" },
            if s.matches() {
                "Totals match the statement's own SUMMARY table".to_string()
            } else {
                format!(
                    "Statement SUMMARY says in {} / out {}, parsed in {} / out {}",
                    money(s.stated_in),
                    money(s.stated_out),
                    money(s.parsed_in),
                    money(s.parsed_out)
                )
            }
        ));
    }
    if !r.skipped_rows.is_empty() {
        checks.push_str(&format!(
            "<li class=\"bad\">{} row(s) could not be read</li>",
            r.skipped_rows.len()
        ));
    }

    let mut months = String::from(
        "<table><thead><tr><th>Month</th><th>In</th><th>Out</th><th>Net</th><th>Fees</th><th>Fuliza drawn</th></tr></thead><tbody>",
    );
    for (m, v) in &r.months {
        months.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(m),
            money(v.money_in),
            money(v.money_out),
            money(v.money_in - v.money_out),
            money(v.fees),
            money(v.fuliza_drawn)
        ));
    }
    months.push_str("</tbody></table>");

    format!(
        r#"<h1>M-Pesa statement report</h1>
<div class="muted">{period} · {count} completed transactions · generated locally, nothing uploaded</div>
<div class="stats">{stat_in}{stat_out}{stat_fees}{stat_fuliza}</div>
<section><h2>Money in and out by month</h2>
<div class="legend muted"><span><i style="background:var(--in)"></i>In</span><span><i style="background:var(--out)"></i>Out (spending + fees)</span></div>
{monthly}{months}</section>
{categories}
{recipients}
<section><h2>Checks</h2><ul class="checks">{checks}</ul></section>
<footer class="muted">Contains personal data (recipient names and numbers). Keep this file private; do not share or commit it.
Money in excludes Fuliza draws; money out excludes Fuliza repayments.</footer>
"#,
        period = esc(&period),
        count = r.rows.len(),
        stat_in = stat("Money in", &money(r.total_in), "excl. Fuliza draws"),
        stat_out = stat("Money out", &money(r.total_out), "spending + fees"),
        stat_fees = stat(
            "Fees paid",
            &money(r.fees.amount),
            &format!("{} charges · {:.1}% of money out", r.fees.count, fee_pct)
        ),
        stat_fuliza = stat(
            "Fuliza",
            &money(fz.drawn.amount),
            &format!(
                "{}× drawn · {} repaid · {} fees · {} month(s)",
                fz.drawn.count,
                money(fz.repaid.amount),
                money(fz.fees.amount),
                fz.months_used.len()
            )
        ),
        monthly = monthly_svg(r),
        months = months,
        categories = bars("Spending by category", &r.spending, 15, "out"),
        recipients = bars("Top recipients", &r.recipients, 12, "out"),
        checks = checks,
    )
}

/// The report's stylesheet (shared by the standalone page and the browser app).
pub const CSS: &str = r#":root{--bg:#f6f7f5;--card:#fff;--ink:#17201b;--muted:#66726b;--line:#e1e6e2;--in:#1f8a5b;--out:#d9722b;--accent:#1f8a5b;--bad:#b3261e}
@media(prefers-color-scheme:dark){:root{--bg:#101512;--card:#18201b;--ink:#e8efe9;--muted:#93a198;--line:#27322b;--in:#46c28a;--out:#f0944f;--accent:#46c28a;--bad:#ff8a80}}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--ink);font:15px/1.5 system-ui,-apple-system,"Segoe UI",Roboto,sans-serif}
main{max-width:980px;margin:0 auto;padding:28px 18px 60px}
h1{font-size:26px;margin:0 0 2px}h2{font-size:17px;margin:0 0 14px}
.muted{color:var(--muted);font-size:13px}
section{background:var(--card);border:1px solid var(--line);border-radius:14px;padding:20px;margin-top:18px}
.stats{display:grid;grid-template-columns:repeat(auto-fit,minmax(190px,1fr));gap:12px;margin-top:18px}
.stat{background:var(--card);border:1px solid var(--line);border-radius:14px;padding:14px 16px}
.num{font-size:22px;font-weight:650;font-variant-numeric:tabular-nums}
.bar{display:grid;grid-template-columns:minmax(120px,240px) 1fr minmax(150px,auto);gap:12px;align-items:center;padding:5px 0}
.lbl{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.track{background:var(--line);border-radius:6px;height:12px;overflow:hidden}
.fill{height:100%;background:var(--accent);border-radius:6px}
.bars.out .fill{background:var(--out)}
.val{text-align:right;font-variant-numeric:tabular-nums}
svg{width:100%;height:auto}svg .grid{stroke:var(--line)}svg .axis{fill:var(--muted);font-size:11px}
svg .in{fill:var(--in)}svg .out{fill:var(--out)}
.legend{display:flex;gap:16px;margin-bottom:6px}.legend i{display:inline-block;width:10px;height:10px;border-radius:3px;margin-right:6px}
table{width:100%;border-collapse:collapse;margin-top:14px;font-variant-numeric:tabular-nums}
th,td{text-align:right;padding:6px 8px;border-bottom:1px solid var(--line)}th:first-child,td:first-child{text-align:left}th{color:var(--muted);font-weight:500}
ul.checks{list-style:none;padding:0;margin:0}.checks li{padding:3px 0}.checks .ok::before{content:"✔ ";color:var(--in)}.checks .bad{color:var(--bad)}.checks .bad::before{content:"⚠ "}
footer{margin-top:26px}
@media(max-width:620px){.bar{grid-template-columns:1fr}.val{text-align:left}}"#;

/// A complete standalone HTML document.
pub fn render(r: &Report) -> String {
    format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="robots" content="noindex">
<title>M-Pesa statement report</title>
<style>
{css}
</style></head><body><main>
{body}
</main></body></html>"#,
        css = CSS,
        body = render_body(r),
    )
}

#[cfg(test)]
mod tests {
    use super::esc;

    #[test]
    fn escapes_html() {
        assert_eq!(esc("<b>\"&"), "&lt;b&gt;&quot;&amp;");
    }
}
