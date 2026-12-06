// Site building blocks: layout, type, buttons, reveal-on-scroll.
import { useEffect, useRef, useState } from 'react'

export const GITHUB = 'https://github.com/Naimishomar/Nemo'

export function Wrap({ className = '', children, ...rest }) {
  return <div className={`mx-auto max-w-[1180px] px-[18px] sm:px-7 ${className}`} {...rest}>{children}</div>
}

export function Kicker({ children }) {
  return <div className="mb-[18px] text-[13px] font-semibold uppercase tracking-[.12em] text-coral2">{children}</div>
}

export function H2({ className = '', children }) {
  return <h2 className={`font-serif text-[clamp(40px,5.4vw,72px)] leading-none tracking-[-.02em] ${className}`}>{children}</h2>
}

export function Lead({ className = '', children, ...rest }) {
  return <p className={`mt-[22px] max-w-[600px] text-[clamp(17px,1.5vw,19px)] text-cream/65 ${className}`} {...rest}>{children}</p>
}

export function Accent({ children }) {
  return <em className="italic text-coral2">{children}</em>
}

const BTN = {
  primary: 'bg-cream text-oncream hover:shadow-[0_8px_30px_-8px_color-mix(in_oklab,var(--color-cream)_45%,transparent)]',
  ghost: 'border border-cream/15 text-cream hover:bg-cream/5',
}

export function Button({ href, variant = 'primary', small, className = '', children }) {
  return (
    <a href={href} className={`inline-flex items-center justify-center gap-[9px] whitespace-nowrap rounded-full font-semibold transition duration-200 ease-out-soft hover:-translate-y-px
      ${small ? 'h-[38px] px-4 text-sm' : 'h-11 px-[22px] text-[15px]'} ${BTN[variant]} ${className}`}>{children}</a>
  )
}

export function AppleLogo({ className = 'size-[17px]' }) {
  return (
    <svg className={className} viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
      <path d="M16.4 12.6c0-2.6 2.1-3.8 2.2-3.9-1.2-1.8-3.1-2-3.7-2-1.6-.2-3.1.9-3.9.9-.8 0-2-.9-3.4-.9-1.7 0-3.3 1-4.2 2.6-1.8 3.1-.5 7.8 1.3 10.3.9 1.2 1.9 2.6 3.2 2.6 1.3-.1 1.8-.8 3.3-.8s2 .8 3.4.8c1.4 0 2.3-1.3 3.1-2.5 1-1.4 1.4-2.8 1.4-2.9-.1 0-2.7-1-2.7-4.2zM13.9 4.9c.7-.9 1.2-2 1-3.2-1 0-2.3.7-3 1.6-.7.8-1.2 2-1.1 3.1 1.2.1 2.3-.6 3.1-1.5z" />
    </svg>
  )
}

/** Fades and rises into place the first time it scrolls into view. */
export function Reveal({ as: Tag = 'div', delay = 0, className = '', children, ...rest }) {
  const ref = useRef(null)
  const [shown, setShown] = useState(false)
  useEffect(() => {
    // already on screen at mount: show now rather than wait for the observer's first callback
    if (ref.current.getBoundingClientRect().top < innerHeight * .92) { setShown(true); return }
    const io = new IntersectionObserver(([e]) => { if (e.isIntersecting) { setShown(true); io.disconnect() } }, { rootMargin: '0px 0px -8% 0px' })
    io.observe(ref.current)
    return () => io.disconnect()
  }, [])
  return (
    <Tag ref={ref} style={{ transitionDelay: `${delay}ms` }}
      className={`transition duration-[850ms] ease-out-soft ${shown ? 'translate-y-0 opacity-100' : 'translate-y-6 opacity-0'} ${className}`} {...rest}>
      {children}
    </Tag>
  )
}

