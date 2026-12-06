# Nemo: Low-Level Design

See [HLD.md](HLD.md) for the system view. This document covers modules, types, protocol, state,
algorithms and concurrency, as implemented.

## 1. Repository layout

```
Cargo.toml            workspace: desktop, relay; Rune pinned by git rev
rust-toolchain.toml   1.99.1
proto/nemo.proto      app <-> relay protocol (package nemo.v1)
desktop/              crate `nemo` (edition 2024)
relay/                crate `nemo-relay` (edition 2021)
frontend/             marketing site, React + Tailwind (demo in src/components/Demo.jsx)
```

## 2. Desktop app

### 2.1 Modules

```mermaid
flowchart LR
    main["main.rs<br/>App, hotkey, overlay, ENGINE"] --> engine["engine.rs<br/>Engine, Session, Draft"]
    engine --> audio["audio.rs<br/>Recorder"]
    engine --> stt["stt.rs<br/>Stt"]
    engine --> llm["llm.rs<br/>Llm sidecar"]
    engine --> route["route.rs<br/>routing rules"]
    engine --> chatm["chat.rs<br/>Slack, Teams,<br/>Google Chat, Discord"]
    engine --> trackers["trackers.rs<br/>Tracker, Creds"]
    engine --> relay["relay.rs<br/>Relay client"]
    engine --> accounts["accounts.rs<br/>keychain"]
    engine --> models["models.rs<br/>catalog, Settings"]
    engine --> ui["ui.rs<br/>views, Ui, AppState"]
    config["config.rs<br/>env"] --> main
```

| File | Purpose |
|---|---|
| `main.rs` | Builds the Rune app: window (`app_view`), bottom overlay (`overlay_view`, click-through outside hit regions), hold hotkey. Holds the global `ENGINE` because Rune views are plain `fn`s |
| `engine.rs` | Owns all non-UI state; turns hotkey presses, audio, clicks and relay frames into actions |
| `audio.rs` | `Recorder` on its own thread (cpal streams are `!Send`); mono, linear resample to 16 kHz |
| `stt.rs` | whisper-rs with `flash_attn(true)` and `audio_ctx = samples/16000*50+64`; Roman-Hinglish initial prompt |
| `llm.rs` | Spawns `llama-server -ngl 99 -c 4096 --jinja`, waits for `/health`, calls `/v1/chat/completions` with `enable_thinking=false` and `cache_prompt` |
| `route.rs` | Pure functions: `channel`, `user`, `split_escalation`, `follow_up`, `wants_ticket`, `tracker_named`, `project`, `ticket_key`, `urgent`, `direct`, `language`, `reply`, `answer` |
| `chat.rs` | `Chat` for Slack, Teams (Graph), Google Chat (+ People API for names) and Discord (via relay); `Auth` refreshes expiring tokens through the relay; `post(channel, mention, text, thread)` |
| `trackers.rs` | `Creds::{Plane, Jira, Linear}`, `Tracker::{connect, user_by_email, create, comment}` |
| `accounts.rs` | Keychain read, write and delete for Slack and each tracker (`rune::credentials`) |
| `relay.rs` | gRPC session with backoff; resends unconfirmed posts; `link` (OAuth) and `tasks` RPCs |
| `models.rs` | Model catalog, RAM-based recommendation, resumable downloads, `Settings` |
| `ui.rs` | Overlay pill and cards, settings window (Handoffs, Accounts, models), headless scenes |
| `config.rs` | `NEMO_RELAY_URL`, `NEMO_LLAMA_SERVER`, `NEMO_LLM_PORT`; exits if any is missing |

### 2.2 Core types

