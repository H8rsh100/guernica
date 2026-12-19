//! Single-file HTML report: the `--html` renderer.
//!
//! ## Why this exists
//!
//! A debt report is read by people who will not run `cargo`, so `debt --html`
//! emits one self-contained document: no CDN, no fonts fetched over the
//! network, no build step, no npm. Open it offline in five years and it still
//! renders, which is the same bar the rest of this workspace is held to.
//!
//! ## Ground rules
//!
//! - **Zero dependencies beyond what the CLI already links.** The stylesheet
//!   lives in `web/base.css` and is compiled in with `include_str!`, so the
//!   binary cannot ship a report that fails to load its own CSS.
//! - **The renderer never invents a number.** Every value on the page comes
//!   from `DebtReport`, which came from `report_for_repo`, which came from a
//!   scan. If the engine did not score an asset, the page shows it under
//!   "gaps" instead of quietly omitting it.
//! - **`<` is escaped in the embedded JSON payload**, because a report whose
//!   data can break out of its own `<script>` tag is an injection surface.
//!
//! The visual language is deliberately not a dashboard template: hard rules,
//! no rounded corners, no drop shadows with blur, one alarm colour. It should
//! read like a printed balance sheet that got wired to a terminal.

use std::time::{SystemTime, UNIX_EPOCH};

use guernica_debt::inference::Confidence;
use guernica_debt::{DebtReport, QuantumDebt};

/// The design system, compiled into the binary so the report is self-contained.
const BASE_CSS: &str = include_str!("../web/base.css");
/// Styles and behaviour for the Mosca horizon race (section 02).
const HORIZON_CSS: &str = include_str!("../web/horizon.css");
const HORIZON_JS: &str = include_str!("../web/horizon.js");
/// Styles and behaviour for the cipher lattice and its inspector (section 04).
const LATTICE_CSS: &str = include_str!("../web/lattice.css");
const LATTICE_JS: &str = include_str!("../web/lattice.js");
/// The oracle gate circuit (section 02).
const GATE_CSS: &str = include_str!("../web/gate.css");
const GATE_JS: &str = include_str!("../web/gate.js");
/// The command palette overlay (Cmd+K / Ctrl+K).
const PALETTE_CSS: &str = include_str!("../web/palette.css");
const PALETTE_JS: &str = include_str!("../web/palette.js");

/// Render the whole report as one HTML document.
pub fn render(report: &DebtReport, path: &str) -> String {
    let mut out = String::with_capacity(16 * 1024);

    out.push_str("<!doctype html>\n<html lang=\"en\">\n<head>\n");
    out.push_str("<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str("<meta name=\"generator\" content=\"guernica debt --html\">\n");
    out.push_str("<title>GUERNICA // quantum debt balance sheet</title>\n");
    out.push_str("<style>\n");
    out.push_str(BASE_CSS);
    out.push('\n');
    out.push_str(HORIZON_CSS);
    out.push('\n');
    out.push_str(LATTICE_CSS);
    out.push('\n');
    out.push_str(GATE_CSS);
    out.push('\n');
    out.push_str(PALETTE_CSS);
    out.push_str("\n</style>\n</head>\n<body>\n");

    out.push_str("<div class=\"scanlines\" aria-hidden=\"true\"></div>\n");
    out.push_str("<aside class=\"rail\" aria-hidden=\"true\">\n");
    out.push_str("  <span class=\"rail__mark\">GUERNICA <b>//</b> DEBT</span>\n");
    out.push_str(&format!(
        "  <span class=\"rail__tick\">{} assets</span>\n",
        report.assets.len()
    ));
    out.push_str("</aside>\n");

    push_masthead(&mut out, report, path);
    push_readout(&mut out, report);
    push_gate(&mut out, report);
    push_horizon(&mut out, report);
    push_lattice(&mut out, report);
    push_ledger(&mut out, report);
    push_gaps(&mut out, report);
    push_foot(&mut out, report);

    // The data payload for the interactive layers. Escaped so a repository
    // path containing "</script>" cannot escape this element.
    let payload = serde_json::to_string(report).unwrap_or_else(|_| "{}".to_string());
    out.push_str("<script type=\"application/json\" id=\"debt-report\">");
    out.push_str(&payload.replace('<', "\\u003c"));
    out.push_str("</script>\n");
    out.push_str("<script>\n");
    out.push_str(HORIZON_JS);
    out.push_str("\n</script>\n<script>\n");
    out.push_str(GATE_JS);
    out.push_str("\n</script>\n<script>\n");
    out.push_str(LATTICE_JS);
    out.push_str("\n</script>\n<script>\n");
    out.push_str(PALETTE_JS);
    out.push_str("\n</script>\n</body>\n</html>\n");
    out
}
/// Masthead: what this document is, where it came from, and when.
fn push_masthead(out: &mut String, report: &DebtReport, path: &str) {
    out.push_str("<header class=\"masthead\">\n");
    out.push_str("  <div class=\"masthead__kicker\">\n");
    out.push_str("    <span class=\"chip chip--ochre\">quantum debt</span>\n");
    out.push_str("    <span aria-hidden=\"true\">/</span>\n");
    out.push_str(&format!(
        "    <span>scenario: Y = {} yr &middot; Z = {} yr</span>\n",
        yrs(report.migration_years),
        yrs(report.crqc_years)
    ));
    out.push_str("    <span aria-hidden=\"true\">/</span>\n");
    out.push_str(&format!("    <span>generated {}</span>\n", stamp()));
    out.push_str("  </div>\n");
    out.push_str("  <h1 class=\"masthead__title\">Balance Sheet</h1>\n");
    out.push_str(&format!(
        "  <p class=\"masthead__sub\">Repository under audit: <span class=\"masthead__path\">{}</span>. \
         Every figure below was computed from a scan of that tree. Nothing here was typed in by hand, \
         and nothing the engine could not decide is presented as decided.</p>\n",
        escape(path)
    ));
    out.push_str("</header>\n");
}

