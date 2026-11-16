import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'

import { App } from './App'
import '@heartgallery/ui/style.css'
import './i18n'
import './index.css'

const root = document.getElementById('root')
if (!root) {
  throw new Error('Missing #root')
}

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