```mermaid
classDiagram
    class Engine {
        cfg: Config
        rt: tokio Runtime (4 workers)
        ui: OverlayHandle of Ui
        app: AppHandle of AppState
        brain: optional Brain
        slack: optional Slack
        trackers: list of Tracker
        token: watch channel
        session: Session (async lock)
        relay: Relay
        last_incoming: seq and time
        press() release()
        command(Cmd)
        connect_slack() connect_tracker()
        refresh_handoffs()
    }
    class Session {
        turns: list of String
        channel: optional Channel
        direct: bool
        recipient: optional User
        escalate: optional User
        language: optional String
        ticket: optional TicketPlan
        draft: optional Draft
    }
    class Draft {
        channel: optional Channel
        recipient: optional User
        escalate: optional User
        follow_up: optional Duration
        ticket: optional TicketPlan
        urgent: bool
        intent: String
        language: String
        message: String
        preview() Preview
    }
    class TicketPlan {
        <<enum>>
        New(tracker, Project)
        Comment(tracker, key)
    }
    class Brain {
        stt: Stt
        llm: Llm
    }
    Engine --> Session
    Engine --> Brain
    Session --> Draft
    Draft --> TicketPlan
```

### 2.3 Threads

| Thread | Work |
|---|---|
| UI (main) | Rune event loop, rendering, hotkey callback (`press`/`release` only send to channels) |
| `nemo-mic` | Owns the `Recorder`; `Mic::Start` / `Mic::Stop` |
| tokio runtime (4) | STT via `spawn_blocking`, LLM HTTP, Slack, trackers, relay stream, keychain via `spawn_blocking` |
| short-lived | `say` for text-to-speech, then the Heard ack |

UI updates go through `OverlayHandle::update` and `AppHandle::update`, which can be called from any thread.

### 2.4 Overlay states

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Listening: hotkey down
    Listening --> Thinking: hotkey up (>= 0.3 s audio)
    Listening --> Idle: tap (< 0.3 s)
    Thinking --> Asking: something missing
    Asking --> Listening: hotkey down
    Thinking --> Preview: draft ready ("Bhej doon?")
    Preview --> Listening: hotkey down (yes / no / correction / language)
    Preview --> Thinking: Send clicked or "haan"
    Thinking --> Sent: posted
    Sent --> Idle: after 1.6 s
    Idle --> Incoming: Delivery from relay
    Incoming --> Sent: Accept / Busy / Done
    Incoming --> Idle: after 12 s
    Thinking --> Error: failure
    Error --> Idle: after 2.5 s
```

### 2.5 Request processing (`Engine::process`)

```mermaid
flowchart TD
    A["transcript"] --> B{"session idle and a card<br/>was shown < 3 min ago<br/>and route::answer matches?"}
    B -- yes --> ACK["relay.ack(Accepted / Busy / Done, note = transcript)"]
    B -- no --> C{"draft exists?"}
    C -- "yes: reply = Send" --> SEND["send()"]
    C -- "yes: reply = Cancel" --> RESET["reset session"]
    C -- "yes: language named" --> TR["re-translate, ask again"]
    C -- "no / correction" --> D["append turn; said = all turns"]
    D --> E["split_escalation(said) -> head, tail<br/>channel, person from head; escalation from tail<br/>language, direct"]
    E --> F{"ticket key of a known<br/>project in said?"}
    F -- yes --> FC["TicketPlan::Comment"]
    F -- no --> G{"wants_ticket?"}
    G -- yes --> H{"project found?"}
    H -- no --> ASKP["ask: Kis project me ticket banau?"]
    H -- yes --> FN["TicketPlan::New"]
    G -- no --> I
    FC --> I
    FN --> I{"channel or DM + person?"}
    I -- no --> ASKC["ask: Kis group me bhejun?"]
    I -- yes --> J["LLM extract -> intent<br/>translate -> message<br/>follow_up = follow_up(said)<br/>or 1 h if escalation named"]
    J --> K["Draft -> preview, ask: Bhej doon?"]
