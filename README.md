<p align="center"><img src="assets/nemo-logo.svg" alt="nemo" width="420"></p>

# Nemo

Voice-first handoffs for teams. Hold a hotkey, say what you need, and Nemo posts it in the right
channel on Slack, Microsoft Teams, Google Chat or Discord with the right person tagged, opens or updates the ticket in your tracker, and keeps
following up until someone owns it.

> "Aman ko bolo staging deploy kar de, devops me ticket bana do, 2 ghante me check karna, nahi kare to Rahul ko batana"

Nemo shows a preview (`#devops @Aman`, *New Jira ticket in DEVOPS*, *Check in 2h · then Rahul*),
asks "Bhej doon?", and on "haan":

1. creates the ticket (or comments on an existing one, e.g. "DEVOPS-12 me add kar do") and assigns it,
2. posts to the chat platform with the mention and the ticket link (say "teams me" or "discord pe" to pick one),
3. delivers it to Aman's laptop if he runs Nemo: a card with **Accept / Busy / Done**, read aloud,
4. reminds Aman if nobody answers by the follow-up time (in Nemo and in the Slack thread), then escalates to Rahul,
5. tells you what happened: delivered, heard, accepted, busy, done, reminded, escalated.

Every handoff, with its ticket link, owner and history, is listed in the app under **Handoffs**.

Speech-to-text and the language model run **on the laptop**. English, Hinglish, Hindi and Urdu are supported.

## Design docs

- [High-level design](docs/HLD.md): system context, components, flows, data, security, deployment, limits
- [Low-level design](docs/LLD.md): modules, types, protocol, state machines, R2 layout, algorithms, threads, tests

## Layout

| Path | What |
|---|---|
| `desktop/` | The app (Rust, [Rune](https://github.com/anomalyco/rune) UI): hotkey, mic, Whisper, local LLM, routing, Slack, trackers |
| `relay/` | Small server (Rust, tonic gRPC): live delivery between laptops, handoff records, follow-ups, Slack OAuth broker |
| `proto/nemo.proto` | The protocol between the app and the relay |
| `frontend/` | Marketing site (React + Tailwind) with the animated product demo |

## How data is kept

- **Account tokens** (Slack, Teams, Google Chat, Discord, Plane, Jira, Linear) are stored only in the laptop's OS keychain. They
  are never stored on the relay or in R2. On a new laptop, press Connect again.
- **Handoff records** and messages waiting for an offline laptop are stored in Cloudflare R2 only,
  and deleted **30 days** after they were created (the relay sweeps hourly; adding a 30-day
  lifecycle rule on the bucket is a good second guard).
- Nothing about chats is written to the laptop's disk. Voice never leaves the laptop.

## Requirements

- macOS on Apple Silicon (Metal). Windows/Linux builds are not done yet (`say` and `sysctl` are macOS-only).
- Rust **1.99.1** (pinned in `rust-toolchain.toml`)
- `protoc` (`brew install protobuf`)
- `llama-server` from llama.cpp (`brew install llama.cpp`)

## Run the app

```sh
cp desktop/.env.example desktop/.env    # relay URL, llama-server path, LLM port
cargo run -p nemo --release
```

In the window:

1. **AI models.** Download a voice model and an AI model. The recommended pick depends on your RAM.
2. **Accounts.** Connect Slack, Teams, Google Chat or Discord (opens the browser). Optionally connect Plane, Jira or Linear with an API key.
3. Hold **alt+space** and speak.

Headless UI snapshots: `cargo run -p nemo -- --snap out.png --scene handoffs --settle --scale 2`
(scenes are listed in `desktop/src/ui.rs`).

## Run the relay

```sh
cp relay/.env.example relay/.env        # fill in every value
cargo run -p nemo-relay --release
```

| Variable | Purpose |
|---|---|
| `NEMO_RELAY_ADDR` | Listen address, e.g. `0.0.0.0:7443` |
| `NEMO_TLS_CERT`, `NEMO_TLS_KEY` | PEM files. Required unless the address is loopback |
| `NEMO_PUBLIC_URL` | Public https base. Slack redirects to `<this>/oauth/slack/callback` |
| `SLACK_CLIENT_ID`, `SLACK_CLIENT_SECRET` | Slack app (api.slack.com/apps) |
| `MS_CLIENT_ID`, `MS_CLIENT_SECRET` | Microsoft Entra ID app registration (multitenant) for Teams |
| `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` | Google Cloud OAuth client (Web application) for Google Chat |
| `DISCORD_CLIENT_ID`, `DISCORD_CLIENT_SECRET`, `DISCORD_BOT_TOKEN` | Discord application with a bot |
| `R2_ACCOUNT_ID`, `R2_BUCKET`, `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY` | Cloudflare R2 bucket for records |

Each chat provider is on when all of its values are set and off when they are all empty; at least
one is required. The relay refuses to start if a required value is missing or a provider is half set.

### Provider setup (once per provider you turn on)

Every redirect URL has the form `<NEMO_PUBLIC_URL>/oauth/<provider>/callback`.

- **Slack:** user token scopes `chat:write`, `users:read`, `users:read.email`, `channels:read`,
  `groups:read`; redirect `…/oauth/slack/callback`; turn on **Manage Distribution**.
- **Microsoft Teams:** an Entra ID app registration for any organisation's accounts, a client
  secret, redirect `…/oauth/teams/callback`, and delegated Graph permissions `User.Read`,
  `User.ReadBasic.All`, `Team.ReadBasic.All`, `Channel.ReadBasic.All`, `ChannelMessage.Send`,
  `TeamMember.Read.All`, `offline_access`. `TeamMember.Read.All` needs admin consent in each tenant.
- **Google Chat:** a Google Cloud project with the Chat API (configured as a Chat app) and People
  API enabled, an OAuth client of type Web application, redirect `…/oauth/gchat/callback`. Users
  must be on Google Workspace.
- **Discord:** an application with a bot, redirect `…/oauth/discord/callback`, and the
  **Server Members Intent** enabled. Connecting adds Nemo's bot to the chosen server. Discord only
  lets bots post, so messages appear from the bot as "**Name**: message".

## Tests

```sh
cargo test --workspace
```

## Status

Working and tested: voice pipeline, routing, the relay (delivery, records, reminders, escalation,
30-day retention), and the UI.

Not yet verified against live services: the OAuth round trips, the Slack, Teams, Google Chat and
Discord API calls, and the Plane, Jira and Linear API calls.

Not built yet:
- WhatsApp
- DMs on Teams, Google Chat and Discord (Slack only for now)
- a team directory (route "the DevOps team" to a person)
- team-wide escalation rules
- closing the ticket when the owner marks it Done
- Windows and Linux builds

## Website

`frontend/` is the marketing site, React + Tailwind CSS v4 on Vite: home, features, how it works,
integrations, voice guide, use cases, self-host, changelog, roadmap, download and privacy. Matte
black by default, with a light theme toggle in the nav. It is a single-page React app: routes live in `src/App.jsx`, pages in `src/pages/`.
When deploying, have the host serve `index.html` for every path (SPA fallback) so links like
`/features` load directly.
 The product demo is a React component (`src/components/Demo.jsx`) built with the app's own
UI tokens; `?beat=N` shows a still.

```sh
cd frontend
npm install
npm run dev      # local preview
npm run build    # static files in dist/, deploy to any static host
```

The logo is generated by `assets/make-logo.py`.
