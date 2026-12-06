import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import './index.css'

// Every page's HTML names its component in data-page; only that page's code is loaded.
const pages = import.meta.glob('./pages/*.jsx')
const root = document.getElementById('root')
pages[`./pages/${root.dataset.page}.jsx`]().then(({ default: Page }) =>
  createRoot(root).render(<StrictMode><Page /></StrictMode>))
