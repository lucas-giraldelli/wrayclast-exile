//! Stat line matching: a port of Exiled Exchange 2's `stat-translations.ts`.
//!
//! A stat line such as `Adds 5(1-5) to 82(62-89) Lightning Damage` is turned into
//! placeholder strings (`Adds # to # Lightning Damage`, then variants that keep some
//! numbers literal) and looked up in the matcher index built from `stats.ndjson`.

use crate::data::{db, test_category, Entry, Matcher, Stat, StatGroup};
use regex::Regex;
use std::sync::OnceLock;

const UNSCALABLE_VALUE: &str = " \u{2014} Unscalable Value";

/// Which number positions stay literal, per count of numbers in the line (EE's PLACEHOLDER_MAP).
const PLACEHOLDER_MAP: &[&[&[usize]]] = &[
    &[&[]],
    &[&[0], &[]],
    &[&[0, 1], &[0], &[1], &[]],
    &[&[0, 1, 2], &[1, 2], &[0, 2], &[0, 1], &[2], &[1], &[0], &[]],
    &[
        &[0, 1, 2, 3],
        &[1, 2, 3],
        &[0, 2, 3],
        &[0, 1, 3],
        &[0, 1, 2],
        &[2, 3],
        &[1, 3],
        &[1, 2],
        &[0, 3],
        &[0, 2],
        &[0, 1],
        &[3],
        &[2],
        &[1],
        &[0],
        &[],
    ],
];

#[derive(Debug, Clone)]
pub struct Num {
    pub roll: f64,
    pub text: String,
    pub decimal: bool,
    pub bounds: Option<(f64, f64)>,
}

#[derive(Debug, Clone)]
pub struct Roll {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub dp: bool,
    pub legacy: bool,
    pub option: Option<f64>,
    pub unscalable: bool,
}

#[derive(Debug, Clone)]
pub struct ParsedStat {
    pub stat: Stat,
    pub matcher: Matcher,
    /// Numbers as they appear on the item (before `negate`).
    pub raw: Vec<Num>,
    pub roll: Option<Roll>,
}

pub struct Context<'a> {
    pub category: Option<&'a str>,
    pub rarity: Option<&'a str>,
    pub ref_name: Option<&'a str>,
}

fn number_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"([+-]?\d+(?:\.\d+)?)(?:\((.[^)\-]*)(?:-([^)]+))?\))?").expect("valid regex")
    })
}

/// Replace numbers (and their `(min-max)` ranges) with `#`, collecting them.
pub fn placeholderize(stat: &str) -> (String, Vec<Num>) {
    let text = stat.replace("()", "").replace("(...)", "");
    let re = number_re();
    let mut out = String::with_capacity(text.len());
    let mut nums = Vec::new();
    let mut copied = 0;
    let mut pos = 0;
    while pos < text.len() {
        let Some(caps) = re.captures_at(&text, pos) else {
            break;
        };
        let whole = caps.get(0).expect("match");
        // Emulate the JS lookbehind (?<!\d|\)) on the start of the number.
        let prev = text[..whole.start()].chars().last();
        if prev.is_some_and(|c| c.is_ascii_digit() || c == ')') {
            pos = whole.start() + 1;
            continue;
        }
        let roll_str = caps.get(1).expect("number").as_str();
        let min_s = caps.get(2).map(|m| m.as_str());
        let max_s = caps.get(3).map(|m| m.as_str()).or(min_s);
        let decimal = roll_str.contains('.')
            || min_s.is_some_and(|s| s.contains('.'))
            || max_s.is_some_and(|s| s.contains('.'));
        let roll: f64 = roll_str.parse().unwrap_or(0.0);
        let bounds = match (min_s, max_s) {
            (Some(a), Some(b)) => match (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
                (Ok(a), Ok(b)) => Some((a, b)),
                _ => None,
            },
            _ => None,
        };
        out.push_str(&text[copied..whole.start()]);
        if min_s.is_some() && bounds.is_none() {
            out.push_str(&format!(
                "#({}-{})",
                min_s.unwrap_or(""),
                max_s.unwrap_or("")
            ));
        } else {
            out.push('#');
        }
        copied = whole.end();
        pos = whole.end();
        nums.push(Num {
            roll,
            text: roll_str.to_string(),
            decimal,
            bounds,
        });
    }
    out.push_str(&text[copied..]);
    (out, nums)
}

