// One page app: the path picks a page component; links to known paths change the page without a reload.
import { Suspense, lazy, useEffect, useLayoutEffect, useState } from 'react'

const pages = import.meta.glob('./pages/*.jsx')
const page = name => lazy(pages[`./pages/${name}.jsx`])

export const ROUTES = {
  '/': [page('Home'), 'Nemo · Say it once. It lands.'],
  '/features': [page('Features'), 'Features · Nemo'],
  '/how-it-works': [page('HowItWorks'), 'How it works · Nemo'],
  '/integrations': [page('Integrations'), 'Integrations · Nemo'],
  '/guide': [page('Guide'), 'Voice guide · Nemo'],
  '/use-cases': [page('UseCases'), 'Use cases · Nemo'],
  '/self-host': [page('SelfHost'), 'Run your own relay · Nemo'],
  '/changelog': [page('Changelog'), 'Changelog · Nemo'],
  '/roadmap': [page('Roadmap'), 'Roadmap · Nemo'],
  '/download': [page('Download'), 'Download Nemo for Mac'],
  '/privacy': [page('Privacy'), 'Privacy · Nemo'],
}
const NOT_FOUND = [page('NotFound'), 'Not found · Nemo']

const here = () => ({ path: location.pathname.replace(/\/+$/, '') || '/', hash: location.hash })

/** After a page renders: jump to its #anchor, or to the top. Smooth only within the same page. */
function Arrive({ hash, smooth }) {
  useLayoutEffect(() => {
    const behavior = smooth ? 'smooth' : 'instant'
    const el = hash && document.getElementById(decodeURIComponent(hash.slice(1)))
    if (el) el.scrollIntoView({ behavior })
    else scrollTo({ top: 0, behavior })
  }, [hash, smooth])
  return null
}

export default function App() {
  const [loc, setLoc] = useState(here)

  useEffect(() => {
    const onPop = () => setLoc(here())
    // plain <a href> everywhere; same-site links to a known page are handled here
    const onClick = e => {
      const a = e.target.closest('a[href]')
      if (!a || e.defaultPrevented || e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || a.target || a.origin !== location.origin) return
      const path = a.pathname.replace(/\/+$/, '') || '/'
      if (!(path in ROUTES)) return
      e.preventDefault()
      if (a.href !== location.href) history.pushState(null, '', a.href)
      setLoc(cur => ({ path, hash: a.hash, smooth: cur.path === path }))
    }
    addEventListener('popstate', onPop)
    document.addEventListener('click', onClick)
    return () => { removeEventListener('popstate', onPop); document.removeEventListener('click', onClick) }
  }, [])

  const [Page, title] = ROUTES[loc.path] || NOT_FOUND
  useEffect(() => { document.title = title }, [title])

  return (
    <Suspense fallback={<div className="min-h-screen" />}>
      <Page key={loc.path} />
      <Arrive key={loc.path + loc.hash} hash={loc.hash} smooth={loc.smooth} />
    </Suspense>
  )
}
