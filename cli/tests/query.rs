//! Trade query building and rate-limit header tests (no network).

use std::collections::HashMap;
use wrayclast::parse_item;
use wrayclast::trade::{build_query, limit_wait, parse_selectors, select_stats, trade_url};

fn fixture(name: &str) -> wrayclast::Item {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    parse_item(&std::fs::read_to_string(path).unwrap()).unwrap()
}

// Catches: the default selection (pseudos that exist, no individual mods that feed them) and
// the "10% toward the worse side" minimums.
#[test]
fn helmet_default_query() {
    let item = fixture("rage_star_helmet.txt");
    let stats = select_stats(&item, None).unwrap();
    let got: Vec<(&str, Option<f64>)> =
        stats.iter().map(|s| (s.trade_id.as_str(), s.min)).collect();
    assert_eq!(
        got,
        vec![
            ("pseudo.pseudo_total_elemental_resistance", Some(5.0)),
            ("pseudo.pseudo_total_life", Some(9.0)),
            ("pseudo.pseudo_total_mana", Some(13.0)),
        ]
    );
    let body = build_query(&item, &stats, false).unwrap();
    assert_eq!(body["query"]["status"]["option"], "securable");
    assert_eq!(body["query"]["type"], "Wrapped Greathelm");
    assert!(body["query"].get("name").is_none());
    assert_eq!(
        body["query"]["filters"]["type_filters"]["filters"]["rarity"]["option"],
        "nonunique"
    );
    assert_eq!(
        body["query"]["stats"][0]["filters"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(body["sort"]["price"], "asc");

    let all = build_query(&item, &stats, true).unwrap();
    assert_eq!(all["query"]["status"]["option"], "available");
}

// Catches: two affixes of the same stat searched as parts. The trade site only knows the sum,
// so a part's minimum matches much weaker items and the price comes out too low.
#[test]
fn same_stat_affixes_are_searched_as_their_sum() {
    let item = fixture("rare_focus_hybrid_advanced.txt");
    let mods: Vec<(&str, &[u32])> =
        item.mods.iter().map(|m| (m.text.as_str(), m.tiers.as_slice())).collect();
    assert_eq!(
        mods,
        vec![
            ("73% increased Energy Shield", &[5, 4][..]),
            ("+40 to maximum Mana", &[4, 10][..]),
            ("24(20-24)% increased Critical Spell Damage Bonus", &[3][..]),
        ]
    );
    let sel = parse_selectors("0,1,pseudo_total_mana").unwrap();
    let mins: Vec<Option<f64>> =
        select_stats(&item, Some(&sel)).unwrap().iter().map(|s| s.min).collect();
    assert_eq!(mins, vec![Some(65.0), Some(36.0), Some(36.0)]);
}

// Catches: --select parsing (indexes and short pseudo ids) and decimal rounding toward worse.
#[test]
fn explicit_selection() {
    let item = fixture("rage_star_helmet.txt");
    let sel = parse_selectors("0,5,pseudo_total_life").unwrap();
    let stats = select_stats(&item, Some(&sel)).unwrap();
    assert_eq!(stats[0].trade_id, "explicit.stat_1062208444");
    assert_eq!(stats[0].min, Some(27.0)); // 31 - 3.1 = 27.9 -> 27
    assert_eq!(stats[1].min, Some(1.71)); // 1.9 - 0.19 = 1.71, two decimals under 2.3
    assert_eq!(stats[2].trade_id, "pseudo.pseudo_total_life");
    assert!(select_stats(&item, Some(&parse_selectors("42").unwrap())).is_err());
    assert!(parse_selectors("bogus").is_err());
}

// Catches: tier filter for the default selection (only T1/T2 explicit-like mods).
#[test]
fn crossbow_default_selects_top_tiers() {
    let item = fixture("rare_crossbow_all_kinds_advanced.txt");
    let stats = select_stats(&item, None).unwrap();
    let idx: Vec<usize> = stats.iter().filter_map(|s| s.mod_index).collect();
    // A weapon is searched by total DPS: added lightning (5) and attack speed (10)
    // are already in it; mana leech (8) is local but not damage, so it stays.
    assert_eq!(stats[0].trade_id, "weapon.dps");
    assert_eq!(stats[0].min, Some(500.0)); // 555.7 - 10%
    assert_eq!(idx, vec![7, 8]);
    let body = build_query(&item, &stats, false).unwrap();
    assert_eq!(body["query"]["filters"]["equipment_filters"]["filters"]["dps"]["min"], 500.0);
    assert!(body["query"]["stats"][0]["filters"]
        .as_array()
        .unwrap()
        .iter()
        .all(|f| !f["id"].as_str().unwrap().starts_with("weapon.")));

    // Ranges clamp the minimum: 141.5 - 10% = 127.35 -> 127, above the range minimum 120.
    let explicit = select_stats(&item, Some(&parse_selectors("5").unwrap())).unwrap();
    assert_eq!(explicit[0].min, Some(127.0));
}

// Catches: uniques searched by name and type without the nonunique rarity filter.
#[test]
fn unique_query_uses_name() {
    let item = fixture("unique_focus_advanced.txt");
    let body = build_query(&item, &[], false).unwrap();
    assert_eq!(body["query"]["name"], "The Eternal Spark");
    assert_eq!(body["query"]["type"], "Crystal Focus");
    assert!(body["query"]["filters"].get("type_filters").is_none());
}

#[test]
fn trade_url_encodes_league() {
    assert_eq!(
        trade_url("Conquerors of Wraeclast", "abc123"),
        "https://www.pathofexile.com/trade2/search/poe2/Conquerors%20of%20Wraeclast/abc123"
    );
}

// Catches: ignoring rate-limit state (we must stop when a window is full or a penalty is active).
#[test]
fn rate_limit_headers() {
    let headers = |pairs: &[(&str, &str)]| {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |name: &str| map.get(name).cloned()
    };
    let room = headers(&[
        ("x-rate-limit-rules", "Ip"),
        ("x-rate-limit-ip", "8:10:60,15:60:300"),
        ("x-rate-limit-ip-state", "1:10:0,1:60:0"),
    ]);
    assert_eq!(limit_wait(room), 0);
    let full = headers(&[
        ("x-rate-limit-rules", "Account,Ip"),
        ("x-rate-limit-account", "3:5:60"),
        ("x-rate-limit-account-state", "1:5:0"),
        ("x-rate-limit-ip", "8:10:60,15:60:300"),
        ("x-rate-limit-ip-state", "2:10:0,15:60:0"),
    ]);
    assert_eq!(limit_wait(full), 60);
    let penalty = headers(&[
        ("x-rate-limit-rules", "Ip"),
        ("x-rate-limit-ip", "8:10:60"),
        ("x-rate-limit-ip-state", "9:10:42"),
    ]);
    assert_eq!(limit_wait(penalty), 42);
    assert_eq!(limit_wait(|_: &str| None), 0);
}
