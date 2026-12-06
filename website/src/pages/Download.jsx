import { Footer, Nav } from '../components/Chrome.jsx'
import { AppleLogo, Button, GITHUB, Lead, Wrap } from '../components/ui.jsx'

const CARD = 'rounded-[28px] border border-cream/10 bg-bg2 p-[34px]'

/** Says what the visitor's machine is, so a Windows visitor isn't sent to a Mac build. */
function platformNote() {
  const ua = navigator.userAgent
  if (/iPhone|iPad/.test(ua)) return 'Open this page on your Mac to download Nemo.'
  if (/Macintosh|Mac OS X/.test(ua)) return 'You are on a Mac. This is the build for you.'
  if (/Windows/.test(ua)) return "You're on Windows. Nemo is Mac-only for now; Windows is on the roadmap."
  if (/Linux|Android/.test(ua)) return "You're on Linux or Android. Nemo is Mac-only for now."
  return ''
}

const STEPS = [
  'Open Nemo. The settings window opens; close it any time and Nemo keeps running in the background.',
  'Pick a voice model and an AI model. Nemo recommends the right pair for your RAM and downloads them.',
  'Connect Slack, Microsoft Teams, Google Chat or Discord. Sign-in opens in your browser and is saved to your Keychain.',
  'Optionally connect Jira, Linear or Plane with an API key.',
  <>Hold <b className="text-cream">⌥ Space</b> anywhere and say who should do what.</>,
]

const MODELS = [
  ['8 GB RAM', 'Whisper Large v3 Turbo', 'Qwen3 4B', 'about 3.1 GB'],
  ['16 GB RAM or more', 'Whisper Large v3 Turbo', 'Qwen3 8B', 'about 5.6 GB'],
  ['Low on disk', 'Whisper Small', 'Qwen3 1.7B', 'about 2 GB'],
]

export default function Download() {
  const note = platformNote()
  return (
    <>
      <Nav cta="none" />
      <main className="pb-[120px] pt-[90px]">
        <Wrap>
          <span className="mb-7 inline-flex h-8 items-center gap-2 rounded-full border border-cream/15 px-3.5 text-[13px] text-cream/65">
            <i className="size-1.5 rounded-full bg-coral shadow-[0_0_0_4px_rgba(255,107,61,.18)]" />Beta
          </span>
          <h1 className="font-serif text-[clamp(48px,7vw,92px)] leading-none tracking-[-.02em]">Download Nemo.</h1>
          <Lead>Free during beta. Your voice never leaves your Mac.</Lead>
          {note && <Lead className="!mt-3 text-coral2">{note}</Lead>}

          <div className="mt-14 grid gap-6 lg:grid-cols-[1.2fr_1fr]">
            <div className={CARD}>
              <h3 className="text-[22px] font-semibold">Nemo for Mac</h3>
              <p className="mt-2 text-[15.5px] text-cream/65">macOS on Apple Silicon (M1 or newer).</p>
              <div className="mt-6 flex flex-wrap gap-3">
                {['Apple Silicon', 'About 3 GB for models', '8 GB RAM minimum'].map(t => (
                  <span key={t} className="flex h-[34px] items-center rounded-full border border-cream/15 px-3.5 text-[13.5px] text-cream/65">{t}</span>
                ))}
              </div>
              <Button href={`${GITHUB}/releases/latest`} className="mt-[26px]"><AppleLogo />Download for Mac</Button>
              <p className="mt-3.5 text-[13.5px] text-cream/40">Builds are published on GitHub Releases.</p>
            </div>
            <div className={CARD}>
              <h3 className="text-[22px] font-semibold">Windows and Linux</h3>
              <p className="mt-2 text-[15.5px] text-cream/65">Not yet. They're on the roadmap, after the Mac app.</p>
              <Button href={GITHUB} variant="ghost" className="mt-[26px]">Watch the repo for news</Button>
            </div>
          </div>

          <div className="mt-6 grid gap-6 lg:grid-cols-[1.2fr_1fr]">
            <div className={CARD}>
              <h3 className="text-[22px] font-semibold">Get started in two minutes</h3>
              <ol className="ml-5 mt-3.5 flex list-decimal flex-col gap-2 text-[15.5px] text-cream/65">
                {STEPS.map((s, i) => <li key={i}>{s}</li>)}
              </ol>
            </div>
            <div className={CARD}>
              <h3 className="text-[22px] font-semibold">Build from source</h3>
              <p className="mt-2 text-[15.5px] text-cream/65">Nemo is open source. You need Rust and Homebrew.</p>
              <pre className="mt-4 overflow-auto rounded-[14px] border border-cream/10 bg-[#0a0a0a] px-5 py-[18px] font-mono text-[13.5px] leading-relaxed">{`brew install llama.cpp protobuf
git clone ${GITHUB}
cd Nemo/desktop
cp .env.example .env   # set the relay URL
cargo run --release`}</pre>
              <p className="mt-3.5 text-[13.5px] text-cream/40">Running your own relay? See <a href={`${GITHUB}#readme`} className="text-coral2">the README</a>.</p>
            </div>
          </div>

          <h2 className="mt-[100px] font-serif text-[clamp(34px,4vw,52px)] leading-none">Which models should I pick?</h2>
          <div className="overflow-x-auto">
            <table className="mt-7 w-full min-w-[560px] border-collapse text-[15px]">
              <thead><tr>{['Your Mac', 'Voice model', 'AI model', 'Download'].map(h => (
                <th key={h} className="border-b border-cream/10 px-3.5 py-4 text-left text-[12.5px] font-semibold uppercase tracking-[.1em] text-cream/40">{h}</th>
              ))}</tr></thead>
              <tbody>{MODELS.map(row => (
                <tr key={row[0]}>{row.map((c, i) => <td key={i} className={`border-b border-cream/10 px-3.5 py-4 ${i === 0 ? 'font-medium text-cream' : 'text-cream/65'}`}>{c}</td>)}</tr>
              ))}</tbody>
            </table>
          </div>
        </Wrap>
      </main>
      <Footer />
    </>
  )
}
