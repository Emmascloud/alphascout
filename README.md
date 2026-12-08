# AlphaScout — Aomi SDK 8 Crypto Intelligence Agent

AlphaScout discovers recent token pairs, summarizes live DexScreener market data, evaluates observable market-risk signals, and prepares structured research briefs. The Aomi-native entry point is the SDK 8 package under `packages/alphascout/`, connected to the `alphascout` agent in the root `aomi.toml`.

The legacy Rust/Axum backend, Telegram bot, static UI and original market-analysis source are retained for compatibility while the Aomi integration is migrated.

## SDK 8 setup

Prerequisites: Node.js/npm, Aomi SDK 8 CLI v2, Rust, and the `wasm32-wasip2` target.

```sh
npm install -g @aomi-labs/cli@2
rustup target add wasm32-wasip2

# Authenticate with the builder key created in Aomi Staging.
export AOMI_BUILDER_KEY='set-this-in-your-private-shell'
export AOMI_BUILD_URL=https://staging.aomi.build

aomi build whoami
```

Use the publisher slug returned by `aomi build whoami` to replace both `REPLACE_WITH_BUILDER_PUBLISHER` placeholders in `aomi.toml`. Never commit the builder key.

## Validate

```sh
aomi build doctor
aomi build test
cargo test --manifest-path packages/alphascout/Cargo.toml
```

## Publish and promote

Publish the package before the agent that depends on it:

```sh
aomi build publish --package alphascout --promote
aomi build publish --agent alphascout --promote
```

Review `aomi build --help` and `aomi build whoami` against the installed CLI before publication. Releases are immutable; promotion makes the selected release live.

## Aomi tools

- `scout_new_tokens` — search DexScreener and filter the returned sample by pair age.
- `analyze_token` — detailed market metrics and heuristic risk read for a pair.
- `pitch_token` — research brief and due-diligence checklist.
- `high_conviction_picks` — relative ranking by heuristic risk tier and liquidity.

## Data limitations

The new-launch scanner uses DexScreener's search endpoint, sorts the returned sample by pair creation timestamp, and filters it. It is not a complete new-pair firehose. Risk scoring uses observable market data only. It does not verify contract ownership, holder concentration, LP lock, deployer history, honeypot behavior, taxes or blacklist logic. AlphaScout is a research tool, not financial advice or a trading signal.

## Legacy services

- `backend/` — existing Axum backend.
- `apps/telegram-bot/` — existing Telegram interface.
- `assets/` — existing web UI and screenshots.
- `crates/alphascout-agent/` — legacy Aomi dynamic-plugin implementation, retained during migration.
