//! Parser for the item text PoE2 copies to the clipboard (Ctrl+C and the advanced Ctrl+Alt+C).

use crate::data::{category_from_item_class, db};
use crate::pseudo::{compute_pseudos, Pseudo};
use crate::stats::{parse_lines, Context, ParsedStat};
use anyhow::{bail, Result};
use regex::Regex;
use serde::Serialize;
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Default)]
pub struct Property {
    pub name: String,
    /// Value text with the `(augmented)`-style markers removed.
    pub text: String,
    pub augmented: bool,
    /// Every number found in the value, e.g. `[36, 61]` for `36-61`.
    pub numbers: Vec<f64>,
}

/// A weapon's damage per second, as the trade site's equipment filters name it.
#[derive(Debug, Clone, Serialize)]
pub struct WeaponDps {
    /// `dps`, `pdps` or `edps`.
    pub id: String,
    pub label: String,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Requirements {
    pub level: Option<u32>,
    pub str: Option<u32>,
    pub dex: Option<u32>,
    pub int: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Modifier {
    pub index: usize,
    pub text: String,
    /// explicit, implicit, rune, enchant, desecrated, fractured, crafted, skill
    pub kind: String,
    pub affix: Option<String>,
    /// The best tier when `tiers` has more than one.
    pub tier: Option<u32>,
    /// The tier of each affix that adds up to this stat.
    pub tiers: Vec<u32>,
    pub name: Option<String>,
    pub tags: Vec<String>,
    /// Numbers as shown on the item.
    pub values: Vec<f64>,
    /// `(min, max)` per number when the advanced copy shows ranges.
    pub ranges: Vec<Option<[f64; 2]>>,
    pub stat_ref: String,
    pub stat_id: Option<String>,
    pub trade_id: Option<String>,
    /// Single number for searching (average of two-value stats, sign flipped for negated text).
    pub value: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// 1 = higher is better, -1 = lower is better, 0 = not comparable.
    pub better: i32,
    pub negated: bool,
    pub option: Option<f64>,
    pub trade_option: bool,
    #[serde(skip)]
    pub dp: bool,
    /// The stat line with `#` for each rolled number, to write the line of a sum.
    #[serde(skip)]
    pub template: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Item {
    pub item_class: Option<String>,
    pub category: Option<String>,
    pub rarity: Option<String>,
    pub name: Option<String>,
    pub base_type: Option<String>,
    pub item_level: Option<u32>,
    pub quality: Option<f64>,
    pub properties: Vec<Property>,
    pub requirements: Requirements,
    pub sockets: Option<u32>,
    pub corrupted: bool,
    pub unidentified: bool,
    pub fractured: bool,
    pub mirrored: bool,
    pub sanctified: bool,
    pub note: Option<String>,
    pub mods: Vec<Modifier>,
    pub pseudo: Vec<Pseudo>,
    /// Physical, elemental and total DPS; empty for anything but a weapon.
    pub dps: Vec<WeaponDps>,
    pub unparsed: Vec<String>,
}

const KIND_SUFFIXES: &[(&str, &str)] = &[
    (" (implicit)", "implicit"),
    (" (enchant)", "enchant"),
    (" (fractured)", "fractured"),
    (" (crafted)", "crafted"),
    (" (added rune)", "rune"),
    (" (rune)", "rune"),
    (" (desecrated)", "desecrated"),
    (" (scourge)", "scourge"),
];

const PROPERTY_KEYS: &[&str] = &[
    "Quality",
    "Armour",
    "Evasion Rating",
    "Energy Shield",
    "Runic Ward",
    "Block chance",
    "Physical Damage",
    "Elemental Damage",
    "Fire Damage",
    "Cold Damage",
    "Lightning Damage",
    "Chaos Damage",
    "Critical Hit Chance",
    "Attacks per Second",
    "Reload Time",
    "Spirit",
    "Charm Slots",
    "Limited to",
    "Radius",
    "Stack Size",
    "Level",
    "Waystone Tier",
    "Lasts",
    "Consumes",
    "Recovers",
];

fn markup_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\[([^\]|]+)\|?([^\]]*)\]").expect("valid regex"))
}

fn header_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"^(?P<type>[^"(]+?)(?:\s+"(?P<name>[^"]*)")?(?:\s*\(Tier: (?P<tier>\d+)\))?(?:\s*\(Rank: (?P<rank>\d+)\))?$"#)
            .expect("valid regex")
    })
}

