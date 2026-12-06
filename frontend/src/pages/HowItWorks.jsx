import { Page } from '../components/Chrome.jsx'
import { BAND, Block, CTA, Card, GITHUB, PageHero, Reveal, Table } from '../components/ui.jsx'

const PIPELINE = [
  ['Hotkey', 'You hold ⌥ Space. The mic opens in under 16 ms.', 'On your Mac'],
  ['Speech to text', 'Whisper transcribes on Apple Silicon with Metal, about 0.3 s after you let go.', 'On your Mac'],
  ['Routing', 'Deterministic Rust code finds the person, channel and ticket in microseconds. Ties become a question.', 'On your Mac'],
  ['Writing', 'A local language model (Qwen3) writes the message in the language you chose, and starts while you answer any question.', 'On your Mac'],
  ['Preview', 'You see channel, tag, ticket and follow-up, and say “haan”.', 'On your Mac'],
  ['Post', 'Sent from your own account on Slack, Teams or Google Chat; from Nemo\'s bot on Discord.', 'Your chat app'],
  ['Follow up', 'The relay keeps the handoff record, delivers it to the owner\'s Nemo, reminds and escalates.', 'Nemo relay'],
]

export default function HowItWorks() {
  return (
    <Page>
      <PageHero kicker="How it works" title={<>From your voice<br />to their to-do list.</>}>
        Most of Nemo runs on your Mac. The only server is a small relay that keeps follow-ups going while laptops are closed.
      </PageHero>

      <section className="pb-10">
        <div className="mx-auto max-w-[1180px] px-[18px] sm:px-7">
          <ol className="relative flex flex-col">
            {PIPELINE.map(([t, p, where], i) => (
              <Reveal as="li" key={t} delay={i * 40} className="grid grid-cols-[56px_1fr] gap-5 border-t border-cream/10 py-7 sm:grid-cols-[80px_1fr_180px]">
                <span className="font-serif text-[40px] leading-none text-coral">{String(i + 1).padStart(2, '0')}</span>
                <div><h3 className="text-[20px] font-semibold">{t}</h3><p className="mt-1.5 max-w-[620px] text-[15.5px] text-cream/65">{p}</p></div>
                <span className="col-start-2 self-start justify-self-start rounded-full border border-cream/15 px-3 py-1 text-[13px] text-cream/65 sm:col-start-3 sm:justify-self-end">{where}</span>
              </Reveal>
            ))}
          </ol>
        </div>
      </section>

      <Block kicker="The pieces" title="Three parts, one job." className={BAND}>
        <div className="mt-12 grid gap-5 lg:grid-cols-3">
          <Card title="The Mac app" className="!bg-bg">
            Written in Rust. Holds the hotkey, mic, Whisper, the local model (through llama.cpp), routing, and your connections to chat apps and trackers. Tokens live in the macOS Keychain.
          </Card>
          <Card title="The relay" delay={70} className="!bg-bg">
            A small Rust server speaking gRPC. Delivers handoffs live between laptops, queues them for laptops that are offline, keeps records, runs reminders and escalation, and brokers sign-in for chat apps.
          </Card>
          <Card title="Object storage" delay={140} className="!bg-bg">
            Handoff records and queued messages sit in Cloudflare R2. The relay sweeps every hour and deletes anything older than 30 days.
          </Card>
        </div>
      </Block>

      <Block kicker="Why it's fast" title="Rules first, model second." lead="Routing never waits for a language model. The model only writes the sentence, and it starts writing while Nemo is still asking you which Abhinav you meant.">
        <Table head={['Step', 'Target', 'How']} rows={[
          ['Hotkey to listening', '< 16 ms', 'Global hotkey, mic stream already warm'],
          ['Speech to text', '~0.3 s', 'Whisper Large v3 Turbo on Metal'],
          ['Find person and channel', 'microseconds', 'In-memory directory, deterministic matching'],
          ['Speech to preview', '1–2 s', 'Local model, speculative start while you answer'],
        ]} />
        <p className="mt-4 text-[13px] text-cream/40">Design targets on Apple Silicon with the recommended models.</p>
      </Block>

      <Block kicker="Read the code" title="Nothing hidden." className={BAND} lead={<>The high-level and low-level designs, the protocol and every line of code are on <a href={GITHUB} className="text-coral2">GitHub</a>.</>}>
        <div className="mt-10 flex flex-wrap gap-3 text-[15px]">
          {[['High-level design', 'docs/HLD.md'], ['Low-level design', 'docs/LLD.md'], ['Protocol', 'proto/nemo.proto']].map(([t, f]) => (
            <a key={f} href={`${GITHUB}/blob/main/${f}`} className="rounded-full border border-cream/15 px-4 py-2 text-cream/80 hover:bg-cream/5 hover:text-cream">{t} →</a>
          ))}
        </div>
      </Block>

      <CTA />
    </Page>
  )
}
