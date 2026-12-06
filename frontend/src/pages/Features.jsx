import { Page } from '../components/Chrome.jsx'
import { BAND, Block, CTA, Card, PageHero, Reveal } from '../components/ui.jsx'
import { Chip, Incoming, Options, Pill, Preview } from '../components/AppUI.jsx'

/** One feature: copy on one side, the app's own surface on the other. */
function Row({ kicker, title, children, vis, flip }) {
  return (
    <Reveal className={`grid items-center gap-10 py-14 lg:grid-cols-2 lg:gap-20 ${flip ? 'lg:[&>*:first-child]:order-2' : ''}`}>
      <div>
        <div className="mb-3 text-[13px] font-semibold uppercase tracking-[.12em] text-coral2">{kicker}</div>
        <h3 className="font-serif text-[clamp(32px,3.6vw,46px)] leading-[1.02] tracking-[-.015em]">{title}</h3>
        <div className="mt-4 max-w-[520px] text-[16.5px] text-cream/65 [&_b]:font-semibold [&_b]:text-cream [&_p+p]:mt-3">{children}</div>
      </div>
      <div className="flex min-h-[300px] items-center justify-center rounded-[28px] border border-cream/10 bg-[radial-gradient(110%_90%_at_80%_0%,rgba(255,107,61,.12),var(--color-bg2)_60%)] p-8">{vis}</div>
    </Reveal>
  )
}

const MORE = [
  ['Corrections mid-sentence', '“Aman ko… nahi, Rahul ko bolo.” Who and where come from your newest words, so a correction replaces the last guess.'],
  ['Urgent, when you say so', '“urgent”, “jaldi”, “asap” or “turant” marks the ticket urgent in Jira, Linear or Plane.'],
  ['Pick the platform', 'Connected to more than one chat app? Say “teams me” or “discord pe” and it posts there.'],
  ['Cancel any time', '“Ruko”, “mat bhejo” or “cancel” at the preview, and nothing is sent.'],
  ['Comment on a ticket', 'Say an issue key, “DEVOPS-12 me add kar do”, and Nemo comments there instead of opening a new one.'],
  ['Handoffs list', 'Everything you sent, with the owner, ticket link and full history, in the app under Handoffs.'],
]

export default function Features() {
  return (
    <Page>
      <PageHero kicker="Features" title={<>One sentence.<br />Everything after it.</>}>
        A message, a tag, a ticket, a reminder and an escalation contact usually take five apps and two minutes. With Nemo they take one sentence, spoken.
      </PageHero>

      <section className="pb-10">
        <div className="mx-auto max-w-[1180px] px-[18px] sm:px-7">
          <Row kicker="Voice" title="Talk like you talk." vis={<Pill>Aman ko bolo staging deploy kar de, 2 ghante me check karna</Pill>}>
            <p>Hold <b>⌥ Space</b> anywhere on your Mac and speak. Ramble, restart, mix English and Hindi. Whisper turns it into text on your Mac; nothing is uploaded.</p>
            <p>Let go and Nemo starts working out who, where and what.</p>
          </Row>
          <Row flip kicker="Routing" title="The right person, the right channel." vis={
            <div className="flex w-full flex-col items-center gap-3">
              <Options items={[['Abhinav Sharma', 'abhinav.s@acme.co'], ['Abhinav Gupta', 'abhinav.g@acme.co']]} pick={0} />
              <Pill ask>2 Abhinav hain, kaun sa?</Pill>
            </div>
          }>
            <p>Names are matched against your team's directory in microseconds, before any model runs. If one person fits, it's them. If two do, Nemo asks, with emails so you can tell them apart.</p>
            <p>Name no channel and it lists only the groups that person is actually in, plus a DM on Slack. Say “@all” and it asks which channel to tag.</p>
          </Row>
          <Row kicker="Preview" title="See it before it goes." vis={
            <Preview channel="devops" tag="Aman Gupta" meta={[['▣', 'New Jira ticket'], ['◷', 'Check in 2h · then Rahul']]} message="Staging deploy kar do." />
          }>
            <p>Every handoff shows a preview: the channel, the tag, the ticket, the follow-up. Nemo asks “Bhej doon?” and waits.</p>
            <p>Say <b>haan</b> to send, <b>ruko</b> to cancel, or <b>English me bhejna</b> to switch the language first.</p>
          </Row>
          <Row flip kicker="Tickets" title="The ticket opens itself." vis={
            <div className="w-full max-w-[380px] rounded-[14px] bg-white px-[18px] py-4 text-ink shadow-[0_24px_60px_rgba(0,0,0,.35)]">
              <div className="flex items-center gap-2 text-xs font-semibold text-ink3"><i className="size-2 rounded-[2px] bg-[#2f6fec]" />DEVOPS-142 · Created by voice</div>
              <div className="mt-1.5 text-[15.5px] font-semibold">Deploy the release branch to staging</div>
              <div className="mt-3 flex flex-wrap gap-2"><Chip tone="tag">@Aman Gupta</Chip><Chip>Urgent</Chip></div>
            </div>
          }>
            <p>“Ticket bana do” opens one in Jira, Linear or Plane, assigned to the person you tagged, linked in the message.</p>
            <p>Say an issue key and Nemo adds a comment there instead.</p>
          </Row>
          <Row kicker="Follow-ups" title="It chases, so you don't." vis={
            <ul className="relative flex w-full max-w-[340px] flex-col pl-[22px] before:absolute before:bottom-2 before:left-[5px] before:top-2 before:w-px before:bg-cream/15">
              {[['Sent to Aman', '2:00', 1], ['Reminder', '4:00'], ['Reminder', '6:00'], ['Escalated to Rahul', '8:00', 1]].map(([t, at, hot]) => (
                <li key={t + at} className={`relative flex justify-between gap-3 py-2.5 text-[15px] ${hot ? 'text-cream' : 'text-cream/65'}`}>
                  <i className={`absolute -left-[21px] top-[17px] size-[9px] rounded-full border-[1.5px] ${hot ? 'border-coral bg-coral' : 'border-cream/40 bg-bg2'}`} />
                  {t}<time className="tabular-nums text-cream/40">{at}</time>
                </li>
              ))}
            </ul>
          }>
            <p>Say when to check: “2 ghante me check karna”, “aadhe ghante me”, “kal puchna”. No answer by then, and Nemo reminds the owner, in Nemo and in the thread.</p>
            <p>Add “nahi kare to Rahul ko batana” and after two reminders, Rahul hears about it. Any answer from the owner stops the chase.</p>
          </Row>
          <Row flip kicker="Answers" title="Owners answer in one tap." vis={<Incoming from="Riya" channel="devops" text="Staging deploy kar do." />}>
            <p>If the owner runs Nemo, the handoff arrives as a card on their Mac and is read aloud. <b>Accept</b>, <b>Busy</b> or <b>Done</b>, by button or by voice: “haan, 5 baje tak”, “baad me”, “ho gaya”.</p>
            <p>You hear back the moment they answer.</p>
          </Row>
        </div>
      </section>

      <Block kicker="And the details" title="Small things that add up." className={BAND}>
        <div className="mt-12 grid gap-5 sm:grid-cols-2 lg:grid-cols-3">
          {MORE.map(([t, p], i) => <Card key={t} title={t} delay={(i % 3) * 70} className="!bg-bg">{p}</Card>)}
        </div>
      </Block>

      <CTA />
    </Page>
  )
}