fn number_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[+-]?\d+(?:\.\d+)?").expect("valid regex"))
}

/// `[Ench|Enchantment]` style markup to its display text.
fn strip_markup(line: &str) -> String {
    markup_re()
        .replace_all(line, |c: &regex::Captures| {
            let p2 = c.get(2).map_or("", |m| m.as_str());
            if p2.is_empty() {
                c[1].to_string()
            } else {
                p2.to_string()
            }
        })
        .into_owned()
}

fn sections(text: &str) -> Vec<Vec<String>> {
    let text = text.replace('\u{200b}', "");
    let mut out: Vec<Vec<String>> = vec![Vec::new()];
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line == "--------" {
            out.push(Vec::new());
        } else {
            out.last_mut().expect("non-empty").push(line.to_string());
        }
    }
    out.into_iter()
        .map(|s| {
            s.into_iter()
                .filter(|l| !l.trim().is_empty())
                .collect::<Vec<_>>()
        })
        .filter(|s| !s.is_empty())
        .collect()
}

#[derive(Debug, Clone, Default)]
struct Header {
    kind: Option<&'static str>,
    affix: Option<String>,
    tier: Option<u32>,
    name: Option<String>,
    tags: Vec<String>,
}

/// Parse an advanced mod header like
/// `{ Prefix Modifier "Shocking" (Tier: 4) — Damage, Elemental, Lightning, Attack }`.
fn parse_header(line: &str) -> Header {
    let inner = line
        .trim()
        .trim_start_matches('{')
        .trim_end_matches('}')
        .trim();
    let mut parts = inner.split('\u{2014}').map(str::trim);
    let head = parts.next().unwrap_or("");
    let tags = parts
        .next()
        .filter(|t| !t.ends_with("% Increased"))
        .map(|t| t.split(", ").map(String::from).collect())
        .unwrap_or_default();
    let mut h = Header {
        tags,
        ..Default::default()
    };
    let Some(c) = header_re().captures(head) else {
        return h;
    };
    let mut ty = c.name("type").map_or("", |m| m.as_str()).trim();
    let mut kind = None;
    if let Some(rest) = ty.strip_prefix("Fractured") {
        ty = rest.trim();
        kind = Some("fractured");
    }
    if let Some(rest) = ty.strip_prefix("Desecrated") {
        ty = rest.trim();
        kind = kind.or(Some("desecrated"));
    } else if let Some(rest) = ty.strip_prefix("Crafted") {
        ty = rest.trim();
        kind = kind.or(Some("crafted"));
    }
    match ty {
        "Prefix Modifier" => h.affix = Some("prefix".into()),
        "Suffix Modifier" => h.affix = Some("suffix".into()),
        "Implicit Modifier" => kind = Some("implicit"),
        "Corruption Enhancement" => {
            kind = Some("enchant");
            h.affix = Some("corrupted".into());
        }
        "Enhancement" => kind = Some("enchant"),
        _ => {}
    }
    h.kind = Some(kind.unwrap_or("explicit"));
    h.name = c
        .name("name")
        .map(|m| m.as_str().to_string())
        .filter(|s| !s.is_empty());
    h.tier = c.name("tier").and_then(|m| m.as_str().parse().ok());
    h
}

fn kind_of_line(line: &str) -> (String, &'static str) {
    for (suffix, kind) in KIND_SUFFIXES {
        if let Some(stripped) = line.strip_suffix(suffix) {
            return (stripped.to_string(), kind);
        }
    }
    if line.starts_with("Grants Skill: ") {
        return (line.to_string(), "skill");
    }
    (line.to_string(), "explicit")
}

fn parse_number(s: &str) -> Option<f64> {
    number_re().find(s).and_then(|m| m.as_str().parse().ok())
}

fn parse_property(line: &str) -> Option<Property> {
    let (key, value) = line.split_once(": ")?;
    if !PROPERTY_KEYS.contains(&key) {
        return None;
    }
    let augmented = value.contains("(augmented)");
    let text = value.replace(" (augmented)", "").replace(" (unmet)", "");
    let numbers = number_re()
        .find_iter(&text)
        .filter_map(|m| m.as_str().trim_start_matches('+').parse().ok())
        .map(|n: f64| n.abs())
        .collect();
    Some(Property {
        name: key.to_string(),
        text,
        augmented,
        numbers,
    })
}

