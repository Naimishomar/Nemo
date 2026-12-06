import { useEffect, useState } from 'react'
import { Announce, Footer, Nav } from '../components/Chrome.jsx'
import { Accent, AppleLogo, Button, GITHUB, H2, Kicker, Lead, Reveal, Wrap } from '../components/ui.jsx'
import { Chip, Incoming, Options, Pill, Preview } from '../components/AppUI.jsx'
import Demo from '../components/Demo.jsx'

const CARD = 'rounded-[28px] border border-cream/10 bg-bg2'
const BAND = 'border-y border-cream/10 bg-bg2'

export default function Home() {
  return (
    <>
      <Announce />
      <Nav />
      <main>
        <Hero />
        <Works />
        <How />
        <Asks />
        <Languages />
        <Features />
        <Speed />
        <Privacy />
        <Roles />
        <Faq />
        <Final />
      </main>
      <Footer wordmark />
    </>
  )
}

function Hero() {
  return (
    <section className="relative pb-10 pt-[52px] text-center sm:pt-[76px]">
      <div className="pointer-events-none absolute -top-36 left-1/2 h-[700px] w-[1100px] -translate-x-1/2 bg-[radial-gradient(closest-side,rgba(255,107,61,.13),transparent_70%)]" />
      <Wrap className="relative">
        <span className="mb-7 inline-flex h-8 items-center gap-2 rounded-full border border-cream/15 px-3.5 text-[13px] text-cream/65">
          <i className="size-1.5 rounded-full bg-coral shadow-[0_0_0_4px_rgba(255,107,61,.18)]" />Voice handoffs for teams
        </span>
        <h1 className="mx-auto max-w-[980px] font-serif text-[clamp(52px,8.4vw,112px)] leading-[.95] tracking-[-.025em]">
          Say it once.<br /><Accent>It lands.</Accent>
        </h1>
        <Lead className="mx-auto mt-[26px] max-w-[640px] !text-[clamp(17px,1.6vw,20px)]">
          Hold a key and speak, in English, Hinglish, Hindi or Urdu. Nemo posts it in the right channel, tags the right person, opens the ticket, and follows up until it's done.
        </Lead>
        <div className="mt-9 flex flex-wrap justify-center gap-3">
          <Button href="/download.html"><AppleLogo />Download for Mac</Button>
          <Button href="#demo" variant="ghost">Watch it work</Button>
        </div>
        <p className="mt-4 text-[13px] text-cream/40">Free during beta · macOS on Apple Silicon · Your voice never leaves your Mac</p>

        <Reveal id="demo" className="relative mx-auto mt-16 max-w-[1180px]">
          <div className="relative mx-auto aspect-[1100/640] overflow-hidden rounded-3xl bg-bg shadow-[0_0_0_1px_rgba(243,236,226,.09),0_50px_120px_-30px_rgba(255,107,61,.18),0_40px_100px_-40px_rgba(0,0,0,.9)] max-sm:aspect-[380/640] max-sm:max-w-[420px]">
            <Demo title="Nemo demo: a spoken request becomes a tagged message, then the owner accepts" />
          </div>
          <div className="mt-[18px] flex flex-wrap justify-center gap-x-[22px] gap-y-2.5 text-[13px] text-cream/40">
            {['Real app UI', 'Asks when unsure', 'Lands tagged, owner answers'].map(t => (
              <span key={t} className="flex items-center gap-[7px]"><i className="size-[5px] rounded-full bg-coral" />{t}</span>
            ))}
          </div>
        </Reveal>
      </Wrap>
    </section>
  )
}

function Works() {
  return (
    <section id="works" className="pb-[30px] pt-[72px] text-center">
      <Wrap>
        <div className="mb-[26px] text-[13px] uppercase tracking-[.12em] text-cream/40">Works where your team already talks</div>
        <div className="flex flex-wrap justify-center gap-x-7 gap-y-3 text-lg font-semibold tracking-[-.02em] text-cream/50 sm:gap-x-[46px] sm:text-[22px]">
          {['Slack', 'Microsoft Teams', 'Google Chat', 'Discord'].map(m => <span key={m} className="transition-colors hover:text-cream">{m}</span>)}
          <i className="w-px self-stretch bg-cream/15 max-sm:hidden" />
          {['Jira', 'Linear', 'Plane'].map(m => <span key={m} className="transition-colors hover:text-cream">{m}</span>)}
        </div>
      </Wrap>
    </section>
  )
}

