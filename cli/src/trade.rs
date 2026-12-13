//! Official trade2 API: query building, search, fetch and rate-limit handling.

use crate::item::Item;
use crate::pseudo::{feeds_pseudo, DEFAULT_PSEUDOS};
use anyhow::{anyhow, bail, Context as _, Result};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const USER_AGENT: &str = "wrayclast-exile/0.1";
const API: &str = "https://www.pathofexile.com/api/trade2";
const SITE: &str = "https://www.pathofexile.com/trade2/search/poe2";
/// Search below the item's value by this fraction.
const SEARCH_MARGIN: f64 = 0.10;
/// The fetch endpoint takes at most 10 ids per call.
const FETCH_CHUNK: usize = 10;

#[derive(Debug, Clone, Serialize)]
pub struct SelectedStat {
    /// Mod index, or `None` for a pseudo total.
    pub mod_index: Option<usize>,
    pub trade_id: String,
    pub text: String,
    pub value: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub option: Option<f64>,
}

/// One selection token from `--select`: a mod index, a pseudo id, or a weapon
/// DPS (`dps`, `pdps`, `edps`).
pub enum Selector {
    Mod(usize),
    Pseudo(String),
    Dps(String),
}

pub fn parse_selectors(s: &str) -> Result<Vec<Selector>> {
    s.split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| match t.parse::<usize>() {
            Ok(n) => Ok(Selector::Mod(n)),
            Err(_) if matches!(t, "dps" | "pdps" | "edps") => Ok(Selector::Dps(t.to_string())),
            Err(_) if t.starts_with("pseudo") => {
                let id = if t.starts_with("pseudo.") {
                    t.to_string()
                } else {
                    format!("pseudo.{t}")
                };
                Ok(Selector::Pseudo(id))
            }
            Err(_) => Err(anyhow!(
                "invalid selector {t:?}: use a mod index, a pseudo id, dps, pdps or edps"
            )),
        })
        .collect()
}

fn decimals(value: f64, dp: bool) -> i32 {
    if !dp || value.abs() >= 10.0 {
        0
    } else if value.abs() < 2.3 {
        2
    } else {
        1
    }
}

/// EE's `percentRoll`: value +/- percent of |value|, then floor/ceil to the shown precision.
fn percent_roll(value: f64, percent: f64, ceil: bool, dp: bool) -> f64 {
    let res = value + value.abs() * percent;
    let k = 10f64.powi(decimals(value, dp));
    let x = (res + f64::EPSILON) * k;
    (if ceil { x.ceil() } else { x.floor() }) / k
}

/// Min/max for a stat: 10% toward the worse side, clamped to the known roll range.
fn bounds_for(
    value: f64,
    better: i32,
    dp: bool,
    range: Option<(f64, f64)>,
) -> (Option<f64>, Option<f64>) {
    match better {
        b if b > 0 => {
            let mut min = percent_roll(value, -SEARCH_MARGIN, false, dp);
            if let Some((lo, _)) = range {
                min = min.max(percent_roll(lo, 0.0, false, dp));
            }
            (Some(min), None)
        }
        b if b < 0 => {
            let mut max = percent_roll(value, SEARCH_MARGIN, true, dp);
            if let Some((_, hi)) = range {
                max = max.min(percent_roll(hi, 0.0, true, dp));
            }
            (None, Some(max))
        }
        _ => (Some(value), Some(value)),
    }
}

