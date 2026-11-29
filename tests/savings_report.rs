use mcp_repo_mind::memory::SavingsRow;
use mcp_repo_mind::savings::{Group, NOTHING_RECORDED, Totals, render_json, render_text};
use serde_json::Value;

fn row(day: &str, tool: &str, numbers: [u64; 4]) -> SavingsRow {
    SavingsRow {
        day: day.to_string(),
        tool: tool.to_string(),
        calls: numbers[0],
        baseline_tokens: numbers[1],
        output_tokens: numbers[2],
        saved_tokens: numbers[3],
    }
}

fn sample() -> Vec<SavingsRow> {
    vec![
        row("2026-07-01", "get_repo_map", [2, 1500, 300, 1200]),
        row("2026-07-01", "find_references", [1, 40, 90, 0]),
        row("2026-07-02", "get_repo_map", [1, 1000, 250, 750]),
        row("2026-07-02", "read_symbol_source", [3, 900, 150, 750]),
    ]
}

#[test]
fn by_tool_puts_the_biggest_saver_first() {
    let expected = "\
Estimated token savings by tool, compared with reading the covered files whole:
Tool                 Calls    Baseline      Output       Saved  Saved%
get_repo_map             3        2500         550        1950   78.0%
read_symbol_source       3         900         150         750   83.3%
find_references          1          40          90           0    0.0%
Total                    7        3440         790        2700   78.5%
";
    assert_eq!(render_text(&sample(), Group::Tool), expected);
}

#[test]
fn by_day_lists_days_in_order() {
    let expected = "\
Estimated token savings by day, compared with reading the covered files whole:
Day          Calls    Baseline      Output       Saved  Saved%
2026-07-01       3        1540         390        1200   77.9%
2026-07-02       4        1900         400        1500   78.9%
Total            7        3440         790        2700   78.5%
";
    assert_eq!(render_text(&sample(), Group::Day), expected);
}

#[test]
fn json_has_rows_and_a_total() {
    let report: Value = serde_json::from_str(&render_json(&sample(), Group::Tool)).unwrap();
    assert_eq!(report["group"], "tool");
    let names: Vec<&str> = report["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["get_repo_map", "read_symbol_source", "find_references"]
    );
    let first = &report["rows"][0];
    assert_eq!(first["calls"], 3);
    assert_eq!(first["baseline_tokens"], 2500);
    assert_eq!(first["output_tokens"], 550);
    assert_eq!(first["saved_tokens"], 1950);
    assert_eq!(first["saved_percent"], 78.0);
    assert_eq!(report["total"]["saved_tokens"], 2700);
    assert_eq!(report["total"]["saved_percent"], 78.5);

    let days: Value = serde_json::from_str(&render_json(&sample(), Group::Day)).unwrap();
    assert_eq!(days["group"], "day");
    assert_eq!(days["rows"][1]["name"], "2026-07-02");
}

#[test]
fn an_empty_ledger_has_a_message_and_empty_json() {
    assert_eq!(render_text(&[], Group::Tool), NOTHING_RECORDED);
    let report: Value = serde_json::from_str(&render_json(&[], Group::Day)).unwrap();
    assert_eq!(report["rows"].as_array().map(Vec::len), Some(0));
    assert_eq!(report["total"]["calls"], 0);
    assert_eq!(report["total"]["saved_percent"], 0.0);
}

#[test]
fn percentages_round_half_up_and_are_capped() {
    let share = |saved, baseline| {
        Totals {
            saved_tokens: saved,
            baseline_tokens: baseline,
            ..Totals::default()
        }
        .saved_permille()
    };
    assert_eq!(share(1, 2000), 1);
    assert_eq!(share(1, 2001), 0);
    assert_eq!(share(5, 0), 0);
    assert_eq!(share(9, 4), 1000);
}