fn parse_requirements(section: &[String], req: &mut Requirements) -> bool {
    let first = &section[0];
    if let Some(rest) = first.strip_prefix("Requires: ") {
        for part in rest.split(", ") {
            let part = part.replace(" (augmented)", "").replace(" (unmet)", "");
            if let Some(lvl) = part.strip_prefix("Level ") {
                req.level = lvl.trim().parse().ok();
            } else if let Some((n, attr)) = part.trim().split_once(' ') {
                let n = n.parse().ok();
                match attr {
                    "Str" => req.str = n,
                    "Dex" => req.dex = n,
                    "Int" => req.int = n,
                    _ => {}
                }
            }
        }
        return true;
    }
    if first == "Requirements:" {
        for line in &section[1..] {
            let line = line.replace(" (augmented)", "").replace(" (unmet)", "");
            if let Some((k, v)) = line.split_once(": ") {
                let n = v.trim().parse().ok();
                match k {
                    "Level" => req.level = n,
                    "Str" | "Strength" => req.str = n,
                    "Dex" | "Dexterity" => req.dex = n,
                    "Int" | "Intelligence" => req.int = n,
                    _ => {}
                }
            }
        }
        return true;
    }
    false
}

/// Parse item text copied from Path of Exile 2.
pub fn parse_item(text: &str) -> Result<Item> {
    let mut secs = sections(text);
    if secs.is_empty() {
        bail!("empty item text");
    }
    let mut item = Item::default();

    // Name plate.
    let plate = secs.remove(0);
    let mut it = plate.iter().map(|l| strip_markup(l)).peekable();
    if let Some(class) = it.peek().and_then(|l| l.strip_prefix("Item Class: ")) {
        item.item_class = Some(class.to_string());
        it.next();
    }
    match it.next() {
        Some(l) if l.starts_with("Rarity: ") => {
            item.rarity = Some(l["Rarity: ".len()..].to_string())
        }
        _ => bail!("not a Path of Exile item: missing \"Rarity:\" line"),
    }
    let name = it.next();
    let second = it.next();
    let rarity = item.rarity.clone().unwrap_or_default();
    let db = db();

    let base = match rarity.as_str() {
        "Normal" | "Magic" => {
            let n = name.clone().unwrap_or_default();
            let n = n.strip_prefix("Superior ").unwrap_or(&n).to_string();
            let found = second
                .as_deref()
                .and_then(|s| db.base_by_name(s))
                .or_else(|| db.base_by_name(&n))
                .or_else(|| db.base_contained_in(&n));
            item.name = name.clone();
            item.base_type = found.and_then(|b| b.name.clone()).or(second.clone());
            found
        }
        _ => {
            item.name = name.clone();
            item.base_type = second.clone().or(name.clone());
            item.base_type.as_deref().and_then(|b| db.base_by_name(b))
        }
    };
    item.category = base
        .and_then(|b| b.craftable.as_ref().map(|c| c.category.clone()))
        .or_else(|| {
            if rarity == "Unique" {
                let u = db.unique_by_name(name.as_deref()?, item.base_type.as_deref())?;
                let b = db.base_by_name(&u.unique.as_ref()?.base)?;
                Some(b.craftable.as_ref()?.category.clone())
            } else {
                None
            }
        })
        .or_else(|| {
            item.item_class
                .as_deref()
                .and_then(category_from_item_class)
                .map(String::from)
        });

    let ref_name = if rarity == "Unique" {
        item.name.clone()
    } else {
        None
    };
    let ctx_category = item.category.clone();
    let ctx = Context {
        category: ctx_category.as_deref(),
        rarity: Some(rarity.as_str()),
        ref_name: ref_name.as_deref(),
    };

    let n_secs = secs.len();
    for (si, section) in secs.into_iter().enumerate() {
        let section: Vec<String> = section.iter().map(|l| strip_markup(l)).collect();
        let first = section[0].as_str();

        if let Some(v) = first.strip_prefix("Item Level: ") {
            item.item_level = v.trim().parse().ok();
            continue;
        }
        if parse_requirements(&section, &mut item.requirements) {
            continue;
        }
        if let Some(v) = first.strip_prefix("Sockets: ") {
            item.sockets = Some(v.split_whitespace().count() as u32);
            continue;
        }
        if section.len() == 1 {
            match first.trim() {
                "Corrupted" | "Twice Corrupted" | "Unmodifiable" => {
                    item.corrupted = true;
                    continue;
                }
                "Unidentified" => {
                    item.unidentified = true;
                    continue;
                }
                "Fractured Item" => {
                    item.fractured = true;
                    continue;
                }
                "Mirrored" => {
                    item.mirrored = true;
                    continue;
                }
                "Sanctified" => {
                    item.sanctified = true;
                    continue;
                }
                _ => {}
            }
            if let Some(note) = first.strip_prefix("Note: ") {
                item.note = Some(note.to_string());
                continue;
            }
        }
        let props: Vec<Property> = section.iter().filter_map(|l| parse_property(l)).collect();
        if !props.is_empty() && props.len() * 2 >= section.len() {
            for p in props {
                if p.name == "Quality" {
                    item.quality = parse_number(&p.text).map(f64::abs);
                }
                item.properties.push(p);
            }
            continue;
        }

        // Modifier section.
        let before = item.mods.len();
        let mut unparsed = Vec::new();
        if section
            .iter()
            .any(|l| l.starts_with('{') && l.ends_with('}'))
        {
            let mut header: Option<Header> = None;
            let mut group: Vec<String> = Vec::new();
            let flush = |header: &Option<Header>,
                         group: &mut Vec<String>,
                         item: &mut Item,
                         unparsed: &mut Vec<String>| {
                if group.is_empty() {
                    return;
                }
                parse_group(std::mem::take(group), header.as_ref(), &ctx, item, unparsed);
            };
            for line in &section {
                if line.starts_with('{') && line.ends_with('}') {
                    flush(&header, &mut group, &mut item, &mut unparsed);
                    header = Some(parse_header(line));
                } else {
                    group.push(line.clone());
                }
            }
            flush(&header, &mut group, &mut item, &mut unparsed);
        } else {
            parse_group(section.clone(), None, &ctx, &mut item, &mut unparsed);
        }

        // Unique flavour text: the last section with nothing recognised.
        let is_flavour = rarity == "Unique" && si == n_secs - 1 && item.mods.len() == before;
        if !is_flavour {
            item.unparsed.extend(unparsed);
        }
    }

    item.mods = merge_same_stats(std::mem::take(&mut item.mods));
    for (i, m) in item.mods.iter_mut().enumerate() {
        m.index = i;
    }
    item.pseudo = compute_pseudos(&item.mods);
    item.dps = weapon_dps(&item.properties);
    Ok(item)
}

