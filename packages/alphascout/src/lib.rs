//! AlphaScout SDK 8 package: read-only crypto market intelligence via DexScreener.
use aomi_sdk::{Ctx, Outcome, Result, Tool, err, http};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Deserialize)]
struct TokenInfo {
    #[serde(rename = "chainId")]
    chain_id: String,
    #[serde(rename = "dexId")]
    dex_id: String,
    #[serde(rename = "pairAddress")]
    pair_address: String,
    url: Option<String>,
    #[serde(rename = "priceUsd")]
    price_usd: Option<String>,
    #[serde(rename = "baseToken")]
    base_token: BaseToken,
    liquidity: Option<Liquidity>,
    fdv: Option<f64>,
    #[serde(rename = "marketCap")]
    market_cap: Option<f64>,
    volume: Option<Volume>,
    #[serde(rename = "priceChange")]
    price_change: Option<PriceChange>,
    txns: Option<Txns>,
    #[serde(rename = "pairCreatedAt")]
    pair_created_at: Option<i64>,
}
#[derive(Debug, Clone, Deserialize)]
struct BaseToken {
    name: String,
    symbol: String,
    address: Option<String>,
}
#[derive(Debug, Clone, Deserialize)]
struct Liquidity {
    usd: Option<f64>,
}
#[derive(Debug, Clone, Deserialize)]
struct Volume {
    h24: Option<f64>,
    h6: Option<f64>,
    h1: Option<f64>,
}
#[derive(Debug, Clone, Deserialize)]
struct PriceChange {
    h24: Option<f64>,
    h6: Option<f64>,
    h1: Option<f64>,
}
#[derive(Debug, Clone, Deserialize)]
struct TxnCounts {
    buys: Option<u32>,
    sells: Option<u32>,
}
#[derive(Debug, Clone, Deserialize)]
struct Txns {
    h24: Option<TxnCounts>,
    h1: Option<TxnCounts>,
}
#[derive(Deserialize)]
struct SearchResponse {
    pairs: Option<Vec<TokenInfo>>,
}

