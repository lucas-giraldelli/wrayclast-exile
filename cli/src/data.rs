//! Embedded game data (stat translations and base items) from Exiled Exchange 2.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

const STATS_NDJSON: &str = include_str!("../../data/en/stats.ndjson");
const ITEMS_NDJSON: &str = include_str!("../../data/en/items.ndjson");

#[derive(Debug, Clone, Deserialize)]
pub struct Matcher {
    pub string: String,
    #[serde(default)]
    pub advanced: Option<String>,
    #[serde(default)]
    pub value: Option<f64>,
    #[serde(default)]
    pub negate: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct TradeInfo {
    #[serde(default)]
    pub ids: Option<HashMap<String, Vec<String>>>,
    #[serde(default)]
    pub option: bool,
    #[serde(default)]
    pub inverted: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Stat {
    #[serde(rename = "ref")]
    pub reference: String,
    #[serde(default)]
    pub better: i32,
    pub matchers: Vec<Matcher>,
    #[serde(default)]
    pub trade: TradeInfo,
    #[serde(default)]
    pub id: Option<String>,
    /// `true`, or a number of decimal places (EE uses 2 for a crit pseudo).
    #[serde(default, deserialize_with = "de_dp")]
    pub dp: bool,
}

fn de_dp<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(match v {
        serde_json::Value::Bool(b) => b,
        serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0,
        _ => false,
    })
}

impl Stat {
    pub fn has_kind(&self, kind: &str) -> bool {
        self.trade
            .ids
            .as_ref()
            .is_some_and(|ids| ids.contains_key(kind))
    }

    pub fn trade_id(&self, kind: &str) -> Option<&str> {
        self.trade
            .ids
            .as_ref()
            .and_then(|ids| ids.get(kind))
            .and_then(|v| v.first())
            .map(String::as_str)
    }

