import { Footer, Nav } from '../components/Chrome.jsx'
import { GITHUB, Kicker, Lead, Wrap } from '../components/ui.jsx'

const STORED = [
  ['Your voice and the transcript', "Your Mac's memory only", 'Until the message is processed'],
  ['Slack, Teams, Google Chat and Discord sign-ins', "Your Mac's Keychain", 'Until you press Disconnect'],
  ['Jira, Linear and Plane API keys', "Your Mac's Keychain", 'Until you press Disconnect'],
  ['Model choice, hotkey, language', 'A settings file on your Mac', 'Until you change them'],
  ['Handoff record: message, owner, channel, ticket, history', "Nemo's relay, in object storage", '30 days from creation, then deleted'],
  ['A message waiting for an offline laptop', "Nemo's relay, in object storage", 'Until delivered, at most 30 days'],
  ['The message you sent', 'Your chat app and tracker', 'Their own retention rules'],
]

function Section({ title, children }) {
  return (
    <>
      <h2 className="mt-16 font-serif text-[clamp(30px,3.6vw,44px)] leading-none">{title}</h2>
      <p className="mt-4 text-[17px] text-cream/65">{children}</p>
    </>
  )
}

export default function Privacy() {
  return (
    <>
      <Nav />
      <main className="pb-[120px] pt-[90px]">
        <Wrap>
          <div className="max-w-[760px]">
            <Kicker>Privacy</Kicker>
            <h1 className="font-serif text-[clamp(48px,7vw,92px)] leading-none tracking-[-.02em]">Your voice stays yours.</h1>
            <Lead>Nemo is built so the most personal part, what you say out loud, never leaves your Mac. Here is everything else: what is stored, where, and for how long.</Lead>
          </div>

          <h2 id="stored" className="mt-[90px] font-serif text-[clamp(34px,4vw,52px)] leading-none">What is stored, and where</h2>
          <div className="overflow-x-auto">
            <table className="mt-7 w-full min-w-[620px] border-collapse text-[15px]">
              <thead><tr>{['What', 'Where', 'How long'].map(h => (
                <th key={h} className="border-b border-cream/10 px-3.5 py-4 text-left text-[12.5px] font-semibold uppercase tracking-[.1em] text-cream/40">{h}</th>
              ))}</tr></thead>
              <tbody>{STORED.map(row => (
                <tr key={row[0]}>{row.map((c, i) => <td key={i} className={`border-b border-cream/10 px-3.5 py-4 align-top ${i === 0 ? 'font-medium text-cream' : 'text-cream/65'}`}>{c}</td>)}</tr>
              ))}</tbody>
            </table>
          </div>

          <div className="max-w-[760px]">
            <Section title="Why the relay keeps a record">
              Follow-ups, reminders and escalation need to happen while laptops are closed. The relay keeps the handoff record so it can remind the owner, tell you when they answer, and escalate when they don't. It is deleted after 30 days.
            </Section>
            <Section title="What the relay never keeps">
              Your audio, your transcripts and your sign-in tokens. When your Mac connects, the relay checks your token with Slack, Microsoft, Google or Discord to confirm who you are, and does not store it.
            </Section>
            <Section title="Check it yourself">
              Nemo is open source. The storage code, the retention sweep and the relay are on <a href={GITHUB} className="text-coral2">GitHub</a>.
            </Section>
          </div>
        </Wrap>
      </main>
      <Footer />
    </>
  )
}
