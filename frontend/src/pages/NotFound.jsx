import { Page } from '../components/Chrome.jsx'
import { Button, PageHero, Wrap } from '../components/ui.jsx'

export default function NotFound() {
  return (
    <Page>
      <PageHero kicker="404" title="Nothing here.">That page doesn’t exist, or it moved.</PageHero>
      <Wrap className="pb-32"><Button href="/">Back to home</Button></Wrap>
    </Page>
  )
}
