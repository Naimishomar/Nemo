import { Page } from '../components/Chrome.jsx'
import { CTA, GITHUB, PageHero, Reveal, Wrap } from '../components/ui.jsx'

// Mirrors the Status section of the README.
const COLS = [
  { title: 'Built', tone: 'bg-[#1f9d63]', items: ['Voice pipeline: hotkey, Whisper, local model', 'Routing that asks when unsure', 'Slack, Teams, Google Chat, Discord', 'Jira, Linear, Plane tickets', 'Relay: live delivery, offline queue', 'Reminders and escalation', '30-day retention', 'English, Hinglish, Hindi, Urdu'] },
  { title: 'Being verified', tone: 'bg-[#e0a43a]', items: ['Sign-in round trips against live Slack, Microsoft, Google and Discord', 'Chat API calls on every platform', 'Tracker API calls on Jira, Linear and Plane'] },
  { title: 'Next', tone: 'bg-coral', items: ['WhatsApp', 'DMs on Teams, Google Chat and Discord', 'Team directory: “DevOps team ko bolo”', 'Team-wide escalation rules', 'Close the ticket when the owner says Done', 'Windows and Linux'] },
]

export default function Roadmap() {
  return (
    <Page>
      <PageHero kicker="Roadmap" title={<>Where Nemo<br />is going.</>}>
        What works today, what’s being tested against live services, and what’s next. Want something sooner? <a href={`${GITHUB}/issues`} className="text-coral2">Open an issue</a>.
      </PageHero>
      <section className="pb-24">
        <Wrap className="grid gap-5 lg:grid-cols-3">
          {COLS.map((c, i) => (
            <Reveal key={c.title} delay={i * 70} className="rounded-[28px] border border-cream/10 bg-bg2 p-7">
              <h2 className="flex items-center gap-2.5 text-[20px] font-semibold"><i className={`size-2.5 rounded-full ${c.tone}`} />{c.title}<span className="ml-auto text-[14px] font-normal text-cream/40">{c.items.length}</span></h2>
              <ul className="mt-5 flex flex-col gap-2">
                {c.items.map(it => <li key={it} className="rounded-[14px] border border-cream/10 bg-bg px-4 py-3 text-[15px]">{it}</li>)}
              </ul>
            </Reveal>
          ))}
        </Wrap>
      </section>
      <CTA />
    </Page>
  )
}