/// The four numbers a reader needs before they scroll.
fn push_readout(out: &mut String, report: &DebtReport) {
    let exposed = report.exposed().count();
    let unscored = report.unscored().count();
    let exposure = report.total_exposure_asset_years();

    out.push_str("<section class=\"section\" id=\"sec-exposure\">\n");
    out.push_str("  <div class=\"section__head\">\n");
    out.push_str("    <span class=\"section__no\">01</span>\n");
    out.push_str("    <h2 class=\"section__title\">Exposure</h2>\n");
    out.push_str("    <span class=\"section__rule\"></span>\n");
    out.push_str("    <span class=\"section__note\">X + Y &gt; Z</span>\n");
    out.push_str("  </div>\n");
    out.push_str("  <div class=\"readout\">\n");

    let exposure_class = if exposed > 0 {
        "stat--alarm"
    } else {
        "stat--clear"
    };
    stat(
        out,
        exposure_class,
        "assets exposed",
        &exposed.to_string(),
        &format!("of {} scored", report.assets.len() - unscored),
    );
    stat(
        out,
        "stat--unknown",
        "unscored gaps",
        &unscored.to_string(),
        "refused, not dropped",
    );
    stat(
        out,
        if exposure > 0.0 {
            "stat--alarm"
        } else {
            "stat--clear"
        },
        "total exposure",
        &fmt(exposure),
        "asset-years past Z",
    );
    stat(
        out,
        "stat--ochre",
        "migration window",
        &yrs(report.migration_years),
        &format!("years before CRQC at {}", yrs(report.crqc_years)),
    );

    out.push_str("  </div>\n</section>\n");
}

fn stat(out: &mut String, class: &str, label: &str, value: &str, unit: &str) {
    out.push_str(&format!("    <div class=\"stat {class}\">\n"));
    out.push_str(&format!(
        "      <span class=\"stat__label\">{label}</span>\n"
    ));
    out.push_str(&format!(
        "      <strong class=\"stat__value\">{value}</strong>\n"
    ));
    out.push_str(&format!("      <span class=\"stat__unit\">{unit}</span>\n"));
    out.push_str("    </div>\n");
}

