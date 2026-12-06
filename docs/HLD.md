# Nemo: High-Level Design

## 1. Problem

Work handoffs in chat get lost. People say "I sent it" and "I never got it", messages go unread,
nobody knows who owns a task, and follow-ups depend on someone remembering to chase.

Nemo makes a handoff one spoken sentence, and then makes sure it lands:

- **Speak, don't type.** Hold a hotkey, talk in English, Hinglish, Hindi or Urdu.
- **Right place, right person.** Posted in the right Slack, Teams, Google Chat or Discord channel (or a Slack DM), the right person tagged,
  a ticket created or updated in Plane, Jira or Linear.
- **Ownership.** The recipient answers Accept, Busy or Done, by button or voice.
- **Follow-up without chasing.** Reminders when no answer comes, then escalation.
- **One record.** The request, ticket, owner and history together, kept for 30 days.

### Goals

| Goal | Target |
|---|---|
| Hotkey press to listening pill | < 16 ms (one frame) |
| Speech to preview | ~1–2 s on Apple Silicon (STT ~0.3 s + routing µs + LLM 0.4–1.3 s) |
| Relay hop, laptop to laptop | microseconds in memory (measured p50 6 µs, p99 28 µs in tests) |
| Voice privacy | Audio and transcripts never leave the laptop |
| Token privacy | Account tokens only in the OS keychain |
| Retention | Every stored record deleted 30 days after creation |

### Non-goals (for now)

- Replacing Slack or the ticket tracker. Nemo writes into the tools a team already uses.
- Meetings, calls and full chat history.
- Windows and Linux builds. macOS on Apple Silicon comes first.

## 2. System context

```mermaid
flowchart LR
    U(["Requester"]) -- "hold hotkey + speak" --> D1["Nemo desktop<br/>(requester's laptop)"]
    D1 -- "post as the user" --> SL[("Slack / Teams /<br/>Google Chat")]
    D1 -- "create / comment" --> TR[("Plane / Jira / Linear")]
    D1 <-- "gRPC stream (TLS)" --> R["Nemo relay"]
    R <-- "gRPC stream (TLS)" --> D2["Nemo desktop<br/>(owner's laptop)"]
    D2 -- "card + voice" --> O(["Owner"])
    R -- "records, offline inbox" --> R2[("Cloudflare R2")]
    R -- "OAuth code exchange,<br/>token check, refresh" --> SL
    R -- "post as Nemo bot" --> DC[("Discord")]
    D1 -. "model download (once)" .-> HF[("Hugging Face")]
```

## 3. Components

```mermaid
flowchart TB
    subgraph Desktop["Desktop app (Rust, Rune UI)"]
        HK["Global hotkey"] --> MIC["Mic thread<br/>(cpal, 16 kHz)"]
        MIC --> STT["Whisper STT<br/>(whisper-rs, Metal)"]
        STT --> ENG["Engine<br/>(session, drafts)"]
        ENG --> RT["Router<br/>(deterministic)"]
        ENG --> LLM["llama-server sidecar<br/>(extract, translate, title)"]
        ENG --> SLC["Slack client"]
        ENG --> TRC["Tracker clients<br/>(Plane, Jira, Linear)"]
        ENG --> RC["Relay client<br/>(reconnect, resend)"]
        ENG --> UI["Overlay pill + card<br/>Settings window"]
        KC[("OS keychain")] --- ENG
    end
    subgraph Relay["Relay (Rust, tonic + axum)"]
        SES["Session stream"] --> HUB["Hub<br/>(peers, task cache)"]
        HUB --> ST["Store (R2)"]
        SCH["Follow-up ticker (30 s)<br/>Retention sweep (hourly)"] --> HUB
        OA["Slack OAuth broker<br/>/oauth/slack/callback"]
        TK["Tasks RPC"] --> HUB
    end
    RC <--> SES
    RC --> TK
    ENG -- "Connect Slack" --> OA
```

| Component | Responsibility | Why this way |
|---|---|---|
| Whisper STT on device | Speech to text, ~300 ms with flash attention and a clip-sized audio context | Voice never leaves the laptop; no per-minute cost |
| Deterministic router | Finds channel, person, escalation contact, language, follow-up time, ticket project or key | Microseconds, and it never invents a channel the way a small LLM does |
| Local LLM (llama.cpp) | Pulls the message out of the instruction, translates it, writes ticket titles | Free and private; a separate process because whisper.cpp and llama.cpp both link ggml |
| Chat clients (Slack, Teams, Google Chat, Discord) | Directory, posting with mentions, thread replies | Slack, Teams and Google Chat post as the user; Discord only allows bots, so the relay posts with Nemo's bot |
| Tracker clients | Create tickets, comment on existing ones, map assignees by email | Talks to the tracker directly with the user's API key |
| Keychain | Stores account tokens and API keys | Nothing secret on our servers |
| Relay | Live delivery, records, follow-ups, Slack OAuth exchange | The one piece that must be online when laptops are not |
| R2 | Records and the offline inbox | Cheap object storage; the relay's memory is only a cache |

## 4. Key flows

### 4.1 Voice to handoff

```mermaid
sequenceDiagram
    actor Req as Requester
    participant App as Desktop app
    participant LLM as Local LLM
    participant TR as Tracker
    participant SL as Slack
    participant R as Relay
    participant S3 as R2

    Req->>App: hold alt+space, speak
    App->>App: Whisper STT (~0.3 s)
    App->>App: route: channel, person, escalation,<br/>follow-up, ticket, language (µs)
    alt something missing
        App-->>Req: asks by voice ("Kis group me bhejun?")
        Req->>App: answers
    end
    App->>LLM: extract message, translate
    App-->>Req: preview card + "Bhej doon?"
    Req->>App: "haan"
    opt ticket requested
        App->>TR: create (assignee by email) or comment
        TR-->>App: key + URL
    end
    App->>SL: post with mention + ticket link
    SL-->>App: channel id + ts
    App->>R: Post (follow-up, escalation, ticket, Slack ts)
    R->>S3: write handoff record
    R-->>App: Posted (seq)
```