function Step({ n, title, children, vis, delay }) {
  return (
    <Reveal delay={delay} className={`${CARD} flex min-h-[440px] flex-col overflow-hidden px-7 pt-[30px]`}>
      <div className="font-serif text-[44px] leading-none text-coral">{n}</div>
      <h3 className="mt-[18px] text-[22px] font-semibold tracking-[-.015em]">{title}</h3>
      <p className="mt-2 text-[15.5px] text-cream/65">{children}</p>
      <div className="mt-auto flex min-h-[200px] items-end justify-center pb-[30px] pt-[34px]">{vis}</div>
    </Reveal>
  )
}

function How() {
  return (
    <section id="how" className="py-[90px] sm:py-[130px]">
      <Wrap>
        <Reveal className="text-center">
          <Kicker>How it works</Kicker>
          <H2>From voice to done,<br />without typing a word.</H2>
          <Lead className="mx-auto">One sentence replaces the message, the tag, the ticket and the reminder you'd have set for later.</Lead>
        </Reveal>
        <div className="mt-16 grid gap-5 lg:grid-cols-3">
          <Step n="01" title="Hold ⌥ Space and speak" vis={
            <div className="flex flex-col items-center gap-[22px]">
              <div className="flex gap-2">
                {['⌥', 'Space'].map(k => <span key={k} className={`grid h-[46px] place-items-center rounded-[10px] border border-[#333438] bg-[#1f1f22] px-4 text-[15px] font-semibold shadow-[0_3px_0_#2a2b2f] ${k === 'Space' ? 'min-w-[150px]' : 'min-w-[46px]'}`}>{k}</span>)}
              </div>
              <Pill>Aman ko bolo staging deploy kar de…</Pill>
            </div>
          }>Talk the way you would to a colleague. Ramble, correct yourself, mix languages.</Step>
          <Step n="02" delay={70} title="Nemo checks who and where" vis={
            <div className="flex w-full flex-col items-center gap-3">
              <Options items={[['#devops'], ['#release'], ['DM']]} pick={0} />
              <Pill ask>Kis group me bhejun?</Pill>
            </div>
          }>It finds the person, the channel, the ticket and the follow-up time. Anything unclear, it asks.</Step>
          <Step n="03" delay={140} title="It lands, then follows up" vis={
            <Incoming from="Riya" channel="devops" text="Staging deploy kar do." />
          }>Posted as you, with the tag and ticket link. No answer? Two reminders, then your escalation contact.</Step>
        </div>
      </Wrap>
    </section>
  )
}

const ASKS = [
  { said: 'Abhinav ko tag kar do', title: 'Two Abhinavs? It asks which one.', body: 'With their emails, so you can tell them apart.',
    q: '2 Abhinav hain, kaun sa?', o: [['Abhinav Sharma', 'abhinav.s@acme.co'], ['Abhinav Gupta', 'abhinav.g@acme.co']] },
  { said: 'Abhinav ko bolo deploy kar de', title: 'No group named? It lists his.', body: 'Only the channels Abhinav is actually in, plus DM on Slack.',
    q: 'Abhinav ko kis group me tag karun? Ya DM?', o: [['#devops'], ['#acme-team'], ['#release'], ['DM']] },
  { said: '@all ko bolo standup 10 baje', title: 'Everyone? It asks where.', body: 'Then tags the whole channel: @channel, @everyone, or the Teams channel.',
    q: 'Sabko kis group me bolun?', o: [['#general'], ['#engineering'], ['#acme-team'], ['#standup']] },
]