/// Section 02: the oracle gate.
///
/// Agents propose, oracles judge, all or nothing. The circuit is drawn from
/// the report's own counts, and the renderer refuses to draw it if the three
/// exit rails do not add up to the source, because a diagram that does not
/// reconcile is worse than no diagram.
fn push_gate(out: &mut String, report: &DebtReport) {
    let total = report.assets.len();
    let exposed = report.exposed().count();
    let blocked = report.unscored().count();
    let within = total - exposed - blocked;

    out.push_str("<section class=\"section\" id=\"sec-gate\">\n");
    out.push_str("  <div class=\"section__head\">\n");
    out.push_str("    <span class=\"section__no\">02</span>\n");
    out.push_str("    <h2 class=\"section__title\">Oracle Gate</h2>\n");
    out.push_str("    <span class=\"section__rule\"></span>\n");
    out.push_str("    <span class=\"section__note\">all or nothing</span>\n");
    out.push_str("  </div>\n");
    out.push_str("  <div class=\"gate\" id=\"gate\">\n");
    out.push_str(
        "    <noscript><div class=\"gate-empty\">the circuit needs JavaScript; \
         the counts below are the same numbers as text</div></noscript>\n",
    );
    out.push_str("  </div>\n");

    // The counts are rendered here, not only drawn by gate.js, so the
    // summary survives with scripting off and cannot disagree with it.
    out.push_str("  <p class=\"gate-note\">Gate 1 stops <b>");
    out.push_str(&format!(
        "{} asset{}</b> that never produced a data lifetime, so they are \
         recorded as unknown rather than scored as safe. Gate 2 applies \
         Mosca's inequality to the rest: <b>{} exposed</b>, <b>{} within \
         window</b>.</p>\n",
        blocked,
        if blocked == 1 { "" } else { "s" },
        exposed,
        within
    ));
    out.push_str("</section>\n");
}

/// Section 03: the Mosca horizon race.
///
/// The geometry is drawn in `web/horizon.js` from the same JSON payload the
/// rest of the page reads, so the chart cannot drift from the table. This
/// function only lays out the frame and states the rule being drawn.
fn push_horizon(out: &mut String, report: &DebtReport) {
    out.push_str("<section class=\"section\" id=\"sec-horizon\">\n");
    out.push_str("  <div class=\"section__head\">\n");
    out.push_str("    <span class=\"section__no\">03</span>\n");
    out.push_str("    <h2 class=\"section__title\">Horizon Race</h2>\n");
    out.push_str("    <span class=\"section__rule\"></span>\n");
    out.push_str("    <span class=\"section__note\">X + Y vs Z</span>\n");
    out.push_str("  </div>\n");
    out.push_str("  <div class=\"horizon\" id=\"horizon\">\n");
    out.push_str(
        "    <noscript><div class=\"horizon__empty\">the race needs JavaScript; \
         the ledger below carries the same numbers as text</div></noscript>\n",
    );
    out.push_str("  </div>\n");
    out.push_str("  <div class=\"hz-legend\">\n");
    out.push_str(
        "    <span><i class=\"hz-key hz-key--exposed\"></i>X + Y crosses Z: exposed</span>\n",
    );
    out.push_str(
        "    <span><i class=\"hz-key hz-key--safe\"></i>stops short of Z: within window</span>\n",
    );
    out.push_str("    <span><i class=\"hz-key hz-key--wall\"></i>CRQC arrival, Z</span>\n");
    out.push_str(
        "    <span><i class=\"hz-key hz-key--unknown\"></i>no X inferred: not run</span>\n",
    );
    out.push_str("  </div>\n");
    out.push_str(&format!(
        "  <p class=\"horizon__note\">Ran {} of {} assets against a CRQC at year {} \
         with a {} year migration window; {} held back for lack of an inferred data \
         lifetime.</p>\n",
        report.assets.len() - report.unscored().count(),
        report.assets.len(),
        fmt(report.crqc_years),
        fmt(report.migration_years),
        report.unscored().count()
    ));
    out.push_str("</section>\n");
}

