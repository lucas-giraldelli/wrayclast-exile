//! Currency rates to Exalted Orbs from poe.ninja's PoE2 exchange overview.

use crate::trade::{cache_path, encode_league, http_get_json};
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

const NINJA: &str = "https://poe.ninja/poe2/api/economy/exchange/current/overview";
const TTL_SECS: u64 = 30 * 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rate {
    pub name: Option<String>,
    /// Value of one unit in Exalted Orbs.
    pub exalted: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rates {
    pub league: String,
    pub fetched_at: u64,
    pub source: String,
    /// Exalted Orbs per Divine Orb.
    pub divine_in_exalted: Option<f64>,
    pub rates: BTreeMap<String, Rate>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn fetch(league: &str) -> Result<Rates> {
    let url = format!("{NINJA}?league={}&type=Currency", encode_league(league));
    let v = http_get_json(&url)?;
    // `primaryValue` is in the primary currency (Divine Orb); `core.rates.exalted` is
    // exalted per primary.
    let primary = v["core"]["primary"]
        .as_str()
        .unwrap_or("divine")
        .to_string();
    let ex_per_primary = v["core"]["rates"]["exalted"]
        .as_f64()
        .ok_or_else(|| anyhow!("poe.ninja: no exalted rate in the response (league {league:?})"))?;
    let mut names = BTreeMap::new();
    for list in [&v["items"], &v["core"]["items"]] {
        for it in list.as_array().into_iter().flatten() {
            if let (Some(id), Some(name)) = (it["id"].as_str(), it["name"].as_str()) {
                names.insert(id.to_string(), name.to_string());
            }
        }
    }
    let mut rates = BTreeMap::new();
    for line in v["lines"].as_array().into_iter().flatten() {
        let (Some(id), Some(pv)) = (line["id"].as_str(), line["primaryValue"].as_f64()) else {
            continue;
        };
        rates.insert(
            id.to_string(),
            Rate {
                name: names.get(id).cloned(),
                exalted: pv * ex_per_primary,
            },
        );
    }
    rates.entry(primary.clone()).or_insert(Rate {
        name: names.get(&primary).cloned(),
        exalted: ex_per_primary,
    });
    rates.insert(
        "exalted".into(),
        Rate {
            name: Some("Exalted Orb".into()),
            exalted: 1.0,
        },
    );
    Ok(Rates {
        league: league.to_string(),
        fetched_at: now(),
        source: url,
        divine_in_exalted: rates.get("divine").map(|r| r.exalted),
        rates,
    })
}

/// Rates for a league, from the cache when it is younger than 30 minutes.
pub fn get(league: &str, refresh: bool) -> Result<Rates> {
    let path = cache_path("rates.json");
    if !refresh {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(cached) = serde_json::from_str::<Rates>(&text) {
                if cached.league == league && now().saturating_sub(cached.fetched_at) < TTL_SECS {
                    return Ok(cached);
                }
            }
        }
    }
    let rates = fetch(league)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&path, serde_json::to_string_pretty(&rates)?)?;
    Ok(rates)
}