impl TokenInfo {
    fn age_minutes(&self) -> Option<i64> {
        let created = self.pair_created_at?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()?
            .as_millis() as i64;
        Some((now - created) / 60_000)
    }
    fn liquidity_usd(&self) -> f64 {
        self.liquidity.as_ref().and_then(|v| v.usd).unwrap_or(0.0)
    }
}
#[derive(Clone, Copy)]
enum RiskTier {
    High,
    Elevated,
    Moderate,
    Low,
}
impl RiskTier {
    fn label(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Elevated => "elevated",
            Self::Moderate => "moderate",
            Self::Low => "low",
        }
    }
}
fn assess_risk(t: &TokenInfo) -> (RiskTier, Vec<String>) {
    let mut flags = Vec::new();
    let liq = t.liquidity_usd();
    let age = t.age_minutes();
    let vol = t.volume.as_ref().and_then(|v| v.h24).unwrap_or(0.0);
    let mut points = 0u8;
    if liq < 5_000.0 {
        flags.push("Liquidity under $5k — extremely thin; large slippage risk".into());
        points += 3;
    } else if liq < 25_000.0 {
        flags.push("Liquidity under $25k — thin market depth".into());
        points += 2;
    } else if liq < 100_000.0 {
        flags.push("Liquidity under $100k — moderate depth".into());
        points += 1;
    }
    if let Some(a) = age {
        if a < 30 {
            flags.push(format!(
                "Pair is {a} minutes old — extremely early and unverified"
            ));
            points += 3;
        } else if a < 360 {
            flags.push(format!("Pair is {}h old — early price discovery", a / 60));
            points += 1;
        }
    } else {
        flags.push("Pair creation time unavailable".into());
        points += 1;
    }
    if liq > 0.0 && vol / liq > 20.0 {
        flags.push(format!(
            "24h volume is {:.1}x liquidity — abnormal churn / possible wash trading",
            vol / liq
        ));
        points += 2;
    }
    if let Some(x) = t.txns.as_ref().and_then(|v| v.h24.as_ref()) {
        let b = x.buys.unwrap_or(0) as f64;
        let s = x.sells.unwrap_or(0) as f64;
        let total = b + s;
        if total > 10.0 && s / total > 0.75 {
            flags.push(format!(
                "Sell-heavy: {:.0}% of 24h transactions are sells",
                100.0 * s / total
            ));
            points += 2;
        }
    }
    if let Some(c) = t.price_change.as_ref().and_then(|v| v.h1) {
        if c.abs() > 50.0 {
            flags.push(format!("1h price move {c:+.0}% — extreme volatility"));
            points += 1;
        }
    }
    if flags.is_empty() {
        flags.push("No major heuristic red flags in the available market data".into());
    }
    let tier = match points {
        0..=1 => RiskTier::Low,
        2..=3 => RiskTier::Moderate,
        4..=6 => RiskTier::Elevated,
        _ => RiskTier::High,
    };
    (tier, flags)
}
fn summary(t: &TokenInfo) -> Value {
    let (tier, flags) = assess_risk(t);
    json!({
        "name":t.base_token.name,"symbol":t.base_token.symbol,"chain":t.chain_id,"dex":t.dex_id,
        "pair_address":t.pair_address,"token_address":t.base_token.address,"price_usd":t.price_usd,
        "liquidity_usd":t.liquidity_usd(),"fdv":t.fdv,"market_cap":t.market_cap,
        "volume_24h":t.volume.as_ref().and_then(|v|v.h24),
        "volume_6h":t.volume.as_ref().and_then(|v|v.h6),
        "volume_1h":t.volume.as_ref().and_then(|v|v.h1),
        "price_change_1h":t.price_change.as_ref().and_then(|v|v.h1),
        "price_change_24h":t.price_change.as_ref().and_then(|v|v.h24),
        "pair_age_minutes":t.age_minutes(),"dexscreener_url":t.url,
        "risk_tier":tier.label(),"risk_flags":flags
    })
}
fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
async fn search(query: &str) -> Result<Vec<TokenInfo>> {
    let url = format!(
        "https://api.dexscreener.com/latest/dex/search?q={}",
        encode(query)
    );
    let r = http::get(url).send().await?;
    if r.status() != 200 {
        return Err(err(
            "dexscreener_status",
            format!("DexScreener returned HTTP {}", r.status()),
        ));
    }
    let body: SearchResponse = r.json()?;
    Ok(body.pairs.unwrap_or_default())
}
async fn pair(chain: &str, address: &str) -> Result<TokenInfo> {
    let url = format!(
        "https://api.dexscreener.com/latest/dex/pairs/{}/{}",
        encode(chain),
        encode(address)
    );
    let r = http::get(url).send().await?;
    if r.status() != 200 {
        return Err(err(
            "dexscreener_status",
            format!("DexScreener returned HTTP {}", r.status()),
        ));
    }
    let body: SearchResponse = r.json()?;
    body.pairs
        .and_then(|mut pairs| {
            if pairs.is_empty() {
                None
            } else {
                Some(pairs.remove(0))
            }
        })
        .ok_or_else(|| {
            err(
                "pair_not_found",
                format!("No pair found for {chain}/{address}"),
            )
        })
}
fn sort_newest(pairs: &mut Vec<TokenInfo>) {
    pairs.sort_by(|a, b| {
        b.pair_created_at
            .unwrap_or(0)
            .cmp(&a.pair_created_at.unwrap_or(0))
    });
}
#[derive(Deserialize, schemars::JsonSchema)]
pub struct ScoutArgs {
    /// Chain or search term such as base, ethereum or solana. Defaults to base.
    query: Option<String>,
    /// Maximum pair age in minutes. Defaults to 60, maximum 1440.
    max_age_minutes: Option<i64>,
    /// Maximum number of pairs. Defaults to 10, maximum 25.
    limit: Option<usize>,
}
pub struct ScoutNewTokens;
impl Tool for ScoutNewTokens {
    const NAME: &'static str = "scout_new_tokens";
    const DESCRIPTION: &'static str = "Search DexScreener, then sort and filter returned pairs by pair creation time to discover recent token launches. Returns live market data and heuristic risk flags.";
    type Args = ScoutArgs;
    async fn run(a: ScoutArgs, _ctx: &Ctx) -> Result<Outcome> {
        let q = a.query.unwrap_or_else(|| "base".into());
        let age = a.max_age_minutes.unwrap_or(60).clamp(1, 1440);
        let limit = a.limit.unwrap_or(10).clamp(1, 25);
        let mut ps = search(&q).await?;
        sort_newest(&mut ps);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| err("clock", e.to_string()))?
            .as_millis() as i64;
        let selected: Vec<Value> = ps
            .into_iter()
            .filter(|p| {
                p.pair_created_at
                    .map(|ts| {
                        let a = (now - ts) / 60_000;
                        a >= 0 && a <= age
                    })
                    .unwrap_or(false)
            })
            .take(limit)
            .map(|p| summary(&p))
            .collect();
        Ok(Outcome::data(
            json!({"count":selected.len(),"query":q,"max_age_minutes":age,"tokens":selected,"discovery_limit":"DexScreener search results are a sample, not a complete new-pair feed."}),
        ))
    }
}
#[derive(Deserialize, schemars::JsonSchema)]
pub struct PairArgs {
    /// DexScreener chain ID, e.g. base, ethereum or solana.
    chain_id: String,
    /// DexScreener pair address (not token contract address).
    pair_address: String,
}
pub struct AnalyzeToken;
impl Tool for AnalyzeToken {
    const NAME: &'static str = "analyze_token";
    const DESCRIPTION: &'static str = "Fetch one DexScreener pair and return detailed market metrics, a heuristic risk tier, and risk flags. This is not a contract audit.";
    type Args = PairArgs;
    async fn run(a: PairArgs, _ctx: &Ctx) -> Result<Outcome> {
        Ok(Outcome::data(summary(
            &pair(&a.chain_id, &a.pair_address).await?,
        )))
    }
}
pub struct PitchToken;
impl Tool for PitchToken {
    const NAME: &'static str = "pitch_token";
    const DESCRIPTION: &'static str = "Prepare a structured research brief for a token pair, including heuristic risk flags and a manual due-diligence checklist. Not financial advice.";
    type Args = PairArgs;
    async fn run(a: PairArgs, _ctx: &Ctx) -> Result<Outcome> {
        let t = pair(&a.chain_id, &a.pair_address).await?;
        let s = summary(&t);
        Ok(Outcome::data(
            json!({"market_snapshot":s,"research_thesis":"Evaluate the project only after independent due diligence. Market metrics alone cannot establish token safety or fundamental value.","diligence_checklist":["Verify contract ownership, privileged roles and upgradeability","Check top-holder concentration and wallet clustering","Verify LP lock/burn status and liquidity withdrawal controls","Inspect deployer history and prior launches","Test for honeypot, transfer restrictions, taxes and blacklist logic","Verify official project channels and team claims"],"diligence_note":"These contract, holder, LP and deployer checks are not automated by this package."}),
        ))
    }
}
pub struct HighConvictionPicks;
#[derive(Deserialize, schemars::JsonSchema)]
pub struct PicksArgs {
    /// Chain or search term. Defaults to base.
    query: Option<String>,
    /// Maximum pair age in minutes. Defaults to 360, maximum 1440.
    max_age_minutes: Option<i64>,
}
impl Tool for HighConvictionPicks {
    const NAME: &'static str = "high_conviction_picks";
    const DESCRIPTION: &'static str = "Rank recent DexScreener pairs by liquidity and heuristic risk signals. High conviction means relatively stronger market signals only, not a buy recommendation.";
    type Args = PicksArgs;
    async fn run(a: PicksArgs, _ctx: &Ctx) -> Result<Outcome> {
        let q = a.query.unwrap_or_else(|| "base".into());
        let age = a.max_age_minutes.unwrap_or(360).clamp(1, 1440);
        let mut ps = search(&q).await?;
        sort_newest(&mut ps);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| err("clock", e.to_string()))?
            .as_millis() as i64;
        let mut scored: Vec<(u8, f64, Value)> = ps
            .into_iter()
            .filter(|p| {
                p.pair_created_at
                    .map(|ts| {
                        let m = (now - ts) / 60_000;
                        m >= 0 && m <= age
                    })
                    .unwrap_or(false)
            })
            .map(|p| {
                let (tier, _) = assess_risk(&p);
                let risk = match tier {
                    RiskTier::Low => 0,
                    RiskTier::Moderate => 1,
                    RiskTier::Elevated => 2,
                    RiskTier::High => 3,
                };
                (risk, p.liquidity_usd(), summary(&p))
            })
            .filter(|(_, liq, _)| *liq >= 10_000.0)
            .collect();
        scored.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
        });
        let picks: Vec<Value> = scored.into_iter().take(5).map(|(_, _, v)| v).collect();
        Ok(Outcome::data(
            json!({"count":picks.len(),"query":q,"max_age_minutes":age,"ranking":"heuristic risk tier ascending, then liquidity descending","tokens":picks,"warning":"Relative market-data ranking only; not a buy signal and not a contract audit."}),
        ))
    }
}
aomi_sdk::package!(
    ScoutNewTokens,
    AnalyzeToken,
    PitchToken,
    HighConvictionPicks
);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_fixtures() {
        aomi_sdk::testing::run_fixtures!("fixtures");
    }
}