```

### 2.6 Sending (`Engine::send`)

1. If there is a ticket plan:
   - **Comment:** `tracker.comment(key, intent + "Requested by …")`.
   - **New:** resolve the assignee by the recipient's Slack email, write a title with the LLM
     (`TITLE_PROMPT`), then call `tracker.create`.
2. Slack text: `<@UID> message`, plus `\n<url|KEY>` when there is a ticket. Post to the channel,
   or to the user's id for a DM. Keep the returned `(channel_id, ts)`.
3. Send `relay.post(Post{…})` with `client_id = pid-nanos` (idempotency key), `to`, follow-up,
   escalation, ticket and the Slack `ts`. Every message is recorded, tagged or not.
4. Show `Sent to #channel · KEY`, then refresh the handoff list.

### 2.7 Routing rules

All rules work on `norm(text)`: lowercase, alphanumerics only, single spaces, padded with spaces
so `contains(" word ")` matches whole words.

| Rule | Logic |
|---|---|
| `channel`, `user` | Score each name by how many of its parts (length ≥ 3, not generic words like "team" or "group") appear; highest score wins, never a guess at zero |
| `split_escalation` | Earliest of markers such as `escalate`, `nahi kare to`, `jawab na de to`; text before it gives the owner, text after it gives the escalation contact |
| `follow_up` | Needs a cue (`check`, `follow`, `yaad`, `remind`, `puchna`, …). Then: "aadha ghanta" = 30 min; `<number> <unit>` where number is digits or a Hindi/English word and unit is min/ghanta/hour/din/day; else `kal` / `tomorrow` = 24 h. Minimum 60 s |
| `ticket_key` | Two adjacent tokens `<known project key> <digits>`, so "devops 12" and "DEVOPS-12" both match and "meeting 5" does not |
| `project` | Project key as a whole word, else best name match |
| `answer` | Done phrases are checked first ("ho gaya", "kar diya"), then Busy ("busy", "baad me"), then Accept ("haan", "kar dunga") |
| `reply` | ≤ 5 words; cancel words are checked before send words ("mat bhejo" contains "bhejo") |

### 2.8 Trackers

| | Auth | Projects | User by email | Create | Comment |
|---|---|---|---|---|---|
| Plane | `X-API-Key` | `GET /api/v1/workspaces/{ws}/projects/` | `GET …/members/` | `POST …/projects/{id}/issues/` (`description_html`, `priority`) | `GET …/issues/{KEY}/` then `POST …/comments/` |
| Jira Cloud | Basic (email + API token) | `GET /rest/api/3/project/search` | `GET /rest/api/3/user/search` | Issue type from `createmeta`, `POST /rest/api/3/issue` (ADF description) | `POST /rest/api/3/issue/{key}/comment` (ADF) |
| Linear | `Authorization: <key>` | GraphQL `teams` | GraphQL `users(filter: email)` | `issueCreate` (priority 1 if urgent) | `issue(id: KEY)` then `commentCreate` |

Plane Cloud's API host is `api.plane.so` while its web app is `app.plane.so`. A self-hosted Plane
uses one host for both.

### 2.9 Keychain entries

| Service | Account | Secret |
|---|---|---|
| `app.nemo.desktop.{slack,teams,gchat,discord}` | `team:user` | JSON `ChatAccount` (token, refresh token, expiry, ids, names) |
| `app.nemo.desktop.{plane,jira,linear}` | kind | JSON `Creds` |

## 3. Protocol (`proto/nemo.proto`)

```mermaid
classDiagram
    class Relay {
        <<service>>
        Session(stream ClientFrame)
        Link(LinkRequest)
        Tasks(TasksRequest)
    }
    class ClientFrame {
        <<oneof>>
        Hello
        Post
        Ack
    }
    class ServerFrame {
        <<oneof>>
        Welcome
        Delivery
        Receipt
        Posted
    }
    class Post {
        client_id
        to[]
        channel
        text
        ticket_key, ticket_url
        follow_up_ms
        escalate_to
        slack_channel_id, slack_ts
    }
    class Delivery {
        seq
        from, from_name
        channel, text, at_ms
        ticket_key, ticket_url
        kind: DeliveryKind
    }
    class Receipt {
        seq, by, by_name
        kind: AckKind
        note, at_ms
        task: Task
    }
    class Task {
        seq, team, from, to[]
        channel, text, created_ms
        ticket_key, ticket_url
        follow_up_ms, escalate_to
        slack_channel_id, slack_ts
        state, reminders, escalated
        next_check_ms
        history: list of Entry
    }
    Relay ..> ClientFrame
    Relay ..> ServerFrame
    ClientFrame --> Post
    ServerFrame --> Delivery
    ServerFrame --> Receipt
    Receipt --> Task
```

