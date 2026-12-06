import { Page } from '../components/Chrome.jsx'
import { CTA, PageHero, Reveal, Wrap } from '../components/ui.jsx'
import { Pill } from '../components/AppUI.jsx'

const CASES = [
  { team: 'Engineering leads', title: 'Assign between meetings.', pain: 'Reviews, deploys and bugs pile up while you jump between calls. Typing each one into chat and the tracker is the part that never happens.',
    say: 'Aman ko bolo PR review kare, DEVOPS-12 pe comment kar do, kal puchna',
    gets: ['Aman tagged in the right channel', 'A comment on DEVOPS-12 with the request', 'A reminder tomorrow if he hasn’t answered'] },
  { team: 'Ops and on-call', title: 'Escalation that escalates itself.', pain: 'At 2 a.m. nobody remembers to check whether the first person picked it up. The handoff just sits.',
    say: 'Abhi check karo, urgent hai, aadhe ghante me check karna, nahi kare to Rahul ko batana',
    gets: ['An urgent ticket, assigned', 'A check in 30 minutes', 'Rahul told after two reminders with no answer'] },
  { team: 'Founders', title: 'Ten handoffs on a walk.', pain: 'Ideas and asks come while you’re away from the keyboard. By the time you’re back, half are gone.',
    say: 'Sabko bolo kal ka demo 11 baje hai',
    gets: ['Nemo asks which channel', 'The whole channel tagged', 'A record of who was told, kept for 30 days'] },
  { team: 'Support teams', title: 'From customer to engineer, with a ticket.', pain: 'Routing an issue means finding the right engineer, writing it up, and opening a ticket nobody forgets.',
    say: 'Backend channel me Priya ko bolo login fail ho raha hai, ticket bana do, urgent',
    gets: ['Priya tagged in #backend', 'An urgent ticket linked in the message', 'Her Accept, Busy or Done back to you'] },
]

export default function UseCases() {
  return (
    <Page>
      <PageHero kicker="Use cases" title={<>For teams that hand off<br />work all day.</>}>
        Wherever work moves between people, a handoff can get lost. Here’s how different teams use one sentence instead.
      </PageHero>

      <section className="pb-24">
        <Wrap className="flex flex-col gap-6">
          {CASES.map((c, i) => (
            <Reveal key={c.team} className="grid gap-8 rounded-[32px] border border-cream/10 bg-bg2 p-8 sm:p-10 lg:grid-cols-[1fr_1.1fr] lg:gap-14">
              <div>
                <div className="text-[13px] font-semibold uppercase tracking-[.12em] text-coral2">{String(i + 1).padStart(2, '0')} · {c.team}</div>
                <h2 className="mt-3 font-serif text-[clamp(32px,3.6vw,46px)] leading-[1.02]">{c.title}</h2>
                <p className="mt-4 text-[16px] text-cream/65">{c.pain}</p>
              </div>
              <div className="flex flex-col gap-6">
                <div className="flex flex-col items-start gap-2">
                  <span className="text-[13px] uppercase tracking-[.1em] text-cream/40">You say</span>
                  <div className="max-w-full overflow-hidden"><Pill>{c.say}</Pill></div>
                </div>
                <div>
                  <span className="text-[13px] uppercase tracking-[.1em] text-cream/40">Nemo does</span>
                  <ul className="mt-3 flex flex-col gap-2.5 text-[15.5px]">
                    {c.gets.map(g => <li key={g} className="flex gap-3"><span className="text-coral">✓</span>{g}</li>)}
                  </ul>
                </div>
              </div>
            </Reveal>
          ))}
        </Wrap>
      </section>

      <CTA />
    </Page>
  )
}
