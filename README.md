<div align="center">

<img src="assets/nemo-logo.svg" alt="nemo" width="440">

### Say it once. It lands.

Voice-first handoffs for teams. Hold a key, say who should do what,<br>
and Nemo posts it, tags them, opens the ticket and follows up until it's done.

<br>

![macOS](https://img.shields.io/badge/macOS-Apple%20Silicon-0d0d0d?style=flat-square&logo=apple&logoColor=f3ece2)
![Rust](https://img.shields.io/badge/Rust-1.99.1-0d0d0d?style=flat-square&logo=rust&logoColor=ff6b3d)
![Voice](https://img.shields.io/badge/voice-on%20device-0d0d0d?style=flat-square)
![Languages](https://img.shields.io/badge/English%20%C2%B7%20Hinglish%20%C2%B7%20%E0%A4%B9%E0%A4%BF%E0%A4%82%E0%A4%A6%E0%A5%80%20%C2%B7%20%D8%A7%D8%B1%D8%AF%D9%88-0d0d0d?style=flat-square)

[How it works](#how-a-handoff-works) · [Features](#features) · [Run it](#run-the-app) · [Relay](#run-the-relay) · [Website](#website) · [Design docs](#design-docs)

</div>

<br>

> **“Aman ko bolo staging deploy kar de, devops me ticket bana do, 2 ghante me check karna, nahi kare to Rahul ko batana.”**
>
> One sentence: a person, a channel, a ticket, a follow-up and an escalation contact.

<br>

## How a handoff works

Nemo shows a preview first, `#devops` `@Aman` · *New Jira ticket in DEVOPS* · *Check in 2h, then Rahul*, asks **“Bhej doon?”**, and on **“haan”**:

| | |
|:---:|---|
| **1** | **Ticket.** Creates it and assigns Aman, or comments on an existing one (“DEVOPS-12 me add kar do”). |
| **2** | **Message.** Posts in the channel with the mention and the ticket link. Say “teams me” or “discord pe” to pick the app. |
| **3** | **Delivery.** If Aman runs Nemo, a card lands on his Mac, read aloud, with **Accept · Busy · Done**. |
| **4** | **Follow-up.** No answer by the check time? Reminders in Nemo and in the thread, then Rahul is told. |
| **5** | **Report.** You hear what happened: delivered, heard, accepted, busy, done, reminded, escalated. |

Every handoff, with its ticket, owner and history, is listed in the app under **Handoffs**.

## Features

<table>
<tr>
<td width="50%" valign="top">

**Asks before it guesses**<br>
Two Abhinavs? It asks which one, with emails. No channel named? It lists only the groups that person is in. “@all”? It asks where.

</td>
<td width="50%" valign="top">

**Runs on your Mac**<br>
Whisper speech-to-text and a local language model (llama.cpp). Your voice never leaves the laptop.

</td>
</tr>
<tr>
<td valign="top">

**Four chat apps, three trackers**<br>
Slack, Microsoft Teams, Google Chat and Discord. Jira, Linear and Plane.

</td>
<td valign="top">

**Fast by design**<br>
Deterministic Rust routing in microseconds, before any model call. The message starts writing while you answer a question.

</td>
</tr>
<tr>
<td valign="top">

**Four languages**<br>
Speak English, Hinglish, Hindi or Urdu, mixed freely. Send in whichever you choose.

</td>
<td valign="top">

**Private by default**<br>
Sign-in tokens live in the macOS Keychain. Handoff records are deleted after 30 days.

</td>
</tr>
</table>

## Layout

```
desktop/         The Mac app: Rust + Rune UI. Hotkey, mic, Whisper, local LLM, routing, chat apps, trackers
relay/           Small server: Rust + tonic gRPC. Live delivery, records, follow-ups, OAuth broker
proto/           nemo.proto, the protocol between app and relay
frontend/        Marketing site: React + Tailwind CSS v4 on Vite, with the animated product demo
assets/          Logo and the script that draws it
docs/            High-level and low-level design
```

## How data is kept

| What | Where | How long |
|---|---|---|
| Voice and transcript | Laptop memory only | Until processed |
| Account tokens (Slack, Teams, Google Chat, Discord, Plane, Jira, Linear) | Laptop's OS keychain, never the relay or R2 | Until you disconnect |
| Handoff records, messages for an offline laptop | Cloudflare R2 | 30 days from creation (relay sweeps hourly) |

Nothing about chats is written to the laptop's disk. On a new laptop, press Connect again. A 30-day lifecycle rule on the bucket is a good second guard.

## Run the app

**Requirements:** macOS on Apple Silicon (Metal) · Rust **1.99.1** (pinned in `rust-toolchain.toml`) · `brew install protobuf llama.cpp`

```sh
cp desktop/.env.example desktop/.env    # relay URL, llama-server path, LLM port
cargo run -p nemo --release
```

Then, in the window:

1. **AI models.** Download a voice model and an AI model. The recommended pick depends on your RAM.
2. **Accounts.** Connect Slack, Teams, Google Chat or Discord (opens the browser). Optionally Plane, Jira or Linear with an API key.
3. Hold <kbd>⌥</kbd> <kbd>Space</kbd> and speak.

<details>
<summary>Headless UI snapshots</summary>

```sh
cargo run -p nemo -- --snap out.png --scene handoffs --settle --scale 2
```

Scenes are listed in `desktop/src/ui.rs`.
</details>

## Run the relay

```sh
cp relay/.env.example relay/.env        # fill in every value
cargo run -p nemo-relay --release
```

<details>
<summary><b>Environment variables</b></summary>

<br>

| Variable | Purpose |
|---|---|
| `NEMO_RELAY_ADDR` | Listen address, e.g. `0.0.0.0:7443` |
| `NEMO_TLS_CERT`, `NEMO_TLS_KEY` | PEM files. Required unless the address is loopback |
| `NEMO_PUBLIC_URL` | Public https base. OAuth redirects come back to `<this>/oauth/<provider>/callback` |
| `SLACK_CLIENT_ID`, `SLACK_CLIENT_SECRET` | Slack app (api.slack.com/apps) |
| `MS_CLIENT_ID`, `MS_CLIENT_SECRET` | Microsoft Entra ID app registration (multitenant) for Teams |
| `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` | Google Cloud OAuth client (Web application) for Google Chat and “Continue with Google” |
| `GITHUB_CLIENT_ID`, `GITHUB_CLIENT_SECRET` | GitHub OAuth App for “Continue with GitHub” |
| `DISCORD_CLIENT_ID`, `DISCORD_CLIENT_SECRET`, `DISCORD_BOT_TOKEN` | Discord application with a bot |
| `R2_ACCOUNT_ID`, `R2_BUCKET`, `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY` | Cloudflare R2 bucket for records |

Each provider is on when all of its values are set and off when they are all empty. At least one chat provider and one sign-in (Google or GitHub) are required: the app works only signed in, and the relay checks that sign-in on every call. The relay refuses to start if a required value is missing or a provider is half set.
</details>

<details>
<summary><b>Provider setup</b> (once per provider you turn on)</summary>

<br>

Every redirect URL has the form `<NEMO_PUBLIC_URL>/oauth/<provider>/callback`.

- **Slack:** user token scopes `chat:write`, `users:read`, `users:read.email`, `channels:read`, `groups:read`; redirect `…/oauth/slack/callback`; turn on **Manage Distribution**.
- **Microsoft Teams:** an Entra ID app registration for any organisation's accounts, a client secret, redirect `…/oauth/teams/callback`, and delegated Graph permissions `User.Read`, `User.ReadBasic.All`, `Team.ReadBasic.All`, `Channel.ReadBasic.All`, `ChannelMessage.Send`, `TeamMember.Read.All`, `offline_access`. `TeamMember.Read.All` needs admin consent in each tenant.
- **Google Chat:** a Google Cloud project with the Chat API (configured as a Chat app) and People API enabled, an OAuth client of type Web application, redirect `…/oauth/gchat/callback`. Users must be on Google Workspace.
- **Sign-in to Nemo:** Google uses the Google OAuth client above with a second redirect `…/oauth/google/callback`. GitHub: an OAuth App (github.com/settings/developers) with callback `…/oauth/github/callback`.
- **Discord:** an application with a bot, redirect `…/oauth/discord/callback`, and the **Server Members Intent** enabled. Connecting adds Nemo's bot to the chosen server. Discord only lets bots post, so messages appear from the bot as “**Name**: message”.
</details>

## Website

`frontend/` is the marketing site: a single-page React app with Tailwind CSS v4 on Vite. Matte black by default, with a light theme toggle, Lenis smooth scrolling and eleven pages (home, features, how it works, integrations, voice guide, use cases, self-host, changelog, roadmap, download, privacy). Routes live in `src/App.jsx`, pages in `src/pages/`. The product demo (`src/components/Demo.jsx`) is built with the app's own UI tokens; `?beat=N` shows a still.

```sh
cd frontend
npm install
npm run dev      # local preview
npm run build    # static files in dist/
```

When deploying, have the host serve `index.html` for every path (SPA fallback) so links like `/features` load directly. The logo is drawn by `assets/make-logo.py`.

## Tests

```sh
cargo test --workspace
```

## Status

| | |
|---|---|
| **Working and tested** | Voice pipeline, routing, the relay (delivery, records, reminders, escalation, 30-day retention), the UI |
| **Not yet verified live** | OAuth round trips; Slack, Teams, Google Chat and Discord API calls; Plane, Jira and Linear API calls |
| **Not built yet** | WhatsApp · DMs on Teams, Google Chat and Discord (Slack only for now) · a team directory (“the DevOps team”) · team-wide escalation rules · closing the ticket when the owner marks it Done · Windows and Linux builds |

## Design docs

- [High-level design](docs/HLD.md): system context, components, flows, data, security, deployment, limits
- [Low-level design](docs/LLD.md): modules, types, protocol, state machines, R2 layout, algorithms, threads, tests

<br>

<div align="center">
<sub>Made for teams who'd rather say it.</sub>
</div>