/** Top of every inner page: kicker, serif title, lead. */
export function PageHero({ kicker, title, children }) {
  return (
    <section className="relative overflow-hidden pb-14 pt-[70px] sm:pt-[96px]">
      <div className="pointer-events-none absolute -top-48 left-1/2 h-[560px] w-[1000px] -translate-x-1/2 bg-[radial-gradient(closest-side,rgba(255,107,61,.11),transparent_70%)]" />
      <Wrap className="relative">
        <Kicker>{kicker}</Kicker>
        <h1 className="max-w-[900px] font-serif text-[clamp(48px,7vw,96px)] leading-[.98] tracking-[-.02em]">{title}</h1>
        {children && <Lead className="max-w-[680px]">{children}</Lead>}
      </Wrap>
    </section>
  )
}

/** A titled block on an inner page. */
export function Block({ id, kicker, title, lead, className = '', children }) {
  return (
    <section id={id} className={`scroll-mt-24 py-[70px] sm:py-[96px] ${className}`}>
      <Wrap>
        <Reveal className="max-w-[760px]">
          {kicker && <Kicker>{kicker}</Kicker>}
          <h2 className="font-serif text-[clamp(36px,4.6vw,60px)] leading-none tracking-[-.02em]">{title}</h2>
          {lead && <Lead>{lead}</Lead>}
        </Reveal>
        {children}
      </Wrap>
    </section>
  )
}

export const CARD = 'rounded-[28px] border border-cream/10 bg-bg2'
export const BAND = 'border-y border-cream/10 bg-bg2'

export function Card({ title, children, className = '', delay = 0 }) {
  return (
    <Reveal delay={delay} className={`${CARD} p-7 ${className}`}>
      {title && <h3 className="text-[19px] font-semibold tracking-[-.01em]">{title}</h3>}
      <div className="mt-2 text-[15px] text-cream/65 [&_b]:font-semibold [&_b]:text-cream">{children}</div>
    </Reveal>
  )
}

export function Code({ children }) {
  return <code className="rounded-[5px] bg-bg3 px-1.5 py-px font-mono text-[.88em]">{children}</code>
}

export function Pre({ children }) {
  return <pre className="mt-5 overflow-auto rounded-[14px] border border-cream/10 bg-code px-5 py-[18px] font-mono text-[13.5px] leading-relaxed">{children}</pre>
}

/** Rows of [label, ...cells]; the first column reads as the key. */
export function Table({ head, rows, min = 560 }) {
  return (
    <div className="mt-8 overflow-x-auto">
      <table className="w-full border-collapse text-[15px]" style={{ minWidth: min }}>
        <thead><tr>{head.map(h => <th key={h} className="border-b border-cream/10 px-3.5 py-4 text-left text-[12.5px] font-semibold uppercase tracking-[.1em] text-cream/40">{h}</th>)}</tr></thead>
        <tbody>{rows.map(r => (
          <tr key={r[0]}>{r.map((c, i) => <td key={i} className={`border-b border-cream/10 px-3.5 py-4 align-top ${i === 0 ? 'font-medium text-cream' : 'text-cream/65'}`}>{c}</td>)}</tr>
        ))}</tbody>
      </table>
    </div>
  )
}

/** Closing call to action shared by inner pages. */
export function CTA({ title = 'Try it on your next handoff.', children = 'Free during beta, on any Apple Silicon Mac.', more = ['Read the voice guide', '/guide.html'] }) {
  return (
    <section className="relative overflow-hidden border-t border-cream/10 py-[110px] text-center">
      <div className="pointer-events-none absolute -bottom-[320px] left-1/2 h-[640px] w-[1100px] -translate-x-1/2 bg-[radial-gradient(closest-side,rgba(255,107,61,.14),transparent_70%)]" />
      <Wrap className="relative">
        <h2 className="font-serif text-[clamp(40px,5.4vw,72px)] leading-none tracking-[-.02em]">{title}</h2>
        <Lead className="mx-auto">{children}</Lead>
        <div className="mt-8 flex flex-wrap justify-center gap-3">
          <Button href="/download.html"><AppleLogo />Download for Mac</Button>
          <Button href={more[1]} variant="ghost">{more[0]}</Button>
        </div>
      </Wrap>
    </section>
  )
}