/// The stats that go into the query.
pub fn select_stats(item: &Item, selectors: Option<&[Selector]>) -> Result<Vec<SelectedStat>> {
    let mut out = Vec::new();
    let push_mod = |out: &mut Vec<SelectedStat>, i: usize| -> Result<()> {
        let m = item.mods.get(i).ok_or_else(|| {
            anyhow!(
                "mod index {i} out of range (item has {} mods)",
                item.mods.len()
            )
        })?;
        let trade_id = m.trade_id.clone().ok_or_else(|| {
            anyhow!(
                "mod {i} ({:?}) has no trade stat id for kind {}",
                m.text,
                m.kind
            )
        })?;
        let (min, max, option) = if m.trade_option {
            (None, None, m.option)
        } else if let Some(v) = m.value {
            let range = match (m.min, m.max) {
                (Some(a), Some(b)) if m.ranges.iter().any(Option::is_some) => Some((a, b)),
                _ => None,
            };
            let (a, b) = bounds_for(v, m.better, m.dp, range);
            (a, b, None)
        } else {
            (None, None, None)
        };
        out.push(SelectedStat {
            mod_index: Some(i),
            trade_id,
            text: m.text.clone(),
            value: m.value,
            min,
            max,
            option,
        });
        Ok(())
    };
    let push_pseudo = |out: &mut Vec<SelectedStat>, id: &str| -> Result<()> {
        let p = item
            .pseudo
            .iter()
            .find(|p| p.trade_id == id)
            .ok_or_else(|| anyhow!("pseudo {id} does not exist on this item"))?;
        let (min, max) = bounds_for(p.value, 1, false, None);
        out.push(SelectedStat {
            mod_index: None,
            trade_id: p.trade_id.clone(),
            text: p.stat_ref.replace('#', &p.value.to_string()),
            value: Some(p.value),
            min,
            max,
            option: None,
        });
        Ok(())
    };

    // weapon DPS goes to the equipment filters, under a "weapon." id
    let push_dps = |out: &mut Vec<SelectedStat>, id: &str| -> Result<()> {
        let d = item
            .dps
            .iter()
            .find(|d| d.id == id)
            .ok_or_else(|| anyhow!("{id} does not apply to this item"))?;
        let (min, max) = bounds_for(d.value, 1, false, None);
        out.push(SelectedStat {
            mod_index: None,
            trade_id: format!("weapon.{}", d.id),
            text: format!("{} {}", d.value, d.label),
            value: Some(d.value),
            min,
            max,
            option: None,
        });
        Ok(())
    };

    match selectors {
        Some(sel) => {
            for s in sel {
                match s {
                    Selector::Mod(i) => push_mod(&mut out, *i)?,
                    Selector::Pseudo(id) => push_pseudo(&mut out, id)?,
                    Selector::Dps(id) => push_dps(&mut out, id)?,
                }
            }
        }
        None => {
            // a weapon is priced by its damage first; its local damage mods
            // only make up that number, so they are left out
            let weapon = item.dps.iter().any(|d| d.id == "dps");
            if weapon {
                push_dps(&mut out, "dps")?;
            }
            for p in &item.pseudo {
                if DEFAULT_PSEUDOS.contains(&p.trade_id.as_str()) {
                    push_pseudo(&mut out, &p.trade_id)?;
                }
            }
            for m in &item.mods {
                let good_tier = m.tier.is_some_and(|t| t <= 2);
                let explicit = matches!(
                    m.kind.as_str(),
                    "explicit" | "fractured" | "desecrated" | "crafted"
                );
                let local_damage = weapon && m.stat_id.as_deref().is_some_and(feeds_dps);
                if good_tier
                    && explicit
                    && !local_damage
                    && m.trade_id.is_some()
                    && !feeds_pseudo(&m.stat_ref)
                {
                    push_mod(&mut out, m.index)?;
                }
            }
        }
    }
    Ok(out)
}

/// Local weapon mods whose effect is already in the weapon's DPS: added damage,
/// increased physical damage, attack speed.
fn feeds_dps(stat_id: &str) -> bool {
    stat_id.starts_with("local_minimum_added_")
        || stat_id.starts_with("local_maximum_added_")
        || matches!(stat_id, "local_physical_damage_+%" | "local_attack_speed_+%")
}

/// Build the trade2 search body.
pub fn build_query(item: &Item, stats: &[SelectedStat], all_listings: bool) -> Result<Value> {
    let mut query = json!({
        "status": { "option": if all_listings { "available" } else { "securable" } },
        "stats": [{ "type": "and", "filters": [] }],
        "filters": {},
    });
    let rarity = item.rarity.as_deref().unwrap_or("");
    if rarity == "Unique" {
        if let Some(n) = &item.name {
            query["name"] = json!(n);
        }
        if let Some(b) = &item.base_type {
            query["type"] = json!(b);
        }
    } else {
        let base = item
            .base_type
            .as_ref()
            .ok_or_else(|| anyhow!("could not determine the base type"))?;
        query["type"] = json!(base);
        if matches!(rarity, "Normal" | "Magic" | "Rare") {
            query["filters"]["type_filters"] =
                json!({ "filters": { "rarity": { "option": "nonunique" } } });
        }
    }
    let mut equipment = serde_json::Map::new();
    for s in stats.iter().filter(|s| s.trade_id.starts_with("weapon.")) {
        let mut value = serde_json::Map::new();
        if let Some(m) = s.min {
            value.insert("min".into(), json!(m));
        }
        equipment.insert(s.trade_id["weapon.".len()..].to_string(), Value::Object(value));
    }
    if !equipment.is_empty() {
        query["filters"]["equipment_filters"] = json!({ "filters": equipment });
    }
    let filters: Vec<Value> = stats
        .iter()
        .filter(|s| !s.trade_id.starts_with("weapon."))
        .map(|s| {
            let mut value = serde_json::Map::new();
            if let Some(o) = s.option {
                value.insert("option".into(), json!(o));
            }
            if let Some(m) = s.min {
                value.insert("min".into(), json!(m));
            }
            if let Some(m) = s.max {
                value.insert("max".into(), json!(m));
            }
            json!({ "id": s.trade_id, "value": value, "disabled": false })
        })
        .collect();
    query["stats"][0]["filters"] = Value::Array(filters);
    Ok(json!({ "query": query, "sort": { "price": "asc" } }))
}

