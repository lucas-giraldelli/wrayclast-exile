//! Pseudo totals, following Exiled Exchange 2's `filters/pseudo/index.ts` rules.

use crate::data::db;
use crate::item::Modifier;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Pseudo {
    pub stat_ref: String,
    pub trade_id: String,
    pub value: f64,
    /// Indexes of the mods that contribute to this total.
    pub sources: Vec<usize>,
}

struct Rule {
    pseudo: &'static str,
    stats: &'static [(&'static str, f64)],
    /// The rule only applies when this stat is present (EE's `required`).
    required: Option<&'static str>,
}

const RES_ELE: &[(&str, f64)] = &[
    ("#% to All Resistances", 3.0),
    ("#% to all Elemental Resistances", 3.0),
    ("#% to Fire Resistance", 1.0),
    ("#% to Cold Resistance", 1.0),
    ("#% to Lightning Resistance", 1.0),
    ("#% to Fire and Lightning Resistances", 2.0),
    ("#% to Fire and Cold Resistances", 2.0),
    ("#% to Cold and Lightning Resistances", 2.0),
    ("#% to Fire and Chaos Resistances", 1.0),
    ("#% to Cold and Chaos Resistances", 1.0),
    ("#% to Lightning and Chaos Resistances", 1.0),
];

const RES_FIRE: &[(&str, f64)] = &[
    ("#% to All Resistances", 1.0),
    ("#% to all Elemental Resistances", 1.0),
    ("#% to Fire Resistance", 1.0),
    ("#% to Fire and Lightning Resistances", 1.0),
    ("#% to Fire and Cold Resistances", 1.0),
    ("#% to Fire and Chaos Resistances", 1.0),
];

const RES_COLD: &[(&str, f64)] = &[
    ("#% to All Resistances", 1.0),
    ("#% to all Elemental Resistances", 1.0),
    ("#% to Cold Resistance", 1.0),
    ("#% to Fire and Cold Resistances", 1.0),
    ("#% to Cold and Lightning Resistances", 1.0),
    ("#% to Cold and Chaos Resistances", 1.0),
];

const RES_LIGHTNING: &[(&str, f64)] = &[
    ("#% to All Resistances", 1.0),
    ("#% to all Elemental Resistances", 1.0),
    ("#% to Lightning Resistance", 1.0),
    ("#% to Fire and Lightning Resistances", 1.0),
    ("#% to Cold and Lightning Resistances", 1.0),
    ("#% to Lightning and Chaos Resistances", 1.0),
];

const RES_CHAOS: &[(&str, f64)] = &[
    ("#% to All Resistances", 1.0),
    ("#% to Chaos Resistance", 1.0),
    ("#% to Fire and Chaos Resistances", 1.0),
    ("#% to Cold and Chaos Resistances", 1.0),
    ("#% to Lightning and Chaos Resistances", 1.0),
];

const ATTR_STR: &[(&str, f64)] = &[
    ("# to all Attributes", 1.0),
    ("# to Strength", 1.0),
    ("# to Strength and Intelligence", 1.0),
    ("# to Strength and Dexterity", 1.0),
];

const ATTR_DEX: &[(&str, f64)] = &[
    ("# to all Attributes", 1.0),
    ("# to Dexterity", 1.0),
    ("# to Strength and Dexterity", 1.0),
    ("# to Dexterity and Intelligence", 1.0),
];

const ATTR_INT: &[(&str, f64)] = &[
    ("# to all Attributes", 1.0),
    ("# to Intelligence", 1.0),
    ("# to Strength and Intelligence", 1.0),
    ("# to Dexterity and Intelligence", 1.0),
];

/// Sum of every attribute point (not an EE rule, but a trade pseudo stat).
const ATTR_TOTAL: &[(&str, f64)] = &[
    ("# to all Attributes", 3.0),
    ("# to Strength", 1.0),
    ("# to Dexterity", 1.0),
    ("# to Intelligence", 1.0),
    ("# to Strength and Intelligence", 2.0),
    ("# to Strength and Dexterity", 2.0),
    ("# to Dexterity and Intelligence", 2.0),
];