/// All candidate matcher strings for a stat line, most generic first, ending with the
/// exact text.
fn combinations(stat: &str) -> Vec<(String, Vec<Num>)> {
    let (with_ph, nums) = placeholderize(stat);
    let mut out = Vec::new();
    if let Some(variants) = PLACEHOLDER_MAP.get(nums.len()) {
        for keep in variants.iter() {
            let mut idx = 0usize;
            let mut s = String::with_capacity(with_ph.len());
            for ch in with_ph.chars() {
                if ch == '#' {
                    if keep.contains(&idx) {
                        s.push_str(&nums[idx].text);
                    } else {
                        s.push('#');
                    }
                    idx += 1;
                } else {
                    s.push(ch);
                }
            }
            let values = nums
                .iter()
                .enumerate()
                .filter(|(i, _)| !keep.contains(i))
                .map(|(_, n)| n.clone())
                .collect();
            out.push((s, values));
        }
    }
    out.push((stat.to_string(), Vec::new()));
    out
}

fn is_null(v: &serde_json::Value) -> bool {
    v.is_null()
}

/// Port of EE's `_resolveTranslation`.
fn resolve_group(group: &StatGroup, match_str: &str, kind: &str, ctx: &Context) -> Option<Stat> {
    let mapping: Vec<bool> = group.stats.iter().map(|s| s.has_kind(kind)).collect();
    let on_trade: Vec<&Stat> = group
        .stats
        .iter()
        .zip(&mapping)
        .filter(|(_, &m)| m)
        .map(|(s, _)| s)
        .collect();
    if on_trade.len() == 1 {
        return Some(on_trade[0].clone());
    }
    let test: Vec<&serde_json::Value> = group
        .resolve
        .test
        .iter()
        .zip(mapping.iter().chain(std::iter::repeat(&false)))
        .filter(|(_, &m)| m)
        .map(|(t, _)| t)
        .collect();
    let null_idx = || test.iter().position(|t| is_null(t));

    match group.resolve.strat.as_str() {
        "select" => {
            let idx = test
                .iter()
                .position(|t| t.as_str().is_some_and(|e| test_category(ctx.category, e)))
                .or_else(|| {
                    test.iter()
                        .position(|t| t.as_str().is_some() && t.as_str() == ctx.rarity)
                })
                .or_else(null_idx)?;
            on_trade.get(idx).map(|s| (*s).clone())
        }
        "filter" => {
            let mut list: Vec<bool> = test
                .iter()
                .map(|t| t.as_str().is_some_and(|e| test_category(ctx.category, e)))
                .collect();
            if !list.iter().any(|&b| b) {
                list = test.iter().map(|t| is_null(t)).collect();
            }
            list.iter()
                .enumerate()
                .filter(|(_, &b)| b)
                .filter_map(|(i, _)| on_trade.get(i))
                .find(|s| s.matcher_for(match_str).is_some())
                .map(|s| (*s).clone())
        }
        "only-type" => {
            let idx = test
                .iter()
                .position(|t| {
                    t.get(kind)
                        .and_then(|v| v.as_str())
                        .is_some_and(|e| test_category(ctx.category, e))
                })
                .or_else(null_idx)?;
            on_trade.get(idx).map(|s| (*s).clone())
        }
        "with-ref" => {
            let idx = test
                .iter()
                .position(|t| t.as_str().is_some() && t.as_str() == ctx.ref_name)
                .or_else(null_idx)?;
            on_trade.get(idx).map(|s| (*s).clone())
        }
        "trivial-merge" => {
            let with: Vec<&&Stat> = on_trade
                .iter()
                .filter(|s| match_str.is_empty() || s.matcher_for(match_str).is_some())
                .collect();
            let mut merged = (**with.first()?).clone();
            for other in with.iter().skip(1) {
                let Some(src) = other.trade.ids.as_ref() else {
                    continue;
                };
                let dest = merged.trade.ids.get_or_insert_with(Default::default);
                for (k, v) in src {
                    let Some(id) = v.first() else { continue };
                    let list = dest.entry(k.clone()).or_default();
                    if !list.contains(id) {
                        list.push(id.clone());
                    }
                }
            }
            Some(merged)
        }
        _ => None,
    }
}

fn find(match_str: &str, kind: &str, ctx: &Context) -> Option<(Stat, Matcher)> {
    let db = db();
    let stat = match db.lookup(match_str)? {
        Entry::Single(i) => db.stats[i].clone(),
        Entry::Group(i) => resolve_group(&db.groups[i], match_str, kind, ctx)?,
    };
    let matcher = stat.matcher_for(match_str)?.clone();
    Some((stat, matcher))
}

/// Any stat with this matcher, ignoring the modifier kind (used when nothing on trade fits).
fn find_any(match_str: &str) -> Option<(Stat, Matcher)> {
    let db = db();
    let stat = match db.lookup(match_str)? {
        Entry::Single(i) => db.stats[i].clone(),
        Entry::Group(i) => db.groups[i]
            .stats
            .iter()
            .find(|s| s.matcher_for(match_str).is_some())?
            .clone(),
    };
    let matcher = stat.matcher_for(match_str)?.clone();
    Some((stat, matcher))
}

