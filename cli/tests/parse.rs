//! Parser tests on real item texts (EE spec items and one copied in game).

use wrayclast::{parse_item, Item, Modifier};

fn fixture(name: &str) -> Item {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    parse_item(&text).expect("item parses")
}

fn pseudo(item: &Item, id: &str) -> Option<f64> {
    item.pseudo
        .iter()
        .find(|p| p.trade_id == id)
        .map(|p| p.value)
}

fn by_text<'a>(item: &'a Item, text: &str) -> &'a Modifier {
    item.mods
        .iter()
        .find(|m| m.text == text)
        .unwrap_or_else(|| panic!("no mod {text:?} in {:#?}", item.mods))
}

// Catches: plain Ctrl+C lines not matching (number placeholders, leading "+", decimals),
// the local/global resolution of "#% increased Armour" on armour pieces, and pseudo sums.
#[test]
fn rage_star_helmet_plain_copy() {
    let item = fixture("rage_star_helmet.txt");
    assert_eq!(item.rarity.as_deref(), Some("Rare"));
    assert_eq!(item.name.as_deref(), Some("Rage Star"));
    assert_eq!(item.base_type.as_deref(), Some("Wrapped Greathelm"));
    assert_eq!(item.category.as_deref(), Some("Helmet"));
    assert_eq!(item.item_level, Some(20));
    assert_eq!(item.requirements.level, Some(16));
    assert_eq!(item.requirements.str, Some(25));
    assert_eq!(item.sockets, Some(1));
    assert_eq!(item.properties[0].name, "Armour");
    assert_eq!(item.properties[0].numbers, vec![156.0]);
    assert!(item.unparsed.is_empty(), "unparsed: {:?}", item.unparsed);

    assert_eq!(item.mods.len(), 6);
    assert!(item
        .mods
        .iter()
        .all(|m| m.kind == "explicit" && m.trade_id.is_some()));

    let armour = by_text(&item, "31% increased Armour");
    // Local armour stat, not the global "physical_damage_reduction_rating_+%".
    assert_eq!(
        armour.stat_id.as_deref(),
        Some("local_physical_damage_reduction_rating_+%")
    );
    assert_eq!(armour.trade_id.as_deref(), Some("explicit.stat_1062208444"));
    assert_eq!(armour.value, Some(31.0));

    assert_eq!(
        by_text(&item, "+10 to maximum Life").trade_id.as_deref(),
        Some("explicit.stat_3299347043")
    );
    assert_eq!(by_text(&item, "+15 to maximum Mana").value, Some(15.0));
    assert_eq!(
        by_text(&item, "+1 to Level of all Minion Skills").value,
        Some(1.0)
    );
    assert_eq!(
        by_text(&item, "+6% to Lightning Resistance").value,
        Some(6.0)
    );
    assert_eq!(
        by_text(&item, "1.9 Life Regeneration per second").value,
        Some(1.9)
    );

    assert_eq!(
        pseudo(&item, "pseudo.pseudo_total_elemental_resistance"),
        Some(6.0)
    );
    assert_eq!(pseudo(&item, "pseudo.pseudo_total_life"), Some(10.0));
    assert_eq!(pseudo(&item, "pseudo.pseudo_total_mana"), Some(15.0));
}

// Catches: category resolution falling back to the ARMOUR branch for non-armour items, i.e.
// "#% increased Armour" on jewellery must be the global stat.
#[test]
fn increased_armour_on_amulet_is_global() {
    let text = "Item Class: Amulets\nRarity: Rare\nDoom Pendant\nAmber Amulet\n--------\nItem Level: 50\n--------\n31% increased Armour\n";
    let item = parse_item(text).unwrap();
    assert_eq!(item.category.as_deref(), Some("Amulet"));
    let m = by_text(&item, "31% increased Armour");
    assert_eq!(
        m.stat_id.as_deref(),
        Some("physical_damage_reduction_rating_+%")
    );
    assert_eq!(m.trade_id.as_deref(), Some("explicit.stat_2866361420"));
}