`AckKind`: `DELIVERED`, `HEARD`, `ACCEPTED`, `BUSY`, `DONE` come from clients. `REMINDED` and
`ESCALATED` are generated by the relay.

## 4. Relay

### 4.1 Modules

| File | Purpose |
|---|---|
| `main.rs` | `Hub` (all logic), `Service` (gRPC), `verify` (Slack `auth.test`), `main` (env, TLS, ticker, routes) |
| `store.rs` | `Store::{R2, Memory(test)}`: put, get, delete, list over presigned S3 requests (rusty-s3); key builders |
| `oauth.rs` | `OAuth`: per-provider authorize URL, code exchange and refresh, `identify` (token to `{provider}:{team}` identity), Discord bot directory and posting, `/oauth/{provider}/callback` page |

### 4.2 Hub state

```mermaid
classDiagram
    class Hub {
        store: Store
        peers: map user key to senders
        tasks: map seq to Task (async lock)
        parked: set of user key and seq
        dedupe: map user and client_id to seq
        last: AtomicU64
        load() sweep()
        attach() detach()
        post() ack() tick() list()
    }
```

- `tasks` holds every record of the last 30 days and is the write lock for records.
- `parked` remembers which deliveries have a copy in R2, so a DELIVERED ack only lists R2 when it must.
- `dedupe` returns the same `seq` for a resent `client_id` within 10 minutes.

### 4.3 R2 key layout

```
tasks/{team}/{seq:020}.pb                               Task (protobuf)
inbox/{team}/{user}/{task_seq:020}-{uniq:020}-d.pb      Pending{frame: Delivery}  until DELIVERED
inbox/{team}/{user}/{task_seq:020}-{uniq:020}-s.pb      Pending{frame: Receipt}   until handed over
```

`seq` is `max(now_ns, last + 1)`: unique, increasing, and close to the creation time. The
retention sweep reads an object's age from the first 20 digits of its last path segment, without
fetching the object.

### 4.4 Task lifecycle

```mermaid
stateDiagram-v2
    [*] --> Open: post (record written)
    Open --> Open: tick due, reminders < 2 / REMINDED
    Open --> Open: tick due, reminders = 2, escalation set / ESCALATED (checks stop)
    Open --> Accepted: owner ACCEPTED
    Open --> Busy: owner BUSY
    Open --> Done: owner DONE
    Accepted --> Done: owner DONE
    Busy --> Accepted: owner ACCEPTED
    Busy --> Done: owner DONE
    Open --> [*]: 30 days
    Accepted --> [*]: 30 days
    Busy --> [*]: 30 days
    Done --> [*]: 30 days
```

Any owner answer sets `next_check_ms = 0`, which stops reminders.

### 4.5 Operations

**post(from, p)**

1. Validate: `client_id` and `text` required; follow-up is either 0 or at least 60 s; a follow-up needs an owner.
2. Dedupe by `(user, client_id)`.
3. Build the `Task` (state Open, `next_check = now + follow_up` or 0, history = [created]).
4. Under the `tasks` lock: deliver to each recipient (push live, else park in R2), write
   `tasks/…`, insert into the cache.
5. Return `Posted{client_id, seq}`.

**ack(by, a)**

1. Load the task (cache, else R2).
2. Authorize: owners may send any kind; the escalation contact may send only DELIVERED or HEARD.
3. On DELIVERED with a parked copy, delete `…-d.pb`.
4. Append to history. For ACCEPTED, BUSY or DONE, set the state and stop checks.
5. Save the record, then send a `Receipt{task}` to the requester (live, or parked as `-s.pb`).