### 4.2 Delivery and acknowledgment

```mermaid
sequenceDiagram
    participant R as Relay
    participant S3 as R2
    participant Own as Owner's app
    participant Req as Requester's app

    alt owner online
        R->>Own: Delivery (in memory)
    else owner offline
        R->>S3: park in inbox/
        Note over Own: later connects
        Own->>R: Session (Hello)
        R->>S3: list + read inbox
        R->>Own: Delivery
    end
    Own->>R: Ack DELIVERED
    R->>S3: delete parked copy, update record
    R->>Req: Receipt DELIVERED
    Own->>Own: card + read aloud
    Own->>R: Ack HEARD
    R->>Req: Receipt HEARD
    Own->>R: Ack ACCEPTED ("5 baje tak")
    R->>S3: record: state = Accepted, stop follow-ups
    R->>Req: Receipt ACCEPTED
```

### 4.3 Follow-up and escalation

```mermaid
sequenceDiagram
    participant T as Relay ticker (30 s)
    participant Own as Owner
    participant Req as Requester's app
    participant SL as Slack thread
    participant Esc as Escalation contact

    loop while task is Open and the check is due
        alt fewer than 2 reminders sent
            T->>Own: Delivery (REMINDER)
            T->>Req: Receipt REMINDED
            Req->>SL: "@owner Reminder: ..."
        else reminders exhausted
            T->>Esc: Delivery (ESCALATION)
            T->>Req: Receipt ESCALATED
            Req->>SL: "@lead owner hasn't answered: ..."
        end
    end
    Note over T: any Accept / Busy / Done stops the loop
```

### 4.4 Connecting accounts

```mermaid
sequenceDiagram
    actor U as User
    participant App as Desktop app
    participant R as Relay
    participant B as Browser
    participant SL as Slack
    participant KC as Keychain

    U->>App: Connect Slack
    App->>R: Link(provider, random state)
    R-->>App: authorize URL
    App->>B: open URL
    B->>SL: approve
    SL->>R: /oauth/slack/callback?code&state
    R->>SL: oauth.v2.access (client secret)
    SL-->>R: user token
    R-->>App: Account (token streamed back, not stored)
    App->>KC: save
    Note over U,KC: Plane / Jira / Linear: API key typed in the app,<br/>checked by loading projects, then saved to the keychain
```

## 5. Data

| Data | Where | Lifetime |
|---|---|---|
| Audio, transcripts | Laptop RAM only | Until processed |
| Slack token, tracker keys | OS keychain | Until Disconnect |
| Model choice, hotkey, language | `settings.json` on the laptop | Until changed |
| Handoff record (`tasks/{team}/{seq}.pb`) | R2 | 30 days from creation |
| Frame for an offline laptop (`inbox/{team}/{user}/…`) | R2 | Until delivered, at most 30 days |
| Task cache, live connections | Relay RAM | Until restart (rebuilt from R2) |

## 6. Security

- **TLS everywhere off-loopback.** The relay refuses to start on a public address without a certificate.
- **Identity:** on every connection the relay checks the user's token with the provider (Slack
  `auth.test`, Graph `/me`, Google userinfo, Discord `/users/@me` plus server membership). Records are
  keyed `{provider}:{team}` so ids from different platforms never mix. It uses the
  token for that call and does not keep it.
- **Authorization:** only a task's owners can Accept, Busy or Done. The escalation contact can
  only acknowledge receipt. Handoff lists show only tasks the user sent, owns or escalates.
- **OAuth:** `state` must be at least 32 random characters, is single-use and expires in 10 minutes.
  The client secret lives only in the relay's environment.
- **Secrets:** the relay reads all of its configuration from its environment and fails at startup if
  a value is missing. User secrets exist only in the keychain.

## 7. Deployment

```mermaid
flowchart LR
    subgraph Laptops
        A["Nemo.app + models<br/>+ llama-server"]
    end
    subgraph Cloud
        RL["nemo-relay<br/>(one instance, TLS :7443)"]
        B[("R2 bucket<br/>30-day lifecycle rule")]
    end
    A <-- "gRPC / TLS" --> RL
    RL --> B
```

- **Relay:** one small container. Needs `NEMO_*`, `SLACK_*` and `R2_*` env vars and a TLS
  certificate.
- **App:** a macOS bundle. Models download in-app from Hugging Face. `llama-server` is still the
  Homebrew build; it will be bundled.

## 8. Scale and limits

| Limit | Where it bites | Next step |
|---|---|---|
| One relay instance | Live connections are held in one process | Shard by team, or add pub/sub between instances |
| All 30-day records cached in RAM, one write lock | Thousands of active teams | Per-team locks, lazy loading from R2 |
| Startup reads every record | Slow cold start with many records | A per-team index object |
| Two reminders, then escalate | Some teams want other rules | Team-level rules in settings |

## 9. Roadmap

1. Bundle `llama-server`; Windows and Linux builds (TTS, RAM detection).
2. WhatsApp Business; DMs on Teams, Google Chat and Discord.
3. Team directory ("the DevOps team" resolves to the on-call person) and team escalation rules.
4. Close or transition the ticket when the owner marks a task Done.
5. Clarifying questions for urgency and affected service.