function Asks() {
  const [k, setK] = useState(0)
  const [auto, setAuto] = useState(true)
  const [picked, setPicked] = useState(false)
  // each example rotates in; after a beat, the answer lights its option
  useEffect(() => {
    setPicked(false)
    const p = setTimeout(() => setPicked(true), 1400)
    const n = auto && setTimeout(() => setK(x => (x + 1) % ASKS.length), 4200)
    return () => { clearTimeout(p); clearTimeout(n) }
  }, [k, auto])
  const a = ASKS[k]
  return (
    <section id="asks" className="pb-[90px] pt-10 sm:pb-[130px]">
      <Wrap className="grid items-center gap-10 lg:grid-cols-[1fr_1.05fr] lg:gap-20">
        <Reveal>
          <Kicker>Smart routing</Kicker>
          <H2>It asks before<br />it guesses.</H2>
          <Lead>Wrong person, wrong channel, wrong ticket: that's how handoffs get lost. Nemo resolves names in microseconds, and when two answers fit, it asks you.</Lead>
          <ul className="mt-10 flex flex-col gap-1.5">
            {ASKS.map((x, i) => (
              <li key={x.said} onClick={() => { setAuto(false); setK(i) }}
                className={`cursor-pointer rounded-[18px] border px-5 py-[18px] transition-colors duration-300 ${i === k ? 'border-cream/10 bg-bg2' : 'border-transparent'}`}>
                <span className="block font-serif text-[17px] italic text-coral2">“{x.said}”</span>
                <b className="block text-[17px] font-semibold tracking-[-.01em]">{x.title}</b>
                <span className="mt-1 block text-[15px] text-cream/65">{x.body}</span>
              </li>
            ))}
          </ul>
        </Reveal>
        <Reveal className="relative flex min-h-[440px] items-end justify-center overflow-hidden rounded-[32px] border border-cream/10 bg-[radial-gradient(120%_100%_at_80%_0%,#2a1d17,#141312_50%,#101010)] px-[18px] pb-[34px] pt-7 sm:min-h-[520px] sm:px-9 sm:pt-10">
          {/* the app it floats over, filler only */}
          <div aria-hidden="true" className="absolute -right-10 left-11 top-0 h-[280px] rounded-2xl border border-cream/10 bg-[#1c1c1e] opacity-90">
            <div className="flex h-[38px] items-center gap-[7px] border-b border-cream/10 px-3.5">{[0, 1, 2].map(i => <i key={i} className="size-[11px] rounded-full bg-[#333]" />)}</div>
            <div className="flex flex-col gap-3.5 px-6 py-[22px]">{[38, 82, 64, 30, 76, 52].map(w => <span key={w} className="h-[9px] rounded-[5px] bg-[#2a2a2d]" style={{ width: `${w}%` }} />)}</div>
          </div>
          <div key={k} className="relative flex w-full animate-[rise_.45s_cubic-bezier(.2,.8,.2,1)] flex-col items-center gap-3">
            <Options items={a.o} pick={picked ? 0 : -1} />
            <Pill ask>{a.q}</Pill>
          </div>
        </Reveal>
      </Wrap>
    </section>
  )
}

const SAID = {
  hinglish: ['Hinglish', 'Staging deploy kar do. Do ghante me check karungi.'],
  en: ['English', "Please deploy to staging. I'll check back in two hours."],
  hi: ['हिंदी', 'स्टेजिंग पर डिप्लॉय कर दो। दो घंटे में देखूँगी।'],
  ur: ['اردو', 'اسٹیجنگ پر ڈیپلائے کر دو۔ دو گھنٹے میں دیکھوں گی۔'],
}

function Languages() {
  const [l, setL] = useState('hinglish')
  return (
    <section id="languages" className={`${BAND} py-[90px] text-center sm:py-[130px]`}>
      <Wrap>
        <Reveal>
          <Kicker>Four languages</Kicker>
          <H2>Speak the way you speak.</H2>
          <Lead className="mx-auto">Say it in Hinglish, send it in English. Or Hindi, or Urdu, in their own scripts. Switch with one word, or one tap on the preview.</Lead>
        </Reveal>
        <Reveal className="mt-14 flex flex-col items-center gap-[30px]">
          <div role="tablist" className="inline-flex gap-0.5 rounded-full border border-cream/15 p-1">
            {Object.entries(SAID).map(([code, [label]]) => (
              <button key={code} role="tab" aria-selected={l === code} onClick={() => setL(code)}
                className={`h-10 cursor-pointer rounded-full px-[13px] text-sm font-medium transition-colors duration-300 sm:px-5 sm:text-[15px] ${l === code ? 'bg-cream text-[#111]' : 'text-cream/65'}`}>{label}</button>
            ))}
          </div>
          <div key={l} dir={l === 'ur' ? 'rtl' : 'ltr'}
            className={`min-h-[2.4em] max-w-[900px] animate-[rise_.4s_cubic-bezier(.2,.8,.2,1)] text-[clamp(30px,4vw,52px)] leading-[1.15] ${l === 'ur' ? 'font-urdu' : 'font-serif'}`}>
            {SAID[l][1]}
          </div>
          <div className="text-sm text-cream/40">Same message, translated on your Mac by the local model.</div>
        </Reveal>
      </Wrap>
    </section>
  )
}

