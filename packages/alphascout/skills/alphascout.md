# AlphaScout Crypto Intelligence

Use this package when a user asks to discover new token launches, analyze a DexScreener pair, compare recent launches, or prepare a research pitch.

## Tool selection
- Use `scout_new_tokens` for new-launch discovery, scoped by chain or search query and maximum age.
- Use `analyze_token` for a detailed market-data risk read on a specific pair. It requires `chain_id` and `pair_address`.
- Use `pitch_token` for a structured research brief and due-diligence checklist.
- Use `high_conviction_picks` for a shortlist ranked by liquidity and heuristic risk, not a buy recommendation.

## Evidence and limitations
All live market facts must come from DexScreener responses returned by the tools. Do not infer missing values. Pair discovery uses the DexScreener search endpoint, then sorts and filters the returned sample by pair creation timestamp; it is not a complete new-pair firehose.

Risk flags use observable market data: liquidity depth, pair age, volume/liquidity ratio, buy/sell transaction skew, and short-term volatility. This is not a contract audit. Contract ownership, holder concentration, LP lock, deployer history, honeypot behavior, and tax/blacklist logic are not verified.

Always put the risk tier and flags before positive price action. State that AlphaScout is a research aid, not financial advice, and that low heuristic risk does not mean a token is safe.