pub fn encode_league(league: &str) -> String {
    let mut out = String::new();
    for b in league.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn trade_url(league: &str, query_id: &str) -> String {
    format!("{SITE}/{}/{query_id}", encode_league(league))
}

fn cache_dir() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("wrayclast")
}

pub fn cache_path(name: &str) -> PathBuf {
    cache_dir().join(name)
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Remember across runs when the API told us to back off.
fn blocked_until() -> u64 {
    std::fs::read_to_string(cache_path("trade-blocked-until"))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

fn set_blocked_for(secs: u64) {
    let _ = std::fs::create_dir_all(cache_dir());
    let until = now() + secs;
    if until > blocked_until() {
        let _ = std::fs::write(cache_path("trade-blocked-until"), until.to_string());
    }
}

fn check_not_blocked() -> Result<()> {
    let until = blocked_until();
    let t = now();
    if until > t {
        bail!(
            "trade API rate limit: wait {} more seconds before searching again",
            until - t
        );
    }
    Ok(())
}

/// Seconds to wait before the next request according to the `X-Rate-Limit-*` headers
/// (0 when there is room). `header` looks up a header by lower-case name.
///
/// Each rule header is `hits:period:penalty,...` and its `-state` twin is
/// `current_hits:period:active_penalty,...`.
pub fn limit_wait(header: impl Fn(&str) -> Option<String>) -> u64 {
    let Some(rules) = header("x-rate-limit-rules") else {
        return 0;
    };
    let mut wait = 0u64;
    for rule in rules.split(',').map(str::trim).filter(|r| !r.is_empty()) {
        let rule = rule.to_ascii_lowercase();
        let limits = header(&format!("x-rate-limit-{rule}")).unwrap_or_default();
        let states = header(&format!("x-rate-limit-{rule}-state")).unwrap_or_default();
        for (limit, state) in limits.split(',').zip(states.split(',')) {
            let l: Vec<u64> = limit
                .split(':')
                .filter_map(|x| x.trim().parse().ok())
                .collect();
            let s: Vec<u64> = state
                .split(':')
                .filter_map(|x| x.trim().parse().ok())
                .collect();
            if l.len() < 3 || s.len() < 3 {
                continue;
            }
            let (max_hits, period) = (l[0], l[1]);
            let (hits, active_penalty) = (s[0], s[2]);
            if active_penalty > 0 {
                wait = wait.max(active_penalty);
            } else if hits >= max_hits {
                wait = wait.max(period);
            }
        }
    }
    wait
}

/// `limit_wait` for a response, recording any wait for later runs.
fn rate_limit_wait(resp: &ureq::Response) -> u64 {
    let wait = limit_wait(|name| resp.header(name).map(String::from));
    if wait > 0 {
        set_blocked_for(wait);
    }
    wait
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(20))
        .build()
}

fn handle(
    result: std::result::Result<ureq::Response, ureq::Error>,
    what: &str,
) -> Result<(Value, u64)> {
    match result {
        Ok(resp) => {
            let wait = rate_limit_wait(&resp);
            let body: Value = serde_json::from_str(&resp.into_string()?)
                .with_context(|| format!("{what}: invalid JSON"))?;
            if let Some(err) = body.get("error") {
                bail!(
                    "{what}: {}",
                    err["message"].as_str().unwrap_or("unknown error")
                );
            }
            Ok((body, wait))
        }
        Err(ureq::Error::Status(code, resp)) => {
            let retry = resp
                .header("retry-after")
                .and_then(|s| s.trim().parse::<u64>().ok());
            let wait = rate_limit_wait(&resp).max(retry.unwrap_or(0));
            if code == 429 {
                let wait = if wait == 0 { 60 } else { wait };
                set_blocked_for(wait);
                bail!("{what}: rate limited by the trade API (HTTP 429); wait {wait} seconds before trying again");
            }
            let text = resp.into_string().unwrap_or_default();
            let msg = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|v| v["error"]["message"].as_str().map(String::from))
                .unwrap_or_else(|| text.chars().take(200).collect());
            bail!("{what}: HTTP {code}: {msg}")
        }
        Err(e) => Err(anyhow!("{what}: {e}")),
    }
}

