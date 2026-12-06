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
  primary: 'bg-cream text-[#111] hover:shadow-[0_8px_30px_-8px_rgba(243,236,226,.4)]',
  ghost: 'border border-cream/15 text-cream hover:bg-white/5',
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