// Catches: "reduced" text must match the negated matcher and flip the sign.
#[test]
fn reduced_is_negated() {
    let text = "Item Class: Helmets\nRarity: Rare\nGrim Crown\nWrapped Greathelm\n--------\nItem Level: 20\n--------\n10% reduced Armour\n";
    let item = parse_item(text).unwrap();
    let m = by_text(&item, "10% reduced Armour");
    assert!(m.negated);
    assert_eq!(m.values, vec![10.0]);
    assert_eq!(m.value, Some(-10.0));
    assert_eq!(m.trade_id.as_deref(), Some("explicit.stat_1062208444"));
}

// Catches: advanced headers (affix, tier, name), "Adds X to Y" averaging, ranges, and a
// hybrid header whose two stat lines both inherit it.
#[test]
fn rare_bow_advanced_copy() {
    let item = fixture("rare_bow_advanced.txt");
    assert_eq!(item.category.as_deref(), Some("Bow"));
    assert_eq!(item.base_type.as_deref(), Some("Rider Bow"));
    assert_eq!(item.mods.len(), 5);
    assert!(item.unparsed.is_empty(), "unparsed: {:?}", item.unparsed);

    let light = by_text(&item, "Adds 5(1-5) to 82(62-89) Lightning Damage");
    assert_eq!(light.affix.as_deref(), Some("prefix"));
    assert_eq!(light.tier, Some(4));
    assert_eq!(light.name.as_deref(), Some("Shocking"));
    assert_eq!(light.values, vec![5.0, 82.0]);
    assert_eq!(light.ranges, vec![Some([1.0, 5.0]), Some([62.0, 89.0])]);
    assert_eq!(light.value, Some(43.5));
    assert_eq!(
        light.stat_id.as_deref(),
        Some("local_minimum_added_lightning_damage")
    );

    let radius = by_text(&item, "15% increased Light Radius");
    assert_eq!(radius.affix.as_deref(), Some("suffix"));
    assert_eq!(radius.tier, Some(1));
    assert_eq!(radius.name.as_deref(), Some("of Radiance"));

    // Catches: DPS that drops the second and third ranges of a combined
    // "Elemental Damage" line, or forgets attacks per second.
    let dps: Vec<(&str, f64)> = item.dps.iter().map(|d| (d.id.as_str(), d.value)).collect();
    // (36+61)/2 * 1.2; (27+36 + 9+13 + 5+82)/2 * 1.2; their sum
    assert_eq!(dps, vec![("pdps", 58.2), ("edps", 103.2), ("dps", 161.4)]);
}

// Catches: implicit kind from the advanced header and the elemental pseudo multipliers
// ("to all Elemental Resistances" counts three times).
#[test]
fn rare_ring_with_implicit() {
    let item = fixture("rare_ring_implicit_advanced.txt");
    let imp = by_text(&item, "+8(7-10)% to all Elemental Resistances");
    assert_eq!(imp.kind, "implicit");
    assert_eq!(imp.trade_id.as_deref(), Some("implicit.stat_2901986750"));
    assert_eq!(
        pseudo(&item, "pseudo.pseudo_total_elemental_resistance"),
        Some(8.0 * 3.0 + 15.0)
    );
    assert_eq!(
        pseudo(&item, "pseudo.pseudo_total_cold_resistance"),
        Some(23.0)
    );
    assert_eq!(
        pseudo(&item, "pseudo.pseudo_total_fire_resistance"),
        Some(8.0)
    );
    assert_eq!(pseudo(&item, "pseudo.pseudo_total_strength"), Some(12.0));
    // Strength adds 2 life per point in EE's rule, but only when the item has "+# to maximum Life".
    assert_eq!(pseudo(&item, "pseudo.pseudo_total_life"), None);
}