/// Section 03: the cipher lattice and its keyboard inspector.
///
/// Tiles and inspector are built by `web/lattice.js` from the same payload
/// the horizon reads, so the tile, the chart and the table can never
/// disagree about an asset. This function supplies the frame and the
/// keyboard legend, which stay readable without JavaScript.
fn push_lattice(out: &mut String, report: &DebtReport) {
    out.push_str("<section class=\"section\" id=\"sec-lattice\">\n");
    out.push_str("  <div class=\"section__head\">\n");
    out.push_str("    <span class=\"section__no\">04</span>\n");
    out.push_str("    <h2 class=\"section__title\">Cipher Lattice</h2>\n");
    out.push_str("    <span class=\"section__rule\"></span>\n");
    out.push_str(&format!(
        "    <span class=\"section__note\">{} cell{}</span>\n",
        report.assets.len(),
        if report.assets.len() == 1 { "" } else { "s" }
    ));
    out.push_str("  </div>\n");
    out.push_str("  <div class=\"lattice\" id=\"lattice\">\n");
    out.push_str(
        "    <noscript><div class=\"lat-empty\">the lattice needs JavaScript; \
         the ledger below carries the same numbers as text</div></noscript>\n",
    );
    out.push_str("  </div>\n");
    out.push_str(
        "  <div class=\"lat-inspector\" id=\"lattice-inspector\" aria-live=\"polite\"></div>\n",
    );
    out.push_str("</section>\n");
}

