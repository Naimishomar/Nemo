import { Page } from '../components/Chrome.jsx'
import { BAND, Block, CTA, PageHero, Reveal, Table } from '../components/ui.jsx'
import { BrandMark } from '../components/Brands.jsx'

const CHAT = [
  { name: 'Slack', how: 'Posts from your own account', notes: ['Channels, private groups and DMs', 'Tag a person, or @channel for everyone', 'Reminders arrive in the same thread'] },
  { name: 'Microsoft Teams', how: 'Posts from your own account', notes: ['Team channels', 'Tag a person, or the whole channel', 'Your admin approves member access once per organisation'] },
  { name: 'Google Chat', how: 'Posts from your own account', notes: ['Spaces', 'Tag a person, or all members', 'Needs a Google Workspace account'] },
  { name: 'Discord', how: "Posts from Nemo's bot, in your name", notes: ['Server channels', 'Tag a person, or @everyone', 'Connecting adds Nemo’s bot to the server you choose'] },
]

const TRACKERS = [
  ['Jira', 'Create, assign, comment', 'API token'],
  ['Linear', 'Create, assign, comment', 'API key'],
  ['Plane', 'Create, assign, comment', 'API key'],
].map(([n, ...rest]) => [<span key={n} className="flex items-center gap-2.5"><BrandMark name={n} className="size-5 flex-none" />{n}</span>, ...rest])

export default function Integrations() {
  return (
    <Page>
      <PageHero kicker="Integrations" title={<>Works where your<br />team already is.</>}>
        Four chat apps for the message, three trackers for the ticket. Connect any mix; Nemo uses whatever you've connected.
      </PageHero>

      <section className="pb-20">
        <div className="mx-auto grid max-w-[1180px] gap-5 px-[18px] sm:grid-cols-2 sm:px-7">
          {CHAT.map((c, i) => (
            <Reveal key={c.name} delay={(i % 2) * 70} className="flex flex-col rounded-[28px] border border-cream/10 bg-bg2 p-8">
              <div className="flex items-center justify-between gap-4">
                <h3 className="flex items-center gap-3 text-[26px] font-semibold tracking-[-.02em]"><BrandMark name={c.name} className="size-8 flex-none" />{c.name}</h3>
                <span className="rounded-full bg-[#1f9d63]/15 px-3 py-1 text-[12.5px] font-semibold text-[#3fbf80]">Available</span>
              </div>
              <p className="mt-1 text-[15px] text-cream/65">{c.how}</p>
              <ul className="mt-6 flex flex-col gap-2.5 text-[15px]">
                {c.notes.map(n => <li key={n} className="flex gap-3"><i className="mt-[9px] size-[5px] flex-none rounded-full bg-coral" />{n}</li>)}
              </ul>
            </Reveal>
          ))}
        </div>
      </section>

      <Block kicker="Trackers" title="Tickets in the tools you use." className={BAND} lead="Say “ticket bana do” to open one, or name an issue key to comment on it. Connect with an API key from the app; it's kept in your Keychain.">
        <Table head={['Tracker', 'What Nemo does', 'Connect with']} rows={TRACKERS} />
      </Block>

      <Block kicker="Good to know" title="The fine print.">
        <div className="mt-10 grid gap-x-12 gap-y-6 text-[15.5px] text-cream/65 sm:grid-cols-2">
          {[
            ['Direct messages', 'DMs work on Slack today. On Teams, Google Chat and Discord, Nemo posts in a channel.'],
            ['More than one app', 'With several chat apps connected, say “teams me” or “discord pe” to choose.'],
            ['Sign-in', 'Chat apps sign in through your browser. Tokens are stored in your Mac’s Keychain, never on the relay.'],
            ['Coming next', <>WhatsApp, and DMs on every platform. See the <a href="/roadmap" className="text-coral2">roadmap</a>.</>],
          ].map(([t, p]) => <div key={t} className="border-t border-cream/10 pt-5"><b className="block text-[17px] font-semibold text-cream">{t}</b><p className="mt-1.5">{p}</p></div>)}
        </div>
      </Block>

      <CTA />
    </Page>
  )
}