function Tile({ span, title, children, vis, delay }) {
  return (
    <Reveal delay={delay} className={`${CARD} relative flex min-h-[380px] flex-col overflow-hidden p-[30px] ${span}`}>
      <h3 className="text-[21px] font-semibold tracking-[-.015em]">{title}</h3>
      <p className="mt-2 max-w-[420px] text-[15px] text-cream/65">{children}</p>
      <div className="mt-auto pt-[30px]">{vis}</div>
    </Reveal>
  )
}

const STATE = { Accepted: 'bg-[#1f9d63]/15 text-[#5fd49b]', Escalated: 'bg-coral/15 text-coral2', Sent: 'bg-cream/10 text-cream/65' }

function Features() {
  return (
    <section id="features" className="py-[90px] sm:py-[130px]">
      <Wrap>
        <Reveal className="text-center">
          <Kicker>Everything a handoff needs</Kicker>
          <H2>Not just a message.<br />A handoff that finishes.</H2>
        </Reveal>
        <div className="mt-16 grid gap-5 lg:grid-cols-6">
          <Tile span="lg:col-span-4" title="Tickets, created or updated" vis={<>
            <div className="mb-3.5 flex gap-2">
              {['Jira', 'Linear', 'Plane'].map((t, i) => <span key={t} className={`flex h-7 items-center rounded-full border px-3 text-[13px] ${i === 0 ? 'border-coral text-cream' : 'border-cream/15 text-cream/65'}`}>{t}</span>)}
            </div>
            <div className="max-w-[380px] rounded-[14px] bg-white px-[18px] py-4 text-ink shadow-[0_24px_60px_rgba(0,0,0,.55)]">
              <div className="flex items-center gap-2 text-xs font-semibold text-ink3"><i className="size-2 rounded-[2px] bg-[#2f6fec]" />DEVOPS-142 · Created by voice</div>
              <div className="mt-1.5 text-[15.5px] font-semibold">Deploy the release branch to staging</div>
              <div className="mt-3 flex flex-wrap gap-2"><Chip tone="tag">@Aman Gupta</Chip><Chip>Urgent</Chip><Chip>#devops</Chip></div>
            </div>
          </>}>Say “ticket bana do” and Nemo opens it in Jira, Linear or Plane, assigned to the person you tagged. Say a key like DEVOPS-142 and it comments there instead.</Tile>

          <Tile span="lg:col-span-2" delay={70} title="Follow-ups that chase for you" vis={
            <ul className="relative flex flex-col pl-[22px] before:absolute before:bottom-2 before:left-[5px] before:top-2 before:w-px before:bg-cream/15">
              {[['Sent to Aman', '2:00', 1], ['Reminder', '4:00'], ['Reminder', '6:00'], ['Escalated to Rahul', '8:00', 1]].map(([t, at, hot]) => (
                <li key={t + at} className={`relative flex justify-between gap-3 py-2 text-[14.5px] ${hot ? 'text-cream' : 'text-cream/65'}`}>
                  <i className={`absolute -left-[21px] top-[15px] size-[9px] rounded-full border-[1.5px] ${hot ? 'border-coral bg-coral' : 'border-cream/40 bg-bg2'}`} />
                  {t}<time className="tabular-nums text-cream/40">{at}</time>
                </li>
              ))}
            </ul>
          }>“2 ghante me check karna, nahi kare to Rahul ko batana.”</Tile>

          <Tile span="lg:col-span-2" title="Owners answer in one tap" vis={<Incoming label="Reminder" from="Riya" channel="devops" text="Staging deploy kar do." />}>
            Read aloud on their Mac. Accept, Busy or Done, by button or by voice: “haan, 5 baje tak.”
          </Tile>

          <Tile span="lg:col-span-4" delay={70} title="One record of who was asked what" vis={
            <div className="flex flex-col gap-2">
              {[['Staging deploy kar do.', 'Riya → Aman Gupta · #devops · DEVOPS-142 · 2h ago', 'Accepted'],
                ['Did you finish the task I gave you?', 'Riya → Abhinav Sharma · #acme-team · 5h ago', 'Escalated'],
                ['Kal ki meeting 11 baje hai.', 'Riya → everyone · #general · 1d ago', 'Sent']].map(([t, m, s]) => (
                <div key={t} className="flex items-center gap-3 rounded-[14px] border border-cream/10 bg-bg3 px-3.5 py-3 text-sm">
                  <div className="min-w-0 flex-1 truncate">{t}<small className="block text-[12.5px] text-cream/40">{m}</small></div>
                  <span className={`flex h-6 flex-none items-center rounded-xl px-2.5 text-xs font-semibold ${STATE[s]}`}>{s}</span>
                </div>
              ))}
            </div>
          }>Every handoff with its owner, ticket and full history: delivered, heard, reminded, accepted. Kept for 30 days, then deleted.</Tile>

          <Tile span="lg:col-span-3" title="Runs on your Mac" vis={
            <div className="flex flex-col gap-2">
              {[['Whisper Large v3 Turbo', 'Voice model · 0.57 GB', true], ['Qwen3 4B', 'AI model · 2.5 GB', true], ['Qwen3 8B', 'AI model · 5.0 GB · 16 GB+ RAM']].map(([n, s, on]) => (
                <div key={n} className={`flex items-center gap-3 rounded-xl px-3.5 py-3 text-ink ${on ? 'bg-[#fffaf7] shadow-[0_0_0_1px_#ffd9c9]' : 'bg-white shadow-[0_0_0_1px_rgba(20,22,28,.08)]'}`}>
                  <div className="flex-1"><b className="block text-sm font-semibold">{n}</b><small className="text-xs text-ink2">{s}</small></div>
                  {on ? <Chip tone="ok">In use</Chip> : <span className="flex h-[30px] items-center rounded-lg bg-ink px-3.5 text-[12.5px] font-semibold text-white">Download</span>}
                </div>
              ))}
            </div>
          }>Speech-to-text and the language model run locally on Apple Silicon. No audio upload, no per-minute bill.</Tile>

          <Tile span="lg:col-span-3" delay={70} title="Posted as you" vis={
            <Preview channel="devops" tag="Aman Gupta" meta={[['▣', 'New Jira ticket in DEVOPS'], ['◷', 'Check in 2h']]} message="Staging deploy kar do." className="max-w-[380px]" />
          }>Messages come from your own account on Slack, Teams and Google Chat, so they read like you wrote them. On Discord, Nemo's bot posts in your name.</Tile>
        </div>
      </Wrap>
    </section>
  )
}