/// The ledger: one row per asset, worst exposure first, gaps last.
fn push_ledger(out: &mut String, report: &DebtReport) {
    out.push_str("<section class=\"section\" id=\"sec-ledger\">\n");
    out.push_str("  <div class=\"section__head\">\n");
    out.push_str("    <span class=\"section__no\">05</span>\n");
    out.push_str("    <h2 class=\"section__title\">Asset Ledger</h2>\n");
    out.push_str("    <span class=\"section__rule\"></span>\n");
    out.push_str("    <span class=\"section__note\">worst first</span>\n");
    out.push_str("  </div>\n");
    out.push_str("  <div class=\"ledger-wrap\">\n");
    out.push_str("    <table class=\"ledger\">\n");
    out.push_str("      <thead><tr>\n");
    out.push_str(
        "        <th>Asset</th><th>Algorithm</th><th>X (yr)</th>\
                  <th>Confidence</th><th class=\"ledger__num\">Margin (yr)</th><th>Verdict</th>\n",
    );
    out.push_str("      </tr></thead>\n      <tbody>\n");

    // Exposed assets carry a positive margin, so sorting by margin descending
    // puts the migration priority order on the page without a second pass.
    let mut rows: Vec<&QuantumDebt> = report.assets.iter().collect();
    rows.sort_by(|a, b| {
        margin_of(b)
            .partial_cmp(&margin_of(a))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let empty = rows.is_empty();

    for d in rows {
        let x = d
            .inference
            .lifetime_years
            .map(yrs)
            .unwrap_or_else(|| "-".to_string());
        let conf_class = match d.inference.confidence {
            Confidence::Unknown => "chip--unknown",
            Confidence::Low | Confidence::Medium => "chip--ochre",
            Confidence::High => "chip--clear",
        };
        let conf_label = match d.inference.confidence {
            Confidence::Unknown => "unknown",
            Confidence::Low => "low",
            Confidence::Medium => "medium",
            Confidence::High => "high",
        };

        out.push_str("        <tr>\n");
        out.push_str(&format!(
            "          <td class=\"ledger__asset\">{}</td>\n",
            escape(&d.asset)
        ));
        out.push_str(&format!(
            "          <td class=\"ledger__algo\">{}</td>\n",
            escape(&d.algorithm)
        ));
        out.push_str(&format!("          <td>{x}</td>\n"));
        out.push_str(&format!(
            "          <td><span class=\"chip {conf_class}\">{conf_label}</span></td>\n"
        ));

        match d.verdict {
            Some(v) if v.exposed => {
                out.push_str(&format!(
                    "          <td class=\"ledger__num ledger__margin--exposed\">+{}</td>\n",
                    fmt(v.margin_years)
                ));
                out.push_str(
                    "          <td><span class=\"chip chip--alarm\">exposed</span></td>\n",
                );
            }
            Some(v) => {
                out.push_str(&format!(
                    "          <td class=\"ledger__num ledger__margin--safe\">-{}</td>\n",
                    fmt(-v.margin_years)
                ));
                out.push_str(
                    "          <td><span class=\"chip chip--clear\">within Z</span></td>\n",
                );
            }
            None => {
                out.push_str("          <td class=\"ledger__num ledger__empty\">n/a</td>\n");
                out.push_str(
                    "          <td><span class=\"chip chip--unknown\">no verdict</span></td>\n",
                );
            }
        }
        out.push_str("        </tr>\n");
    }

    if empty {
        out.push_str(
            "        <tr><td colspan=\"6\" class=\"ledger__empty\">the scan found no crypto assets</td></tr>\n",
        );
    }

    out.push_str("      </tbody>\n    </table>\n  </div>\n</section>\n");
}

/// Gaps: assets the engine refused to score, with the evidence it did find.
///
/// These are the most honest part of the report and get their own section
/// rather than being folded into a footnote.
fn push_gaps(out: &mut String, report: &DebtReport) {
    let gaps: Vec<&QuantumDebt> = report.unscored().collect();

    out.push_str("<section class=\"section\" id=\"sec-unscored\">\n");
    out.push_str("  <div class=\"section__head\">\n");
    out.push_str("    <span class=\"section__no\">06</span>\n");
    out.push_str("    <h2 class=\"section__title\">Unscored</h2>\n");
    out.push_str("    <span class=\"section__rule\"></span>\n");
    out.push_str(&format!(
        "    <span class=\"section__note\">{} gap{}</span>\n",
        gaps.len(),
        if gaps.len() == 1 { "" } else { "s" }
    ));
    out.push_str("  </div>\n");

    if gaps.is_empty() {
        out.push_str("  <div class=\"none\">every asset carried a scoreable inference</div>\n");
    } else {
        out.push_str("  <div class=\"gaps\">\n");
        for d in gaps {
            out.push_str("    <article class=\"gap\">\n");
            out.push_str(&format!(
                "      <div class=\"gap__name\">{}</div>\n",
                escape(&d.asset)
            ));
            out.push_str(&format!(
                "      <div class=\"gap__why\">{} &middot; {}</div>\n",
                escape(&d.algorithm),
                escape(&d.inference.subject)
            ));
            out.push_str(&format!(
                "      <span class=\"gap__evidence\">{}</span>\n",
                escape(&d.inference.evidence)
            ));
            out.push_str("    </article>\n");
        }
        out.push_str("  </div>\n");
    }

    out.push_str("</section>\n");
}

fn push_foot(out: &mut String, report: &DebtReport) {
    out.push_str("<footer class=\"foot\" id=\"sec-foot\">\n");
    out.push_str(
        "  <span>rendered by <b>guernica debt --html</b> from a scan, never asserted</span>\n",
    );
    out.push_str(&format!(
        "  <span>{} assets &middot; {} exposed &middot; {} unscored</span>\n",
        report.assets.len(),
        report.exposed().count(),
        report.unscored().count()
    ));
    out.push_str("</footer>\n");
}

/// Positive margin if exposed, negative if safe, `-inf` when unscored so
/// gaps sink to the bottom of the sort. Only used for ordering.
fn margin_of(d: &QuantumDebt) -> f64 {
    d.verdict.map_or(f64::NEG_INFINITY, |v| v.margin_years)
}

/// Compact year formatting: whole numbers stay whole, fractions keep digits.
fn yrs(v: f64) -> String {
    fmt(v)
}

/// Format a year count without trailing zero noise.
fn fmt(v: f64) -> String {
    // `v == v.trunc()` would be a float equality comparison, which clippy
    // rightly rejects; ask for whole-ness through an epsilon instead.
    let whole = v.abs() < 1e15 && (v - v.trunc()).abs() < 1e-9;
    if whole {
        format!("{}", v as i64)
    } else {
        let s = format!("{v:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// HTML-escape text destined for an element or attribute.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

/// UTC generation stamp, second resolution.
fn stamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let rem = secs % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02} UTC",
        rem / 3600,
        (rem % 3600) / 60
    )
}

/// Days since the Unix epoch → (year, month, day).
///
/// The shift-based civil-from-days conversion rather than naive division by
/// 365, because the naive version drifts on leap years and a report that
/// prints the wrong date is a report that cannot be trusted about anything.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { y + 1 } else { y }, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use guernica_debt::inference::Inference;

    fn sample() -> DebtReport {
        DebtReport::score(
            vec![
                QuantumDebt {
                    asset: "health records <script>alert(1)</script>".to_string(),
                    algorithm: "RSA-2048".to_string(),
                    inference: Inference {
                        subject: "health records".to_string(),
                        lifetime_years: Some(30.0),
                        confidence: Confidence::High,
                        evidence: "retention_years: 30 in audit.toml:12".to_string(),
                    },
                    verdict: None,
                },
                QuantumDebt {
                    asset: "mystery blob".to_string(),
                    algorithm: "unknown".to_string(),
                    inference: Inference {
                        subject: "mystery blob".to_string(),
                        lifetime_years: None,
                        confidence: Confidence::Unknown,
                        evidence: "no retention key matched".to_string(),
                    },
                    verdict: None,
                },
            ],
            7.0,
            10.0,
        )
    }

    #[test]
    fn renders_a_complete_document() {
        let html = render(&sample(), "fixtures/demo-app");
        assert!(html.starts_with("<!doctype html>"));
        assert!(html.ends_with("</html>\n"));
        assert!(html.contains("Balance Sheet"));
        assert!(html.contains("fixtures/demo-app"));
        // The stylesheet is compiled in, not linked.
        assert!(html.contains("--alarm: #e04a3a"));
    }

    #[test]
    fn hostile_repository_data_cannot_escape_the_document() {
        let html = render(&sample(), "fixtures/demo-app");
        // The raw script tag from the asset name must not survive.
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        // The JSON payload escapes '<' too, or "</script>" in a path would
        // terminate the data element early.
        assert!(!html.contains("</script>alert"));
    }

    #[test]
    fn unscored_assets_stay_visible_in_their_own_section() {
        let html = render(&sample(), "fixtures/demo-app");
        assert!(html.contains("mystery blob"));
        assert!(html.contains("no retention key matched"));
        assert!(html.contains("1 gap"));
    }

    #[test]
    fn no_external_resources_are_referenced() {
        let html = render(&sample(), "fixtures/demo-app");
        assert!(!html.contains("<link"), "no linked stylesheet");
        assert!(!html.contains("src="), "no script or image source");
        assert!(!html.contains("@import"), "no CSS import");
        assert!(!html.contains("fetch("), "no runtime fetch");
        assert!(!html.contains("url(http"), "no remote CSS url()");
        assert!(!html.contains("https://"));
        // The single absolute URI allowed is the SVG namespace identifier,
        // which the browser resolves locally and never requests.
        let without_ns = html.replace("http://www.w3.org/2000/svg", "");
        assert!(
            !without_ns.contains("http"),
            "only the SVG namespace remains"
        );
    }

    #[test]
    fn horizon_section_is_frame_and_script_not_a_claim() {
        let html = render(&sample(), "fixtures/demo-app");
        assert!(html.contains("Horizon Race"));
        assert!(html.contains("X + Y vs Z"));
        assert!(html.contains("id=\"horizon\""));
        // The chart script and its hazard pattern are compiled in.
        assert!(html.contains("hz-hazard"));
        assert!(html.contains("createElementNS"));
        // Never a blank box when scripting is off.
        assert!(html.contains("<noscript>"));
    }

    #[test]
    fn lattice_section_ships_tiles_inspector_and_keys() {
        let html = render(&sample(), "fixtures/demo-app");
        assert!(html.contains("Cipher Lattice"));
        assert!(html.contains("id=\"lattice\""));
        assert!(html.contains("id=\"lattice-inspector\""));
        // The inspector prints the arithmetic, not just a coloured verdict.
        assert!(html.contains("X + Y = "));
        // Keyboard control is documented on the page, not only in the code.
        assert!(html.contains("focus the filter"));
        // Sections are numbered in order and nothing is skipped.
        for n in ["01", "02", "03", "04", "05", "06"] {
            assert!(html.contains(&format!("section__no\">{n}")), "missing {n}");
        }
        assert!(!html.contains("section__no\">07"), "no phantom section");
        // Every section the palette can jump to must actually exist.
        for id in [
            "sec-exposure",
            "sec-gate",
            "sec-horizon",
            "sec-lattice",
            "sec-ledger",
            "sec-unscored",
            "sec-foot",
        ] {
            assert!(html.contains(&format!("id=\"{id}\"")), "missing {id}");
        }
    }

    #[test]
    fn oracle_gate_section_ships_a_reconciling_circuit() {
        let html = render(&sample(), "fixtures/demo-app");
        assert!(html.contains("Oracle Gate"));
        assert!(html.contains("id=\"gate\""));
        assert!(html.contains("all or nothing"));
        // Both gates are named on the page, not just drawn.
        assert!(html.contains("gate 1"));
        assert!(html.contains("gate 2"));
        assert!(html.contains("mosca inequality"));
        assert!(html.contains("createElementNS"));
    }

    #[test]
    fn command_palette_is_wired_and_scoped_to_this_document() {
        let html = render(&sample(), "fixtures/demo-app");
        assert!(html.contains("pal-trigger"));
        assert!(html.contains("Command palette"));
        assert!(html.contains("Copy report JSON"));
        assert!(html.contains("Show only exposed assets"));
        // It declares itself as a modal dialog rather than a floating div,
        // and it traps focus while open.
        assert!(html.contains("aria-modal"));
        assert!(html.contains("pal-overlay"));
        assert!(html.contains("focus trap") || html.contains("Tab"));
        // Cmd+K and Ctrl+K are both bound, since the report is read on
        // machines we will never see.
        assert!(html.contains("metaKey"));
        assert!(html.contains("ctrlKey"));
    }

    #[test]
    fn year_formatting_drops_trailing_zero_noise() {
        assert_eq!(fmt(30.0), "30");
        assert_eq!(fmt(0.01), "0.01");
        assert_eq!(fmt(7.5), "7.5");
        assert_eq!(fmt(-3.0), "-3");
    }

    #[test]
    fn exposed_assets_sort_above_safe_ones() {
        let report = DebtReport::score(
            vec![
                QuantumDebt {
                    asset: "safe".to_string(),
                    algorithm: "ECDSA P-256".to_string(),
                    inference: Inference {
                        subject: "safe".to_string(),
                        lifetime_years: Some(0.5),
                        confidence: Confidence::High,
                        evidence: "ttl_days: 180".to_string(),
                    },
                    verdict: None,
                },
                QuantumDebt {
                    asset: "hot".to_string(),
                    algorithm: "RSA-4096".to_string(),
                    inference: Inference {
                        subject: "hot".to_string(),
                        lifetime_years: Some(40.0),
                        confidence: Confidence::High,
                        evidence: "retention_years: 40".to_string(),
                    },
                    verdict: None,
                },
            ],
            7.0,
            10.0,
        );
        let html = render(&report, "fixtures/demo-app");
        // Anchor on the table cell, not the bare word: "--line-hot" in the
        // compiled stylesheet would otherwise match first.
        let hot = html.find("ledger__asset\">hot<").unwrap_or(0);
        let safe = html.find("ledger__asset\">safe<").unwrap_or(0);
        assert!(hot > 0 && safe > 0, "both rows must be in the ledger");
        assert!(
            hot < safe,
            "exposed asset must be listed before the safe one"
        );
    }

    #[test]
    fn scenario_is_taken_from_the_report_not_recomputed() {
        let report = DebtReport::score(vec![], 3.0, 12.0);
        let html = render(&report, "x");
        assert!(html.contains("Y = 3 yr"));
        assert!(html.contains("Z = 12 yr"));
        // The page must echo the inputs the caller supplied, not re-derive them.
        assert_eq!(report.migration_years, 3.0);
        assert_eq!(report.crqc_years, 12.0);
    }

    #[test]
    fn civil_date_conversion_is_correct() {
        // Oracle: the Unix epoch is 1970-01-01, and 10957 days later is
        // 2000-01-01 (30 years, 7 of them leap: 1972..1996). Checked against
        // a known constant rather than against this function itself.
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(10_957), (2000, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        // A leap-day edge: 2024-02-29 is 19782 days after the epoch
        // (verified against Python's datetime, not against this function).
        assert_eq!(civil_from_days(19_782), (2024, 2, 29));
        // And the day after it is not skipped.
        assert_eq!(civil_from_days(19_783), (2024, 3, 1));
    }
}
