import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { NavLink, Outlet, useLocation } from 'react-router-dom'

import { useSession } from '../session'
import { ResourceBar } from './ResourceBar'
import { RightRailProvider } from './RightRail'
import { SideNav } from './SideNav'

export function AppShell() {
  const { t } = useTranslation('nav')
  const { t: tCommon } = useTranslation('common')
  const location = useLocation()
  const session = useSession()
  const first = useRef(true)
  const [slot, setSlot] = useState<HTMLElement | null>(null)
  const [railFilled, setRailFilled] = useState(false)
  const home = location.pathname === '/home'
  const onboard = location.pathname === '/'

  useEffect(() => {
    if (first.current) {
      first.current = false
      return
    }
    document.getElementById('content')?.focus({ preventScroll: true })
    document.getElementById('content')?.scrollTo(0, 0)
  }, [location.pathname])

  return (
    <RightRailProvider slot={slot} setFilled={setRailFilled}>
      <div className={onboard ? 'shell shell--onboard' : home ? 'shell shell--home' : 'shell'}>
        <a className="skip" href="#content">
          {tCommon('skipToContent')}
        </a>
        <SideNav />
        <main id="content" className="content" tabIndex={-1}>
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
        <aside className="railColumn" aria-label={t('rail')}>
          <ResourceBar />
          <div className="railBody" ref={setSlot}>
            {railFilled ? null : (
              <div className="railDefault">
                <p>{t('railEmpty')}</p>
                <NavLink to="/home">{t('learn')}</NavLink>
                <NavLink to="/">{t('onboarding')}</NavLink>
                <NavLink to="/packs">{t('packs')}</NavLink>
              </div>
            )}
          </div>
        </aside>
      </div>
    </RightRailProvider>
  )
}
