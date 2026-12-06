import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import '../index.css'
import Download from '../pages/Download.jsx'

createRoot(document.getElementById('root')).render(<StrictMode><Download /></StrictMode>)
