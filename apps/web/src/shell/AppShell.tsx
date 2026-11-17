import { TabBar } from '@heartgallery/ui'
import type { TabBarProps } from '@heartgallery/ui'
import { useEffect, useRef } from 'react'
import { useTranslation } from 'react-i18next'
import { Outlet, useLocation, useNavigate } from 'react-router-dom'

import { useSession } from '../session'
import { AppHeader } from './AppHeader'

function tabValue(pathname: string): string {
  if (pathname.startsWith('/collection')) return '/collection'
  if (pathname === '/museum' || pathname === '/profile') return '/museum'
  if (pathname === '/home' || pathname.startsWith('/paths')) return '/home'
  if (pathname === '/packs' || pathname === '/explore') return pathname
  return ''
}

export function AppShell() {
  const { t } = useTranslation('nav')
  const { t: tCommon } = useTranslation('common')
  const navigate = useNavigate()
  const location = useLocation()
  const wide =
    location.pathname === '/home' ||
    location.pathname.startsWith('/paths') ||
    location.pathname === '/museum' ||
    location.pathname === '/profile' ||
    location.pathname === '/collection' ||
    location.pathname.startsWith('/collection/') ||
    location.pathname === '/explore' ||
    location.pathname === '/packs' ||
    /^\/encyclopedia\/artwork\/[^/]+$/.test(location.pathname)
  const session = useSession()
  const first = useRef(true)
  const tabs: TabBarProps['tabs'] = [
    { id: '/home', label: t('home') },
    { id: '/packs', label: t('packs') },
    { id: '/collection', label: t('collection') },
    { id: '/explore', label: t('explore') },
    { id: '/museum', label: t('museum') },
  ]

  useEffect(() => {
    if (first.current) {
      first.current = false
      return
    }
    window.scrollTo(0, 0)
    document.getElementById('content')?.focus({ preventScroll: true })
  }, [location.pathname])

  const market = location.pathname === '/home'
  const museum = location.pathname === '/museum' || location.pathname === '/profile'
  const explore = location.pathname === '/explore'
  const shellClass = market
    ? 'shell shell--home'
    : museum
      ? 'shell shell--museum'
      : explore
        ? 'shell shell--explore'
        : 'shell'

  return (
    <div className={shellClass}>
      <a className="skip" href="#content">
        {tCommon('skipToContent')}
      </a>
      <AppHeader />
      <div className="tabSlot">
        <TabBar
          tabs={tabs}
          value={tabValue(location.pathname)}
          onChange={(id) => navigate(id)}
          label={t('primary')}
        />
      </div>
      <main id="content" className={wide ? 'content contentWide' : 'content'} tabIndex={-1}>
        {session.linkState === 'ok' ? (
          <p className="notice" role="status" data-kind="pending">
            {tCommon('linkReady')}
          </p>
        ) : null}
        {session.linkState === 'error' ? (
          <p className="notice" role="alert" data-kind="error">
            {tCommon('linkFailed')}
          </p>
        ) : null}
        <Outlet />
      </main>
    </div>
  )
}