const LIFE: &[(&str, f64)] = &[
    ("# to maximum Life", 1.0),
    ("# to all Attributes", 2.0),
    ("# to Strength", 2.0),
    ("# to Strength and Intelligence", 2.0),
    ("# to Strength and Dexterity", 2.0),
];

const MANA: &[(&str, f64)] = &[
    ("# to maximum Mana", 1.0),
    ("# to all Attributes", 2.0),
    ("# to Intelligence", 2.0),
    ("# to Strength and Intelligence", 2.0),
    ("# to Dexterity and Intelligence", 2.0),
];

const RULES: &[Rule] = &[
    Rule {
        pseudo: "#% total Elemental Resistance",
        stats: RES_ELE,
        required: None,
    },
    Rule {
        pseudo: "#% total to Fire Resistance",
        stats: RES_FIRE,
        required: None,
    },
    Rule {
        pseudo: "#% total to Cold Resistance",
        stats: RES_COLD,
        required: None,
    },
    Rule {
        pseudo: "#% total to Lightning Resistance",
        stats: RES_LIGHTNING,
        required: None,
    },
    Rule {
        pseudo: "#% total to Chaos Resistance",
        stats: RES_CHAOS,
        required: None,
    },
    Rule {
        pseudo: "+# total to all Attributes",
        stats: &[("# to all Attributes", 1.0)],
        required: None,
    },
    Rule {
        pseudo: "+# total to Attributes",
        stats: ATTR_TOTAL,
        required: None,
    },
    Rule {
        pseudo: "+# total to Strength",
        stats: ATTR_STR,
        required: None,
    },
    Rule {
        pseudo: "+# total to Dexterity",
        stats: ATTR_DEX,
        required: None,
    },
    Rule {
        pseudo: "+# total to Intelligence",
        stats: ATTR_INT,
        required: None,
    },
    Rule {
        pseudo: "+# total maximum Life",
        stats: LIFE,
        required: Some("# to maximum Life"),
    },
    Rule {
        pseudo: "+# total maximum Mana",
        stats: MANA,
        required: Some("# to maximum Mana"),
    },
    Rule {
        pseudo: "#% total increased maximum Energy Shield",
        stats: &[("#% increased maximum Energy Shield", 1.0)],
        required: None,
    },
    Rule {
        pseudo: "+# total maximum Energy Shield",
        stats: &[("# to maximum Energy Shield", 1.0)],
        required: None,
    },
];

/// Pseudo trade ids that are searched by default when they exist on the item.
pub const DEFAULT_PSEUDOS: &[&str] = &[
    "pseudo.pseudo_total_elemental_resistance",
    "pseudo.pseudo_total_chaos_resistance",
    "pseudo.pseudo_total_life",
    "pseudo.pseudo_total_mana",
    "pseudo.pseudo_total_all_attributes",
];

/// True when this stat feeds one of the pseudo totals (it is then searched through the
/// pseudo instead of on its own by default).
pub fn feeds_pseudo(stat_ref: &str) -> bool {
    RULES
        .iter()
        .any(|r| r.stats.iter().any(|(s, _)| *s == stat_ref))
}

pub fn compute_pseudos(mods: &[Modifier]) -> Vec<Pseudo> {
    let mut out = Vec::new();
    for rule in RULES {
        let mut total = 0.0;
        let mut sources = Vec::new();
        for (i, m) in mods.iter().enumerate() {
            // Enchants still count on trade; only skip stats without a numeric roll.
            let Some(value) = m.value else { continue };
            if let Some((_, mult)) = rule.stats.iter().find(|(s, _)| *s == m.stat_ref) {
                total += value * mult;
                sources.push(i);
            }
        }
        if sources.is_empty() {
            continue;
        }
        if let Some(req) = rule.required {
            if !sources.iter().any(|&i| mods[i].stat_ref == req) {
                continue;
            }
        }
        if total == 0.0 {
            continue;
        }
        let Some(trade_id) = db()
            .stat_by_ref(rule.pseudo)
            .and_then(|s| s.trade_id("pseudo"))
            .map(String::from)
        else {
            continue;
        };
        out.push(Pseudo {
            stat_ref: rule.pseudo.to_string(),
            trade_id,
            value: (total * 100.0).round() / 100.0,
            sources,
        });
    }
    out
}