/// Parse stat lines that share one advanced header (or none, in the plain copy).
fn parse_group(
    lines: Vec<String>,
    header: Option<&Header>,
    ctx: &Context,
    item: &mut Item,
    unparsed: &mut Vec<String>,
) {
    // Group consecutive lines by their kind suffix so multi-line stats can still be joined.
    let mut batches: Vec<(&'static str, Vec<String>)> = Vec::new();
    for line in lines {
        let (text, suffix_kind) = kind_of_line(&line);
        let kind = match header.and_then(|h| h.kind) {
            Some(k) if suffix_kind == "explicit" => k,
            _ => suffix_kind,
        };
        match batches.last_mut() {
            Some((k, v)) if *k == kind => v.push(text),
            _ => batches.push((kind, vec![text])),
        }
    }
    for (kind, lines) in batches {
        let (parsed, rest) = parse_lines(&lines, kind, ctx);
        for (text, p) in parsed {
            item.mods.push(to_modifier(text, kind, header, p));
        }
        unparsed.extend(rest);
    }
}

fn to_modifier(text: String, kind: &str, header: Option<&Header>, p: ParsedStat) -> Modifier {
    let kind = if kind == "scourge" { "explicit" } else { kind };
    let (value, min, max, dp, option) = match &p.roll {
        Some(r) => (Some(r.value), Some(r.min), Some(r.max), r.dp, r.option),
        None => (None, None, None, p.stat.dp, p.matcher.value),
    };
    Modifier {
        index: 0,
        text,
        kind: kind.to_string(),
        affix: header.and_then(|h| h.affix.clone()),
        tier: header.and_then(|h| h.tier),
        tiers: header.and_then(|h| h.tier).into_iter().collect(),
        name: header.and_then(|h| h.name.clone()),
        tags: header.map(|h| h.tags.clone()).unwrap_or_default(),
        values: p.raw.iter().map(|n| n.roll).collect(),
        ranges: p
            .raw
            .iter()
            .map(|n| n.bounds.map(|(a, b)| [a, b]))
            .collect(),
        stat_ref: p.stat.reference.clone(),
        stat_id: p.stat.id.clone(),
        trade_id: p.stat.trade_id(kind).map(String::from),
        value,
        min,
        max,
        better: p.stat.better,
        negated: p.matcher.negate,
        option,
        trade_option: p.stat.trade.option,
        dp,
        template: p.matcher.string.clone(),
    }
}

/// Add up the affixes that grant the same stat, as the game's tooltip and the trade site do.
/// The advanced copy lists them apart, and searching for a part finds much weaker items.
fn merge_same_stats(mods: Vec<Modifier>) -> Vec<Modifier> {
    let mut out: Vec<Modifier> = Vec::with_capacity(mods.len());
    for m in mods {
        let same = |o: &&mut Modifier| {
            m.trade_id.is_some()
                && o.trade_id == m.trade_id
                && o.kind == m.kind
                && o.template == m.template
                && o.values.len() == m.values.len()
                && !m.values.is_empty()
                && !m.trade_option
        };
        match out.iter_mut().find(same) {
            Some(o) => add_to(o, m),
            None => out.push(m),
        }
    }
    out
}

fn add_to(total: &mut Modifier, m: Modifier) {
    let add = |a: Option<f64>, b: Option<f64>| Some(round2(a? + b?));
    for (a, b) in total.values.iter_mut().zip(&m.values) {
        *a = round2(*a + b);
    }
    total.value = add(total.value, m.value);
    total.min = add(total.min, m.min);
    total.max = add(total.max, m.max);
    // a sum has no roll range of its own: other affixes reach it too
    total.ranges = vec![None; total.values.len()];
    total.dp |= m.dp;
    total.tiers.extend(m.tiers);
    total.tier = total.tiers.iter().min().copied();
    if total.affix != m.affix {
        total.affix = None;
    }
    total.name = match (total.name.take(), m.name) {
        (Some(a), Some(b)) => Some(format!("{a} + {b}")),
        (a, b) => a.or(b),
    };
    for t in m.tags {
        if !total.tags.contains(&t) {
            total.tags.push(t);
        }
    }
    let plus = total.text.starts_with('+');
    let mut text = total.template.clone();
    for v in &total.values {
        text = text.replacen('#', &v.to_string(), 1);
    }
    total.text = if plus && !text.starts_with(['+', '-']) {
        format!("+{text}")
    } else {
        text
    };
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// DPS from the weapon's displayed damage lines, which already include its quality
/// and local mods: the average of each `min-max` times attacks per second.
pub fn weapon_dps(props: &[Property]) -> Vec<WeaponDps> {
    let aps = match props.iter().find(|p| p.name == "Attacks per Second") {
        Some(p) => match p.numbers.first() {
            Some(&v) if v > 0.0 => v,
            _ => return Vec::new(),
        },
        None => return Vec::new(),
    };
    // a line may hold several ranges ("Elemental Damage: 5-10, 3-40")
    let avg = |p: &Property| -> f64 {
        p.numbers.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0] + c[1]) / 2.0).sum()
    };
    let mut phys = 0.0;
    let mut ele = 0.0;
    let mut chaos = 0.0;
    for p in props {
        match p.name.as_str() {
            "Physical Damage" => phys += avg(p),
            "Fire Damage" | "Cold Damage" | "Lightning Damage" | "Elemental Damage" => ele += avg(p),
            "Chaos Damage" => chaos += avg(p),
            _ => {}
        }
    }
    let round = |v: f64| (v * aps * 10.0).round() / 10.0;
    let mut out = Vec::new();
    let mut push = |id: &str, label: &str, v: f64| {
        if v > 0.0 {
            out.push(WeaponDps { id: id.into(), label: label.into(), value: round(v) });
        }
    };
    push("pdps", "Physical DPS", phys);
    push("edps", "Elemental DPS", ele);
    if phys + ele + chaos > 0.0 {
        push("dps", "Total DPS", phys + ele + chaos);
    }
    out
}