function Speed() {
  const nums = [['<16', 'ms', 'Hotkey to listening'], ['~0.3', 's', 'Speech to text, on device'], ['µs', '', 'To find the person and channel'], ['1–2', 's', 'Speech to preview']]
  return (
    <section id="speed" className="pb-[90px] pt-10 sm:pb-[130px]">
      <Wrap>
        <Reveal>
          <Kicker>Built for speed</Kicker>
          <H2>Faster than<br />typing it out.</H2>
          <Lead>Routing is deterministic, written in Rust, and runs before any model call. While Nemo asks you a question, the model is already writing the message.</Lead>
        </Reveal>
        <Reveal className="mt-16 grid border-y border-cream/10 sm:grid-cols-2 lg:grid-cols-4">
          {nums.map(([v, unit, l], i) => (
            <div key={l} className={`border-cream/10 px-7 py-11 max-sm:border-b lg:border-r lg:last:border-r-0 ${i < 2 ? 'sm:max-lg:border-b' : ''} ${i % 2 === 0 ? 'sm:max-lg:border-r' : ''}`}>
              <div className="font-serif text-[clamp(46px,5vw,68px)] leading-none tracking-[-.02em]">{v}{unit && <small className="ml-1 text-[.5em] text-cream/65">{unit}</small>}</div>
              <div className="mt-3 text-[15px] text-cream/65">{l}</div>
            </div>
          ))}
        </Reveal>
        <p className="mt-[18px] text-[13px] text-cream/40">Design targets on Apple Silicon with the recommended models.</p>
      </Wrap>
    </section>
  )
}