#[derive(Debug, Serialize)]
pub struct Listing {
    pub id: String,
    pub price_amount: Option<f64>,
    pub price_currency: Option<String>,
    pub instant_buyout: bool,
    pub item_level: Option<u64>,
    pub indexed: Option<String>,
    pub seller: Option<String>,
    /// online, afk or offline
    pub seller_status: String,
}

#[derive(Debug, Serialize)]
pub struct SearchOutput {
    pub league: String,
    pub status: String,
    pub total: u64,
    pub query_id: String,
    pub url: String,
    pub selected: Vec<SelectedStat>,
    pub query: Value,
    pub listings: Vec<Listing>,
    /// Set when fewer listings were fetched than requested because of rate limits.
    pub note: Option<String>,
}

fn to_listing(r: &Value) -> Listing {
    let listing = &r["listing"];
    let online = &listing["account"]["online"];
    let seller_status = if online.is_null() {
        "offline"
    } else if online["status"].as_str() == Some("afk") {
        "afk"
    } else {
        "online"
    };
    Listing {
        id: r["id"].as_str().unwrap_or_default().to_string(),
        price_amount: listing["price"]["amount"].as_f64(),
        price_currency: listing["price"]["currency"].as_str().map(String::from),
        instant_buyout: !listing["fee"].is_null(),
        item_level: r["item"]["ilvl"].as_u64(),
        indexed: listing["indexed"].as_str().map(String::from),
        seller: listing["account"]["name"].as_str().map(String::from),
        seller_status: seller_status.to_string(),
    }
}

/// Run a search and fetch up to `limit` listings.
pub fn search(
    league: &str,
    body: Value,
    selected: Vec<SelectedStat>,
    limit: usize,
) -> Result<SearchOutput> {
    check_not_blocked()?;
    let agent = agent();
    let url = format!("{API}/search/poe2/{}", encode_league(league));
    let (res, mut wait) = handle(
        agent
            .post(&url)
            .set("Content-Type", "application/json")
            .set("Accept", "application/json")
            .send_string(&body.to_string()),
        "search",
    )?;
    let query_id = res["id"]
        .as_str()
        .ok_or_else(|| anyhow!("search: no query id"))?
        .to_string();
    let total = res["total"].as_u64().unwrap_or(0);
    let ids: Vec<String> = res["result"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .take(limit)
                .collect()
        })
        .unwrap_or_default();

    let mut listings = Vec::new();
    let mut note = None;
    for chunk in ids.chunks(FETCH_CHUNK) {
        if wait > 0 {
            note = Some(format!(
                "stopped fetching after {} listings: rate limit reached, wait {wait} seconds",
                listings.len()
            ));
            break;
        }
        let url = format!("{API}/fetch/{}?query={query_id}", chunk.join(","));
        let (res, w) = handle(
            agent.get(&url).set("Accept", "application/json").call(),
            "fetch",
        )?;
        wait = w;
        if let Some(arr) = res["result"].as_array() {
            listings.extend(arr.iter().filter(|r| !r.is_null()).map(to_listing));
        }
    }

    Ok(SearchOutput {
        league: league.to_string(),
        status: body["query"]["status"]["option"]
            .as_str()
            .unwrap_or("")
            .to_string(),
        total,
        url: trade_url(league, &query_id),
        query_id,
        selected,
        query: body,
        listings,
        note,
    })
}

pub fn http_get_json(url: &str) -> Result<Value> {
    let resp = agent()
        .get(url)
        .set("Accept", "application/json")
        .call()
        .map_err(|e| anyhow!("GET {url}: {e}"))?;
    Ok(serde_json::from_str(&resp.into_string()?)?)
}
