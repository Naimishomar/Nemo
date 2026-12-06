import { Page } from '../components/Chrome.jsx'
import { CTA, PageHero, Reveal, Wrap } from '../components/ui.jsx'

// Phrases are the ones Nemo's router understands (desktop/src/route.rs).
const SECTIONS = [
  { id: 'who', title: 'Who', body: 'Say the person’s name. First name is enough; Nemo asks if two people share it.', say: [
    ['Aman ko bolo staging deploy kar de', 'Tags Aman'],
    ['Abhinav ko tag kar do', 'Asks which Abhinav if there are two'],
    ['Aman ko… nahi, Rahul ko bolo', 'The correction wins'],
    ['@all ko bolo standup 10 baje', 'Asks which channel, then tags everyone'],
  ] },
  { id: 'where', title: 'Where', body: 'Name the channel, or let Nemo list the ones the person is in.', say: [
    ['devops me Aman ko bolo…', 'Posts in #devops'],
    ['teams me bolo…', 'Uses Microsoft Teams when several apps are connected'],
    ['discord pe bolo…', 'Uses Discord'],
  ] },
  { id: 'answer', title: 'Answering Nemo', body: 'When Nemo shows options, answer by name, by number, or by tapping.', say: [
    ['Sharma', 'Picks Abhinav Sharma'],
    ['pehla / second / 2', 'Picks by position'],
    ['DM', 'Sends as a direct message (Slack)'],
  ] },
  { id: 'tickets', title: 'Tickets', body: 'Ask for a ticket, or name one to comment on it.', say: [
    ['devops me ticket bana do', 'Opens a ticket, assigned to the person you tagged'],
    ['DEVOPS-12 me add kar do', 'Comments on DEVOPS-12'],
    ['urgent hai / jaldi / asap', 'Marks the ticket urgent'],
  ] },
  { id: 'follow', title: 'Follow-ups and escalation', body: 'Say when to check, and who to tell if nothing happens.', say: [
    ['2 ghante me check karna', 'Reminder in 2 hours'],
    ['aadhe ghante me yaad dilana', 'Reminder in 30 minutes'],
    ['kal puchna', 'Reminder tomorrow'],
    ['nahi kare to Rahul ko batana', 'Escalates to Rahul after two reminders'],
  ] },
  { id: 'preview', title: 'At the preview', body: 'Nemo asks “Bhej doon?” before anything is sent.', say: [
    ['haan / bhej do / ok', 'Sends'],
    ['ruko / mat bhejo / cancel', 'Cancels, nothing is sent'],
    ['English me bhejna', 'Rewrites it in English first'],
  ] },
  { id: 'owner', title: 'When it’s for you', body: 'Handoffs to you arrive as a card, read aloud. Answer by voice or button.', say: [
    ['haan, 5 baje tak', 'Accept'],
    ['baad me / abhi nahi / busy', 'Busy'],
    ['ho gaya / kar diya / done', 'Done'],
  ] },
]

export default function Guide() {
  return (
    <Page>
      <PageHero kicker="Voice guide" title={<>How to talk<br />to Nemo.</>}>
        You don’t need commands. Say it the way you’d tell a colleague. These are the phrases Nemo listens for, so you know what works.
      </PageHero>

      <section className="pb-24">
        <Wrap className="grid gap-12 lg:grid-cols-[220px_1fr]">
          <nav className="lg:sticky lg:top-24 lg:self-start">
            <ul className="flex flex-wrap gap-2 text-[15px] text-cream/65 lg:flex-col lg:gap-1">
              {SECTIONS.map(s => <li key={s.id}><a href={`#${s.id}`} className="block rounded-lg px-3 py-1.5 hover:bg-cream/5 hover:text-cream max-lg:border max-lg:border-cream/10">{s.title}</a></li>)}
            </ul>
          </nav>
          <div className="flex flex-col gap-16">
            <Reveal className="rounded-[24px] border border-cream/10 bg-bg2 p-7">
              <div className="text-[13px] font-semibold uppercase tracking-[.12em] text-coral2">All at once</div>
              <p className="mt-3 font-serif text-[clamp(24px,2.6vw,32px)] italic leading-[1.25]">“Aman ko bolo staging deploy kar de, devops me ticket bana do, 2 ghante me check karna, nahi kare to Rahul ko batana.”</p>
              <p className="mt-3 text-[15px] text-cream/65">One sentence: the person, the channel, a ticket, a follow-up and an escalation contact.</p>
            </Reveal>
            {SECTIONS.map(s => (
              <Reveal as="section" key={s.id} id={s.id} className="scroll-mt-24">
                <h2 className="font-serif text-[clamp(32px,3.6vw,44px)] leading-none">{s.title}</h2>
                <p className="mt-3 text-[16.5px] text-cream/65">{s.body}</p>
                <ul className="mt-6 divide-y divide-cream/10 border-y border-cream/10">
                  {s.say.map(([phrase, does]) => (
                    <li key={phrase} className="grid gap-1 py-4 sm:grid-cols-[1fr_1fr] sm:gap-6">
                      <span className="font-serif text-[20px] italic text-coral2">“{phrase}”</span>
                      <span className="text-[15px] text-cream/65 sm:pt-1">{does}</span>
                    </li>
                  ))}
                </ul>
              </Reveal>
            ))}
            <Reveal className="text-[15px] text-cream/65">
              <b className="font-semibold text-cream">Languages.</b> Speak English, Hinglish, Hindi or Urdu. The preview has a language switch, or say the language: “English me bhejna”.
            </Reveal>
          </div>
        </Wrap>
      </section>

      <CTA title="Say your first handoff." more={['See all features', '/features.html']} />
    </Page>
  )
}