const ICONS = {
  mic: <><rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5 11a7 7 0 0 0 14 0M12 18v3" /></>,
  lock: <><rect x="4" y="10" width="16" height="11" rx="2.5" /><path d="M8 10V7a4 4 0 0 1 8 0v3" /></>,
  clock: <><circle cx="12" cy="12" r="9" /><path d="M12 7v5l3 2" /></>,
  code: <path d="M8 9l-4 3 4 3M16 9l4 3-4 3M13.5 6l-3 12" />,
}

function Privacy() {
  const items = [
    ['mic', 'On-device voice', 'Whisper and the language model run locally. Nothing you say is uploaded.'],
    ['lock', 'Keychain sign-in', "Slack, Teams, Google, Discord and tracker tokens stay in your Mac's Keychain, never on our servers."],
    ['clock', '30-day records', 'Handoff records are kept for 30 days so follow-ups work, then deleted automatically.'],
    ['code', 'Open source', 'Read every line on GitHub. See exactly what is stored and where.'],
  ]
  return (
    <section id="privacy" className={`${BAND} py-[90px] sm:py-[130px]`}>
      <Wrap>
        <Reveal className="max-w-[760px]">
          <Kicker>Privacy</Kicker>
          <H2>Your voice stays<br />on your laptop.</H2>
          <Lead>Audio and transcripts never leave your Mac. Account sign-ins live in your Keychain. Records are deleted after 30 days.</Lead>
        </Reveal>
        <div className="mt-[60px] grid gap-5 sm:grid-cols-2 lg:grid-cols-4">
          {items.map(([ic, h, p], i) => (
            <Reveal key={h} delay={i * 70} className="border-t border-cream/15 pt-[22px]">
              <div className="mb-[18px] grid size-10 place-items-center rounded-xl border border-cream/10 bg-bg2 text-coral2">
                <svg className="size-5" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7">{ICONS[ic]}</svg>
              </div>
              <h3 className="text-lg font-semibold">{h}</h3>
              <p className="mt-2 text-[15px] text-cream/65">{p}</p>
            </Reveal>
          ))}
        </div>
        <Reveal className="mt-10"><Button href="/privacy.html" variant="ghost" small>How your data is handled →</Button></Reveal>
      </Wrap>
    </section>
  )
}

function Roles() {
  const roles = [
    ['Engineering leads', 'Assign, ticket and track from between meetings, without opening three tabs.', 'Aman ko bolo PR review kare, DEVOPS-12 pe comment kar do.'],
    ['Ops and on-call', 'Escalations that escalate themselves when nobody answers.', 'Abhi check karo, nahi kare to Rahul ko batana.'],
    ['Founders', 'Ten handoffs on a walk. Every one with an owner and a record.', 'Sabko bolo kal ka demo 11 baje hai.'],
    ['Support teams', 'Route a customer issue to the right engineer with a ticket attached.', 'Backend channel me ticket bana do, urgent.'],
  ]
  return (
    <section id="teams" className="py-[90px] sm:py-[130px]">
      <Wrap>
        <Reveal className="text-center">
          <Kicker>For teams that hand off work all day</Kicker>
          <H2>Less chasing.<br />More done.</H2>
        </Reveal>
        <div className="mt-[60px] grid gap-5 sm:grid-cols-2 lg:grid-cols-4">
          {roles.map(([h, p, q], i) => (
            <Reveal key={h} delay={i * 70} className="flex min-h-[260px] flex-col rounded-3xl border border-cream/10 bg-bg2 p-[26px]">
              <h3 className="text-[19px] font-semibold">{h}</h3>
              <p className="mt-2 text-[15px] text-cream/65">{p}</p>
              <p className="mt-auto pt-[22px] font-serif text-[19px] italic leading-[1.3]">“{q}”</p>
            </Reveal>
          ))}
        </div>
      </Wrap>
    </section>
  )
}

