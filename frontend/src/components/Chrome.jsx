// Page chrome shared by every page: announcement bar, sticky nav with theme toggle, footer.
import { useEffect, useState } from 'react'
import { Button, GITHUB, Wrap } from './ui.jsx'

export function Brand() {
  return (
    <a href="/" className="flex items-center gap-2.5 text-lg font-semibold tracking-[-.01em]">
      <img src="/nemo-icon.svg" alt="" className="size-[30px] rounded-lg" />nemo
    </a>
  )
}

/** The logo lockup drawn inline, so the stripe and letters follow the theme's text colour. */
function Wordmark({ className }) {
  const bars = [[130, 202, 116], [184, 154, 212], [238, 132, 256], [292, 146, 228], [346, 174, 172], [400, 210, 100], [454, 180, 160]]
  return (
    <svg viewBox="100 110 1300 300" className={className} role="img" aria-label="nemo">
      {bars.map(([x, y, h], i) => <rect key={x} x={x} y={y} width="36" height={h} rx="18" fill={i === 1 ? 'currentColor' : '#FF6B3D'} />)}
      <circle cx="202" cy="198" r="8.5" fill="var(--color-bg)" />
      <path d="M600 198 V322 M600 260 A62 62 0 0 1 724 260 V322 M788 260 H912 A62 62 0 1 0 896.1 301.5 M976 198 V322 M976 248.84 A50.84 50.84 0 0 1 1077.68 248.84 V322 M1077.68 248.84 A50.84 50.84 0 0 1 1179.36 248.84 V322 M1243.36 260 A62 62 0 1 0 1367.36 260 A62 62 0 1 0 1243.36 260"
        fill="none" stroke="currentColor" strokeWidth="30" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  )
}

export function Announce() {
  return (
    <div className="flex h-10 items-center justify-center gap-2.5 border-b border-cream/10 bg-bg2 text-[12.5px] text-cream/65 sm:text-[13.5px]">
      <b className="font-semibold text-cream">New</b>
      <span className="max-sm:hidden">Microsoft Teams, Google Chat and Discord are here.</span>
      <a href="/integrations" className="font-medium text-coral2">See integrations →</a>
    </div>
  )
}

const LINKS = [['Features', '/features'], ['How it works', '/how-it-works'], ['Integrations', '/integrations'], ['Voice guide', '/guide'], ['Use cases', '/use-cases']]

const SUN = <><circle cx="12" cy="12" r="4" /><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4" /></>
const MOON = <path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z" />

/** Dark (matte black) is the default; the choice is kept in localStorage and applied before paint by each page's head script. */
function ThemeToggle() {
  const [theme, setTheme] = useState(() => document.documentElement.dataset.theme || 'dark')
  const flip = () => {
    const next = theme === 'dark' ? 'light' : 'dark'
    document.documentElement.dataset.theme = next
    try { localStorage.setItem('theme', next) } catch { /* private mode: still switches for this page */ }
    setTheme(next)
  }
  return (
    <button type="button" onClick={flip} aria-label={`Switch to ${theme === 'dark' ? 'light' : 'dark'} theme`} title={`${theme === 'dark' ? 'Light' : 'Dark'} theme`}
      className="grid size-[38px] cursor-pointer place-items-center rounded-full border border-cream/15 text-cream/80 transition-colors hover:bg-cream/5 hover:text-cream">
      <svg className="size-[17px]" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">{theme === 'dark' ? SUN : MOON}</svg>
    </button>
  )
}

export function Nav() {
  const [stuck, setStuck] = useState(false)
  const [open, setOpen] = useState(false)
  useEffect(() => {
    const on = () => setStuck(scrollY > 8)
    addEventListener('scroll', on, { passive: true }); on()
    return () => removeEventListener('scroll', on)
  }, [])
  const here = location.pathname
  return (
    <header className="sticky top-0 z-50 px-3 pt-3 sm:px-5 sm:pt-4">
      {/* a floating bar, centred, that lifts off the page once you scroll */}
      <nav className={`mx-auto max-w-[1080px] rounded-[20px] border bg-bg/80 backdrop-blur-xl transition-[box-shadow,border-color] duration-300 ${stuck || open ? 'border-cream/15 shadow-[var(--nav-sh)]' : 'border-cream/10'}`}>
        <div className="flex h-[60px] items-center gap-4 pl-4 pr-2.5 sm:pl-5">
          <Brand />
          <ul className="mx-auto flex items-center gap-1 rounded-full bg-cream/[.05] p-1 text-[14px] text-cream/65 max-lg:hidden">
            {LINKS.map(([t, h]) => (
              <li key={t}><a href={h} className={`block rounded-full px-3.5 py-1.5 transition-colors hover:text-cream ${here === h ? 'bg-white text-[#151515] shadow-[var(--pop)] in-data-[theme=light]:bg-[#151515] in-data-[theme=light]:text-white' : ''}`}>{t}</a></li>
            ))}
          </ul>
          <div className="ml-auto flex items-center gap-2 lg:ml-0">
            <ThemeToggle />
            <Button href={GITHUB} variant="ghost" small className="max-md:hidden">GitHub</Button>
            <Button href="/download" small className="max-sm:hidden">Download</Button>
            <button type="button" onClick={() => setOpen(o => !o)} aria-expanded={open} aria-label="Menu"
              className="grid size-[38px] cursor-pointer place-items-center rounded-full border border-cream/15 lg:hidden">
              <svg className="size-[17px]" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round">{open ? <path d="M6 6l12 12M18 6L6 18" /> : <path d="M4 7h16M4 12h16M4 17h16" />}</svg>
            </button>
          </div>
        </div>
        {open && (
          <ul className="flex flex-col border-t border-cream/10 px-4 py-3 text-[17px] lg:hidden">
            {[...LINKS, ['Download', '/download'], ['GitHub', GITHUB]].map(([t, h]) => (
              <li key={t}><a href={h} onClick={() => setOpen(false)} className={`block rounded-xl px-2 py-2.5 hover:bg-cream/5 ${here === h ? 'text-cream' : 'text-cream/75'}`}>{t}</a></li>
            ))}
          </ul>
        )}
      </nav>
    </header>
  )
}

const COLS = [
  ['Product', [['Features', '/features'], ['How it works', '/how-it-works'], ['Integrations', '/integrations'], ['Download', '/download'], ['Changelog', '/changelog'], ['Roadmap', '/roadmap']]],
  ['Learn', [['Voice guide', '/guide'], ['Use cases', '/use-cases'], ['Run your own relay', '/self-host'], ['FAQ', '/#faq'], ['Architecture', `${GITHUB}/blob/main/docs/HLD.md`]]],
  ['Trust', [['Privacy', '/privacy'], ['What we store', '/privacy#stored'], ['Source code', GITHUB], ['Report an issue', `${GITHUB}/issues`]]],
]

export function Footer() {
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
        <Wordmark className="mt-20 w-full text-cream" />
        <div className="mt-7 flex flex-wrap justify-between gap-5 text-[13.5px] text-cream/40">
          <span>© {new Date().getFullYear()} Nemo</span><span>Made for teams who'd rather say it.</span>
        </div>
      </Wrap>
    </footer>
  )
}

/** Announcement (home only), nav, the page, footer. */
export function Page({ announce, children }) {
  return (
    <>
      {announce && <Announce />}
      <Nav />
      <main>{children}</main>
      <Footer />
    </>
  )
}