    pub fn matcher_for(&self, s: &str) -> Option<&Matcher> {
        self.matchers
            .iter()
            .find(|m| m.string == s || m.advanced.as_deref() == Some(s))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Resolve {
    pub strat: String,
    #[serde(default)]
    pub test: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StatGroup {
    pub resolve: Resolve,
    pub stats: Vec<Stat>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum StatLine {
    Group(StatGroup),
    Single(Stat),
}

#[derive(Debug, Clone, Copy)]
pub enum Entry {
    Single(usize),
    Group(usize),
}

#[derive(Debug, Clone, Deserialize)]
pub struct Craftable {
    pub category: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UniqueInfo {
    pub base: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BaseItem {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(rename = "refName", default)]
    pub ref_name: Option<String>,
    pub namespace: String,
    #[serde(default)]
    pub craftable: Option<Craftable>,
    #[serde(default)]
    pub unique: Option<UniqueInfo>,
}

pub struct Db {
    pub stats: Vec<Stat>,
    pub groups: Vec<StatGroup>,
    by_matcher: HashMap<String, Entry>,
    by_ref: HashMap<String, usize>,
    pub items: Vec<BaseItem>,
    /// Indexes of base items (namespace ITEM), longest name first.
    bases_by_len: Vec<usize>,
    items_by_name: HashMap<String, Vec<usize>>,
}

impl Db {
    fn load() -> Db {
        let mut stats = Vec::new();
        let mut groups = Vec::new();
        let mut by_matcher = HashMap::new();
        let mut by_ref = HashMap::new();
        for line in STATS_NDJSON.lines().filter(|l| !l.trim().is_empty()) {
            let parsed: StatLine = serde_json::from_str(line).expect("valid stats.ndjson line");
            match parsed {
                StatLine::Single(stat) => {
                    let idx = stats.len();
                    for m in &stat.matchers {
                        by_matcher
                            .entry(m.string.clone())
                            .or_insert(Entry::Single(idx));
                        if let Some(adv) = &m.advanced {
                            by_matcher.entry(adv.clone()).or_insert(Entry::Single(idx));
                        }
                    }
                    by_ref.entry(stat.reference.clone()).or_insert(idx);
                    stats.push(stat);
                }
                StatLine::Group(group) => {
                    let idx = groups.len();
                    for stat in &group.stats {
                        for m in &stat.matchers {
                            by_matcher
                                .entry(m.string.clone())
                                .or_insert(Entry::Group(idx));
                            if let Some(adv) = &m.advanced {
                                by_matcher.entry(adv.clone()).or_insert(Entry::Group(idx));
                            }
                        }
                    }
                    groups.push(group);
                }
            }
        }

        let mut items = Vec::new();
        let mut items_by_name: HashMap<String, Vec<usize>> = HashMap::new();
        for line in ITEMS_NDJSON.lines().filter(|l| !l.trim().is_empty()) {
            let item: BaseItem = serde_json::from_str(line).expect("valid items.ndjson line");
            let idx = items.len();
            if let Some(name) = &item.name {
                items_by_name.entry(name.clone()).or_default().push(idx);
            }
            items.push(item);
        }
        let mut bases_by_len: Vec<usize> = items
            .iter()
            .enumerate()
            .filter(|(_, it)| it.namespace == "ITEM" && it.name.is_some())
            .map(|(i, _)| i)
            .collect();
        bases_by_len
            .sort_by_key(|&i| std::cmp::Reverse(items[i].name.as_ref().map_or(0, String::len)));

        Db {
            stats,
            groups,
            by_matcher,
            by_ref,
            items,
            bases_by_len,
            items_by_name,
        }
    }

    pub fn lookup(&self, matcher: &str) -> Option<Entry> {
        self.by_matcher.get(matcher).copied()
    }

    pub fn stat_by_ref(&self, reference: &str) -> Option<&Stat> {
        self.by_ref.get(reference).map(|&i| &self.stats[i])
    }

    /// Exact base item (namespace ITEM) by name.
    pub fn base_by_name(&self, name: &str) -> Option<&BaseItem> {
        self.items_by_name
            .get(name)?
            .iter()
            .map(|&i| &self.items[i])
            .find(|it| it.namespace == "ITEM")
    }

    /// Unique item by name, preferring the variant on the given base.
    pub fn unique_by_name(&self, name: &str, base: Option<&str>) -> Option<&BaseItem> {
        let list: Vec<&BaseItem> = self
            .items_by_name
            .get(name)?
            .iter()
            .map(|&i| &self.items[i])
            .filter(|it| it.namespace == "UNIQUE")
            .collect();
        base.and_then(|b| {
            list.iter()
                .copied()
                .find(|it| it.unique.as_ref().is_some_and(|u| u.base == b))
        })
        .or_else(|| list.first().copied())
    }

    /// Longest base item name contained in `text` (used for Normal and Magic items,
    /// whose single name line mixes affix names with the base type).
    pub fn base_contained_in(&self, text: &str) -> Option<&BaseItem> {
        self.bases_by_len
            .iter()
            .map(|&i| &self.items[i])
            .find(|it| it.name.as_deref().is_some_and(|n| contains_words(text, n)))
    }
}

/// `needle` appears in `hay` on word boundaries.
fn contains_words(hay: &str, needle: &str) -> bool {
    let mut start = 0;
    while let Some(pos) = hay[start..].find(needle) {
        let begin = start + pos;
        let end = begin + needle.len();
        let ok_before = begin == 0
            || !hay[..begin]
                .chars()
                .last()
                .is_some_and(char::is_alphanumeric);
        let ok_after =
            end == hay.len() || !hay[end..].chars().next().is_some_and(char::is_alphanumeric);
        if ok_before && ok_after {
            return true;
        }
        start = begin + 1;
        while !hay.is_char_boundary(start) {
            start += 1;
        }
    }
    false
}

pub fn db() -> &'static Db {
    static DB: OnceLock<Db> = OnceLock::new();
    DB.get_or_init(Db::load)
}

pub const ARMOUR: &[&str] = &[
    "Body Armour",
    "Boots",
    "Gloves",
    "Helmet",
    "Shield",
    "Focus",
    "Buckler",
    "Tower Shield",
    "Targe",
    "Crest Shield",
    "CrestShield",
];

pub const WEAPON: &[&str] = &[
    "Staff",
    "Fishing Rod",
    "Sceptre",
    "Wand",
    "Trap",
    "One Hand Axe",
    "One Hand Mace",
    "One Hand Sword",
    "Claw",
    "Dagger",
    "Rune Dagger",
    "Spear",
    "Flail",
    "Two Hand Axe",
    "Two Hand Mace",
    "Two Hand Sword",
    "Warstaff",
    "Talisman",
    "Bow",
    "Crossbow",
];

/// Port of EE's `testItemCategory`.
pub fn test_category(actual: Option<&str>, expected: &str) -> bool {
    let Some(actual) = actual else { return false };
    match expected {
        "WEAPON" => WEAPON.contains(&actual),
        "ARMOUR" => ARMOUR.contains(&actual),
        _ => expected == actual,
    }
}

/// Fallback category from the "Item Class:" line when the base type is unknown.
pub fn category_from_item_class(class: &str) -> Option<&'static str> {
    Some(match class {
        "Helmets" => "Helmet",
        "Body Armours" => "Body Armour",
        "Gloves" => "Gloves",
        "Boots" => "Boots",
        "Shields" => "Shield",
        "Bucklers" => "Buckler",
        "Foci" => "Focus",
        "Amulets" => "Amulet",
        "Rings" => "Ring",
        "Belts" => "Belt",
        "Quivers" => "Quiver",
        "Jewels" => "Jewel",
        "Charms" => "Charm",
        "Life Flasks" | "Mana Flasks" | "Flasks" => "Flask",
        "Bows" => "Bow",
        "Crossbows" => "Crossbow",
        "Wands" => "Wand",
        "Staves" => "Staff",
        "Sceptres" => "Sceptre",
        "Quarterstaves" | "Warstaves" => "Warstaff",
        "Spears" => "Spear",
        "Flails" => "Flail",
        "Daggers" => "Dagger",
        "Claws" => "Claw",
        "One Hand Maces" => "One Hand Mace",
        "Two Hand Maces" => "Two Hand Mace",
        "One Hand Swords" => "One Hand Sword",
        "Two Hand Swords" => "Two Hand Sword",
        "One Hand Axes" => "One Hand Axe",
        "Two Hand Axes" => "Two Hand Axe",
        "Talismans" => "Talisman",
        "Waystones" => "Map",
        "Relics" => "Relic",
        "Tablet" | "Tablets" => "TowerAugment",
        _ => return None,
    })
}
