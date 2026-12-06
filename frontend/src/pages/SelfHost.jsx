import { Page } from '../components/Chrome.jsx'
import { BAND, Block, Code, GITHUB, PageHero, Pre, Table } from '../components/ui.jsx'

const ENV = [
  ['NEMO_RELAY_ADDR', 'Listen address, e.g. 0.0.0.0:7443'],
  ['NEMO_TLS_CERT, NEMO_TLS_KEY', 'PEM files. Required unless the address is loopback'],
  ['NEMO_PUBLIC_URL', 'Public https base; sign-in redirects come back to <this>/oauth/<provider>/callback'],
  ['SLACK_CLIENT_ID, SLACK_CLIENT_SECRET', 'Slack app'],
  ['MS_CLIENT_ID, MS_CLIENT_SECRET', 'Microsoft Entra ID app registration (multitenant) for Teams'],
  ['GOOGLE_CLIENT_ID, GOOGLE_CLIENT_SECRET', 'Google Cloud OAuth client (Web application) for Google Chat'],
  ['DISCORD_CLIENT_ID, DISCORD_CLIENT_SECRET, DISCORD_BOT_TOKEN', 'Discord application with a bot'],
  ['R2_ACCOUNT_ID, R2_BUCKET, R2_ACCESS_KEY_ID, R2_SECRET_ACCESS_KEY', 'Cloudflare R2 bucket for records'],
]

const PROVIDERS = [
  ['Slack', <>User token scopes <Code>chat:write</Code> <Code>users:read</Code> <Code>users:read.email</Code> <Code>channels:read</Code> <Code>groups:read</Code>; redirect <Code>…/oauth/slack/callback</Code>; turn on Manage Distribution.</>],
  ['Microsoft Teams', <>An Entra ID app for any organisation's accounts, a client secret, redirect <Code>…/oauth/teams/callback</Code>, delegated Graph permissions <Code>User.Read</Code> <Code>User.ReadBasic.All</Code> <Code>Team.ReadBasic.All</Code> <Code>Channel.ReadBasic.All</Code> <Code>ChannelMessage.Send</Code> <Code>TeamMember.Read.All</Code> <Code>offline_access</Code>. <Code>TeamMember.Read.All</Code> needs admin consent per tenant.</>],
  ['Google Chat', <>A Google Cloud project with the Chat API (configured as a Chat app) and People API, a Web application OAuth client, redirect <Code>…/oauth/gchat/callback</Code>. Users must be on Google Workspace.</>],
  ['Discord', <>An application with a bot, redirect <Code>…/oauth/discord/callback</Code>, and the Server Members Intent on. Discord only lets bots post, so messages appear as “<b>Name</b>: message”.</>],
]

export default function SelfHost() {
  return (
    <Page>
      <PageHero kicker="Run your own relay" title={<>Your relay,<br />your storage.</>}>
        The relay is one small Rust binary. Run it on your own server and point your team’s Macs at it; records then live in your own R2 bucket.
      </PageHero>

      <Block kicker="Start" title="Three commands." className="!pt-0">
        <Pre>{`git clone ${GITHUB}
cp relay/.env.example relay/.env        # fill in every value
cargo run -p nemo-relay --release`}</Pre>
        <p className="mt-4 max-w-[760px] text-[15.5px] text-cream/65">Then set <Code>NEMO_RELAY_URL</Code> in each Mac’s <Code>desktop/.env</Code> to your relay’s address.</p>
      </Block>

      <Block kicker="Configuration" title="Environment." className={BAND} lead="Each chat provider is on when all of its values are set and off when all are empty; at least one is required. The relay refuses to start if a required value is missing or a provider is half set.">
        <Table head={['Variable', 'Purpose']} rows={ENV} min={640} />
      </Block>

      <Block kicker="Providers" title="Set up each chat app once." lead={<>Every redirect URL has the form <Code>{'<NEMO_PUBLIC_URL>/oauth/<provider>/callback'}</Code>.</>}>
        <div className="mt-10 flex flex-col">
          {PROVIDERS.map(([n, d]) => (
            <div key={n} className="grid gap-2 border-t border-cream/10 py-6 sm:grid-cols-[200px_1fr] sm:gap-8">
              <b className="text-[18px] font-semibold">{n}</b>
              <p className="text-[15px] leading-[1.9] text-cream/65">{d}</p>
            </div>
          ))}
        </div>
      </Block>

      <Block kicker="Storage" title="Retention." className={BAND}>
        <div className="mt-8 max-w-[760px] text-[16px] text-cream/65 [&_p+p]:mt-3">
          <p>Handoff records and messages waiting for an offline laptop are written to R2 and deleted 30 days after creation. The relay sweeps hourly.</p>
          <p>Add a 30-day lifecycle rule on the bucket as a second guard. Account tokens are never stored on the relay or in R2.</p>
        </div>
      </Block>
    </Page>
  )
}
