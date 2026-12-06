// Small copies of the desktop app's own surfaces (same geometry and tokens as desktop/src/ui.rs).

const HEIGHTS = ['h-[5px]', 'h-3', 'h-[18px]', 'h-2.5', 'h-4', 'h-[7px]', 'h-[13px]']
const DELAYS = ['0s', '-.2s', '-.45s', '-.3s', '-.6s', '-.15s', '-.5s']

export function Wave({ className = 'bg-white' }) {
  return (
    <span className="flex h-5 flex-none items-center gap-[2.5px]">
      {HEIGHTS.map((h, i) => <i key={i} className={`w-[3px] rounded-[1.5px] animate-wave ${h} ${className}`} style={{ animationDelay: DELAYS[i] }} />)}
    </span>
  )
}

export function Pill({ ask, children }) {
  return (
    <span className={`inline-flex h-11 max-w-full items-center gap-3 whitespace-nowrap rounded-[22px] bg-pill pl-3.5 pr-[18px] text-sm font-medium
      ${ask ? 'text-coral shadow-[inset_0_0_0_1.5px_var(--color-coral),0_14px_40px_rgba(0,0,0,.6)]' : 'text-white shadow-[0_0_0_1px_rgba(255,255,255,.08),0_14px_40px_rgba(0,0,0,.6)]'}`}>
      <Wave className={ask ? 'bg-coral' : 'bg-white'} />
      <span className="overflow-hidden text-ellipsis">{children}</span>
    </span>
  )
}

const SURFACE = 'bg-white text-ink text-left shadow-[0_0_0_1px_rgba(20,22,28,.08),0_24px_60px_rgba(0,0,0,.55)]'

/** The "kaun sa?" card: numbered options, the picked one lit. */
export function Options({ items, pick = -1, className = '' }) {
  return (
    <div className={`flex w-full max-w-[340px] flex-col gap-0.5 rounded-[14px] p-1.5 ${SURFACE} ${className}`}>
      {items.map(([name, note], i) => (
        <div key={name} className={`flex h-9 items-center gap-2.5 rounded-[9px] px-2.5 text-[13.5px] font-medium transition-colors duration-300 ${i === pick ? 'bg-accent-soft' : ''}`}>
          <b className={`grid size-5 flex-none place-items-center rounded-md text-[11px] font-semibold transition-colors duration-300 ${i === pick ? 'bg-coral text-white' : 'bg-soft text-ink2'}`}>{i + 1}</b>
          {name}{note && <small className="font-normal text-ink3">· {note}</small>}
        </div>
      ))}
    </div>
  )
}

export function Chip({ tone = 'plain', children }) {
  const t = { plain: 'bg-soft text-ink', tag: 'bg-accent-soft text-accent-ink', ok: 'bg-[#e8f6ef] text-ok' }[tone]
  return <span className={`inline-flex h-6 items-center rounded-xl px-2.5 text-xs font-medium ${t}`}>{children}</span>
}

/** The preview card shown before sending. */
export function Preview({ channel, tag, meta = [], message, className = '' }) {
  return (
    <div className={`flex w-full max-w-[400px] flex-col gap-3 rounded-[14px] px-[18px] pb-3.5 pt-4 ${SURFACE} ${className}`}>
      <div className="flex flex-wrap items-center gap-2 text-xs text-ink2">To <Chip>#{channel}</Chip>{tag && <Chip tone="tag">@{tag}</Chip>}</div>
      {meta.length > 0 && (
        <div className="flex gap-3.5 text-xs font-medium text-ink2">
          {meta.map(([icon, text]) => <span key={text}><span className="mr-[5px] text-accent-ink">{icon}</span>{text}</span>)}
        </div>
      )}
      <div className="text-base leading-snug">{message}</div>
    </div>
  )
}

/** What the owner sees: read aloud, answered in one tap. */
export function Incoming({ label, from, channel, text }) {
  return (
    <div className={`flex w-full max-w-[360px] flex-col gap-1 rounded-2xl p-3.5 ${SURFACE}`}>
      <div className="flex items-center gap-[7px] text-[11px] text-ink3"><img src="/nemo-icon.svg" alt="" className="size-4 rounded-[5px]" />Nemo{label && ` · ${label}`}</div>
      <b className="text-[13px] text-ink">{from} · #{channel}</b>
      <p className="m-0 text-[13px] text-ink">{text}</p>
      <div className="flex gap-1.5 pt-2">
        {['Accept', 'Busy', 'Done'].map((a, i) => (
          <span key={a} className={`flex h-7 items-center rounded-lg px-3 text-xs font-semibold ${i === 0 ? 'bg-ink text-white' : 'bg-soft text-ink'}`}>{a}</span>
        ))}
      </div>
    </div>
  )
}