**tick(now)**, every 30 s, for each task where `0 < next_check ≤ now`:

```mermaid
flowchart TD
    A["due task"] --> B{"state == Open?"}
    B -- no --> Z["next_check = 0, save"]
    B -- yes --> C{"reminders < 2?"}
    C -- yes --> R["reminders += 1<br/>next_check = now + follow_up<br/>history += REMINDED, save<br/>Delivery(REMINDER) to owners<br/>Receipt(REMINDED) to requester"]
    C -- no --> D{"escalate_to set and<br/>not escalated?"}
    D -- yes --> E["escalated = true, next_check = 0<br/>history += ESCALATED, save<br/>Delivery(ESCALATION) to contact<br/>Receipt(ESCALATED) to requester"]
    D -- no --> Z
```

**attach(id, tx)**: send Welcome, register the peer, then for each `inbox/{team}/{user}/` object:
drop it if expired; send its frame; keep `-d` objects (marked parked) until DELIVERED; delete `-s`
objects at once.

**sweep()**, hourly: delete every `tasks/` and `inbox/` object older than 30 days and trim the cache.

**load()**, at startup: list `tasks/`, delete expired objects, decode the rest into the cache.

### 4.6 OAuth broker

- `begin(state)`: state must be ≥ 32 alphanumeric characters and not already pending; entries
  expire after 10 minutes. Returns the `slack.com/oauth/v2/authorize` URL with `user_scope` and
  `redirect_uri`.
- `callback`: looks up the state, exchanges the code with `oauth.v2.access` using the client
  secret, calls `auth.test` for the user's name, and sends the `Account` to the waiting `Link`
  stream. The token is never written anywhere.
- gRPC and the callback share one port: tonic `Routes` built from an axum `Router`.

## 5. Error handling

| Case | Behaviour |
|---|---|
| Relay unreachable | The client retries with backoff (250 ms up to 15 s) and resends pending posts; the relay dedupes them |
| R2 write fails on post | The post returns an error and the client resends it later. A live recipient may already have it; the dedupe key prevents a duplicate record |
| Recipient offline | The frame is parked in R2 and handed over on reconnect |
| Requester offline for a receipt | The receipt is parked as a `-s` frame |
| Tracker or Slack call fails | The error shows on the pill; the draft is dropped and nothing is posted to the relay |
| Missing env | Both binaries list the missing variables and exit |

## 6. Testing

| Test | Covers |
|---|---|
| `route::routes`, `route::handoffs` | Channel, person, language, yes/no, escalation split, follow-up parsing, ticket keys, projects, answers |
| `trackers::formats` | URL normalisation, ADF, HTML escaping, form validation |
| `models::catalog_is_sane` | Model catalog |
| `audio` resample | 48 kHz to 16 kHz |
| relay `records_offline_replay_and_live_hop` | Record written, offline park and replay, DELIVERED cleanup, idempotency, recipient-only acks, live hop latency, list visibility |
| relay `follow_up_reminds_twice_then_escalates_and_stops_on_answer` | Ticker timing, two reminders, escalation parked for an offline contact, answer stops reminders |
| relay `retention_deletes_after_30_days_and_survives_restart` | Sweep and reload |
| relay `oauth_state_is_single_use_and_strict` | State rules; the client secret never appears in the URL |
| `stt_real` (ignored) | Real Whisper run with a downloaded model |

## 7. Extending

- **A new tracker:** add a `Creds` variant, its form fields and title, and the four `Tracker`
  methods in `trackers.rs`, and add its kind to `KINDS`. Routing, the UI and the keychain pick it
  up automatically.
- **A new messaging platform:** a client like `slack.rs` (directory, post, thread), a Connect
  flow (OAuth through `Link` or a pasted token), and a platform field on `Post` and `Task` so
  reminders reach the right thread.
