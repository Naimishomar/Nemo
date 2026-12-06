import { Page } from '../components/Chrome.jsx'
import { GITHUB, PageHero, Reveal, Wrap } from '../components/ui.jsx'

// From the project's commit history.
const RELEASES = [
  { date: 'December 7, 2026', title: 'Asks when unsure', items: [
    'Two people with the same name? Nemo asks which one, with their emails.',
    'No channel named? It lists the groups that person is in, plus DM on Slack.',
    '“@all” or “sabko” asks which channel, then tags everyone: @channel, @everyone, or the Teams channel.',
    'Answer by name, by position (“pehla”, “2”) or by tap.',
    'The message starts writing while you answer, so the preview is ready sooner.',
    'New website, logo and product demo.',
  ] },
  { date: 'December 6, 2026', title: 'Teams, Google Chat and Discord', items: [
    'Connect Microsoft Teams, Google Chat and Discord alongside Slack.',
    'Team directories load from each platform, so names resolve everywhere.',
    'Post and remind on every connected platform; say “teams me” or “discord pe” to choose.',
    'Relay accepts HTTP/1.1, so Slack sign-in works through tunnels.',
  ] },
  { date: 'December 6, 2026', title: 'First release', items: [
    'Hold ⌥ Space and speak: on-device Whisper and a local language model.',
    'Slack posting with mentions, previews and “Bhej doon?”.',
    'Jira, Linear and Plane tickets: create, assign, comment.',
    'Follow-ups, reminders and escalation through the relay.',
    'Owners answer Accept, Busy or Done, read aloud on their Mac.',
    'Handoff records kept 30 days, then deleted.',
  ] },
]

export default function Changelog() {
  return (
    <Page>
      <PageHero kicker="Changelog" title="What’s new.">
        Every change to Nemo, newest first. The full history is on <a href={`${GITHUB}/commits`} className="text-coral2">GitHub</a>.
      </PageHero>
      <section className="pb-28">
        <Wrap className="flex flex-col">
          {RELEASES.map(r => (
            <Reveal key={r.title} className="grid gap-4 border-t border-cream/10 py-12 lg:grid-cols-[240px_1fr] lg:gap-12">
              <time className="text-[15px] text-cream/40">{r.date}</time>
              <div>
                <h2 className="font-serif text-[clamp(30px,3.4vw,42px)] leading-none">{r.title}</h2>
                <ul className="mt-6 flex flex-col gap-3 text-[16px] text-cream/65">
                  {r.items.map(it => <li key={it} className="flex gap-3"><i className="mt-[10px] size-[5px] flex-none rounded-full bg-coral" />{it}</li>)}
                </ul>
              </div>
            </Reveal>
          ))}
        </Wrap>
      </section>
    </Page>
  )
}