const FAQ = [
  ['What is Nemo?', <>A Mac app for handing off work by voice. Hold <Code>⌥ Space</Code>, say who should do what, and Nemo posts it in the right channel with the person tagged, creates or updates the ticket, and follows up until the owner answers.</>],
  ['Which apps does it work with?', 'Slack, Microsoft Teams, Google Chat and Discord for messages; Jira, Linear and Plane for tickets. Connect any mix of them from the app.'],
  ['Which languages can I speak?', 'English, Hinglish, Hindi and Urdu, mixed freely. You choose the language the message is sent in: say “English me bhejo” or tap it on the preview.'],
  ["What happens when it isn't sure who I mean?", 'It asks. Two people with the same name, a person with no group named, “@all” with no channel: Nemo shows the options on a card and you pick by voice (“pehla”, “Sharma”) or by click.'],
  ['Does my voice leave my laptop?', "No. Speech-to-text and the language model run on your Mac. Only the final message is posted to your chat app, and a handoff record goes to Nemo's relay so follow-ups can work."],
  ['Where are my messages stored?', "The message is in your chat app, as if you'd typed it. Nemo keeps a handoff record (text, owner, ticket, history) for 30 days to run reminders and escalations, then deletes it. Your sign-in tokens never leave your Keychain."],
  ['Do the people I message need Nemo?', 'No. They get a normal tagged message, and reminders arrive in the same thread. With Nemo installed, they also hear it read aloud and can answer Accept, Busy or Done in one tap.'],
  ['How do follow-ups and escalation work?', 'Say when to check (“2 ghante me check karna”) and who to tell if nothing happens (“nahi kare to Rahul ko batana”). Nemo sends two reminders, then escalates. Any answer from the owner stops it.'],
  ['What do I need to run it?', 'A Mac with Apple Silicon. The models download in the app: about 3 GB for the recommended pair, more for the larger ones. 16 GB of RAM lets you use the bigger language model.'],
  ['Is it free?', 'Nemo is in beta and free to download. The code is on GitHub.'],
  ['Windows or Linux?', 'Not yet. macOS on Apple Silicon comes first; Windows and Linux are on the roadmap.'],
]

function Code({ children }) {
  return <code className="rounded-[5px] bg-bg3 px-1.5 py-px text-[.9em]">{children}</code>
}

function Faq() {
  return (
    <section id="faq" className="pb-[90px] pt-10 sm:pb-[130px]">
      <Wrap>
        <Reveal className="text-center"><Kicker>FAQ</Kicker><H2>Good questions.</H2></Reveal>
        <Reveal className="mx-auto mt-14 max-w-[860px]">
          {FAQ.map(([q, a], i) => (
            <details key={q} open={i === 0} className="group border-b border-cream/10">
              <summary className="flex cursor-pointer list-none items-center justify-between gap-5 px-1 py-6 text-lg font-medium">
                {q}<span className="text-[26px] font-light text-cream/65 transition-transform duration-300 ease-out-soft group-open:rotate-45">+</span>
              </summary>
              <p className="max-w-[740px] px-1 pb-[26px] text-cream/65">{a}</p>
            </details>
          ))}
        </Reveal>
      </Wrap>
    </section>
  )
}

function Final() {
  return (
    <section className="relative overflow-hidden pb-[140px] pt-[150px] text-center">
      <div className="pointer-events-none absolute -bottom-[300px] left-1/2 h-[700px] w-[1200px] -translate-x-1/2 bg-[radial-gradient(closest-side,rgba(255,107,61,.16),transparent_70%)]" />
      <Wrap className="relative">
        <Reveal><img src="/nemo-icon.svg" alt="" className="mx-auto mb-[34px] size-[84px] rounded-[22px] shadow-[0_30px_80px_-20px_rgba(255,107,61,.35)]" /></Reveal>
        <Reveal><H2 className="!text-[clamp(48px,7vw,96px)]">Stop chasing.<br /><Accent>Start saying.</Accent></H2></Reveal>
        <Reveal><Lead className="mx-auto">Your next handoff is one sentence away.</Lead></Reveal>
        <Reveal className="mt-[34px] flex flex-wrap justify-center gap-3">
          <Button href="/download.html">Download for Mac</Button><Button href={GITHUB} variant="ghost">View on GitHub</Button>
        </Reveal>
      </Wrap>
    </section>
  )
}