fn avg(values: &[f64]) -> f64 {
    match values.len() {
        4 => (values[0] + values[1] + values[2] + values[3]) / 4.0,
        2 => (values[0] + values[1]) / 2.0,
        _ => values[0],
    }
}

/// Port of EE's `parseRoll`.
fn parse_roll(stat: &Stat, matcher: &Matcher, values: &[Num], unscalable: bool) -> Option<Roll> {
    let mut values: Vec<Num> = values.to_vec();
    let mut legacy = false;
    if matcher.negate {
        for v in &mut values {
            v.roll = -v.roll;
            if let Some((a, b)) = v.bounds {
                v.bounds = Some((-a, -b));
            }
        }
    }
    if stat.reference == "# uses remaining" {
        if let Some(v) = values.first_mut() {
            let max = v.bounds.map_or(v.roll, |b| b.1);
            v.bounds = Some((1.0, max));
        }
    }
    for v in &mut values {
        let Some((mut lo, mut hi)) = v.bounds else {
            continue;
        };
        if lo > hi {
            std::mem::swap(&mut lo, &mut hi);
        }
        if v.roll > hi {
            hi = v.roll;
            legacy = true;
        }
        if v.roll < lo {
            lo = v.roll;
            legacy = true;
        }
        v.bounds = Some((lo, hi));
    }
    if values.is_empty() {
        if let Some(value) = matcher.value {
            values.push(Num {
                roll: value,
                text: String::new(),
                decimal: false,
                bounds: Some((value, value)),
            });
        }
    }
    if values.is_empty() {
        return None;
    }
    let rolls: Vec<f64> = values.iter().map(|v| v.roll).collect();
    let mins: Vec<f64> = values
        .iter()
        .map(|v| v.bounds.map_or(v.roll, |b| b.0))
        .collect();
    let maxs: Vec<f64> = values
        .iter()
        .map(|v| v.bounds.map_or(v.roll, |b| b.1))
        .collect();
    Some(Roll {
        value: avg(&rolls),
        min: avg(&mins),
        max: avg(&maxs),
        dp: stat.dp || values.iter().any(|v| v.decimal),
        legacy,
        option: matcher.value,
        unscalable,
    })
}

/// Port of EE's `tryParseTranslation`: match one stat string for a modifier kind.
pub fn try_parse(text: &str, kind: &str, ctx: &Context) -> Option<ParsedStat> {
    let (text, unscalable) = match text.strip_suffix(UNSCALABLE_VALUE) {
        Some(t) => (t, true),
        None => (text, false),
    };
    let kind = if kind == "added-rune" { "rune" } else { kind };
    let combos = combinations(text);
    for (s, values) in &combos {
        let Some((stat, matcher)) = find(s, kind, ctx) else {
            continue;
        };
        if !stat.has_kind(kind) && !stat.reference.starts_with("Grants Skill: ") {
            continue;
        }
        let roll = parse_roll(&stat, &matcher, values, unscalable);
        return Some(ParsedStat {
            raw: values.clone(),
            stat,
            matcher,
            roll,
        });
    }
    // Nothing listed on trade for this kind: still report the stat so the line is not lost.
    for (s, values) in &combos {
        let Some((stat, matcher)) = find_any(s) else {
            continue;
        };
        let roll = parse_roll(&stat, &matcher, values, unscalable);
        return Some(ParsedStat {
            raw: values.clone(),
            stat,
            matcher,
            roll,
        });
    }
    None
}

/// Port of EE's `linesToStatStrings`: walk lines, skip reminder text in parentheses,
/// and try single lines first, then joined multi-line stats.
/// Returns the parsed stats with the original text, and the lines that did not match.
pub fn parse_lines(
    lines: &[String],
    kind: &str,
    ctx: &Context,
) -> (Vec<(String, ParsedStat)>, Vec<String>) {
    let mut parsed = Vec::new();
    let mut unparsed = Vec::new();
    let mut in_reminder = false;
    let mut start = 0;
    while start < lines.len() {
        let line = lines[start].trim_start();
        if line.starts_with('(') {
            in_reminder = true;
        }
        if in_reminder {
            if lines[start].trim_end().ends_with(')') {
                in_reminder = false;
            }
            start += 1;
            continue;
        }
        let found = (start..lines.len()).find_map(|end| {
            let joined = lines[start..=end].join("\n");
            try_parse(&joined, kind, ctx).map(|p| (end, joined, p))
        });
        if let Some((end, joined, p)) = found {
            parsed.push((joined, p));
            start = end + 1;
            continue;
        }
        if !lines[start].is_empty() {
            unparsed.push(lines[start].clone());
        }
        start += 1;
    }
    (parsed, unparsed)
}
