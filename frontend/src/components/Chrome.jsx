// Page chrome shared by every page: announcement bar, sticky nav, footer.
import { useEffect, useState } from 'react'
import { Button, GITHUB, Wrap } from './ui.jsx'

export function Brand() {
  return (
    <a href="/" className="flex items-center gap-2.5 text-lg font-semibold tracking-[-.01em]">
      <img src="/nemo-icon.svg" alt="" className="size-[30px] rounded-lg" />nemo
    </a>
  )
}

export function Announce() {
  return (
    <div className="flex h-10 items-center justify-center gap-2.5 border-b border-cream/10 bg-bg2 text-[12.5px] text-cream/65 sm:text-[13.5px]">
      <b className="font-semibold text-cream">New</b>
      <span className="max-sm:hidden">Microsoft Teams, Google Chat and Discord are here.</span>
      <a href="/#works" className="font-medium text-coral2">See integrations →</a>
    </div>
  )
}

const LINKS = [['How it works', '/#how'], ['Smart routing', '/#asks'], ['Features', '/#features'], ['Privacy', '/#privacy'], ['FAQ', '/#faq']]

export function Nav({ cta = 'download' }) {
  const [stuck, setStuck] = useState(false)
  useEffect(() => {
    const on = () => setStuck(scrollY > 8)
    addEventListener('scroll', on, { passive: true }); on()
    return () => removeEventListener('scroll', on)
  }, [])
  return (
    <header className={`sticky top-0 z-50 border-b transition-colors duration-300 ${stuck ? 'border-cream/10 bg-bg/80 backdrop-blur-lg' : 'border-transparent'}`}>
      <Wrap className="flex h-[68px] items-center gap-9">
        <Brand />
        <ul className="flex gap-7 text-[14.5px] text-cream/65 max-lg:hidden">
          {LINKS.map(([t, h]) => <li key={t}><a href={h} className="hover:text-cream">{t}</a></li>)}
        </ul>
        <div className="ml-auto flex items-center gap-2.5">
          <Button href={GITHUB} variant="ghost" small className="max-sm:hidden">GitHub</Button>
          {cta === 'download' && <Button href="/download.html" small>Download</Button>}
        </div>
      </Wrap>
    </header>
  )
}

const COLS = [
  ['Product', [['Download', '/download.html'], ['How it works', '/#how'], ['Features', '/#features'], ['Integrations', '/#works']]],
  ['Resources', [['GitHub', GITHUB], ['Architecture', `${GITHUB}/blob/main/docs/HLD.md`], ['Releases', `${GITHUB}/releases`], ['FAQ', '/#faq']]],
  ['Trust', [['Privacy', '/privacy.html'], ['What we store', '/privacy.html#stored'], ['Report an issue', `${GITHUB}/issues`]]],
]

export function Footer({ wordmark }) {
  return (
    <footer className="border-t border-cream/10 pb-10 pt-[72px]">
      <Wrap>
        <div className="grid gap-10 sm:grid-cols-2 lg:grid-cols-[1.6fr_1fr_1fr_1fr]">
          <div><Brand /><p className="mt-4 max-w-[300px] text-[15px] text-cream/65">Voice-first handoffs for teams. Say it once; it lands, and it gets done.</p></div>
          {COLS.map(([h, links]) => (
            <div key={h}>
              <h4 className="mb-4 text-[13px] font-semibold uppercase tracking-[.1em] text-cream/40">{h}</h4>
              <ul className="flex flex-col gap-2.5 text-[15px] text-cream/65">
                {links.map(([t, href]) => <li key={t}><a href={href} className="hover:text-cream">{t}</a></li>)}
              </ul>
            </div>
          ))}
        </div>
        {wordmark && <img src="/nemo-logo.svg" alt="nemo" className="mt-20 w-full opacity-90" />}
        <div className={`flex flex-wrap justify-between gap-5 text-[13.5px] text-cream/40 ${wordmark ? 'mt-7' : 'mt-14'}`}>
          <span>© {new Date().getFullYear()} Nemo</span><span>Made for teams who'd rather say it.</span>
        </div>
      </Wrap>
    </footer>
  )
}