// Catches: unique flavour text leaking into `unparsed`, and unique category lookup.
#[test]
fn unique_focus() {
    let item = fixture("unique_focus_advanced.txt");
    assert_eq!(item.category.as_deref(), Some("Focus"));
    assert_eq!(item.name.as_deref(), Some("The Eternal Spark"));
    assert_eq!(item.base_type.as_deref(), Some("Crystal Focus"));
    assert_eq!(item.mods.len(), 5);
    assert!(item.unparsed.is_empty(), "unparsed: {:?}", item.unparsed);
}

// Catches: "(rune)" suffix kind, the " — Unscalable Value" suffix, and multi-line flavour text.
#[test]
fn unique_helmet_with_rune() {
    let item = fixture("unique_helmet.txt");
    assert_eq!(item.category.as_deref(), Some("Helmet"));
    let rune = by_text(&item, "18% increased Armour, Evasion and Energy Shield");
    assert_eq!(rune.kind, "rune");
    assert!(rune.trade_id.as_deref().unwrap().starts_with("rune."));
    assert_eq!(
        by_text(&item, "Blood Magic \u{2014} Unscalable Value").stat_ref,
        "Blood Magic"
    );
    assert_eq!(pseudo(&item, "pseudo.pseudo_total_attributes"), Some(30.0));
    assert!(item.unparsed.is_empty(), "unparsed: {:?}", item.unparsed);
}

// Catches: Normal items whose name line carries "Superior", quality and requirements parsing.
#[test]
fn normal_helmet() {
    let item = fixture("normal_helmet.txt");
    assert_eq!(item.base_type.as_deref(), Some("Divine Crown"));
    assert_eq!(item.category.as_deref(), Some("Helmet"));
    assert_eq!(item.quality, Some(9.0));
    assert_eq!(item.requirements.level, Some(75));
    assert_eq!(item.requirements.int, Some(67));
    assert!(item.mods.is_empty());
}

// Catches: Magic base type resolution from a name line with affixes.
#[test]
fn magic_mace() {
    let item = fixture("magic_mace_advanced.txt");
    assert_eq!(item.base_type.as_deref(), Some("Temple Maul"));
    assert_eq!(item.category.as_deref(), Some("Two Hand Mace"));
    assert_eq!(item.mods.len(), 2);
    assert_eq!(item.mods[0].value, Some(25.5));
}

// Catches: fractured/desecrated kinds from header prefixes, enchant/rune/skill kinds from
// suffixes and sections, and the corrupted flag.
#[test]
fn crossbow_all_modifier_kinds() {
    let item = fixture("rare_crossbow_all_kinds_advanced.txt");
    assert!(item.corrupted);
    assert!(item.fractured);
    assert_eq!(item.sockets, Some(2));
    let kinds: Vec<&str> = item.mods.iter().map(|m| m.kind.as_str()).collect();
    for k in [
        "enchant",
        "rune",
        "implicit",
        "skill",
        "fractured",
        "desecrated",
        "explicit",
    ] {
        assert!(kinds.contains(&k), "missing kind {k} in {kinds:?}");
    }
    let frac = by_text(&item, "Adds 10(1-16) to 273(239-300) Lightning Damage");
    assert_eq!(frac.kind, "fractured");
    assert_eq!(frac.trade_id.as_deref(), Some("fractured.stat_3336890334"));
    let des = by_text(&item, "Gain 21(21-27) Mana per enemy killed");
    assert_eq!(des.kind, "desecrated");
    assert_eq!(des.trade_id.as_deref(), Some("desecrated.stat_1368271171"));
    assert_eq!(
        by_text(&item, "Leeches 7.59(7-7.9)% of Physical Damage as Mana").value,
        Some(7.59)
    );
    assert!(item.unparsed.is_empty(), "unparsed: {:?}", item.unparsed);
}

// Catches: garbage input being accepted as an item.
#[test]
fn rejects_non_item_text() {
    assert!(parse_item("hello world\n").is_err());
}
