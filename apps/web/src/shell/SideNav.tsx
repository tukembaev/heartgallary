import type { ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { NavLink, useLocation } from 'react-router-dom'

import { useSession } from '../session'
import styles from './SideNav.module.css'

function LogoMark() {
  return (
    <span className={styles.logo} aria-hidden>
      <svg viewBox="0 0 24 24">
        <path
          fill="currentColor"
          d="M12 19.2s-6.2-3.8-6.2-8A3.45 3.45 0 0 1 12 8.15a3.45 3.45 0 0 1 6.2 3.05c0 4.2-6.2 8-6.2 8Z"
        />
      </svg>
    </span>
  )
}

function HomeIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <path d="M4.5 10.5 12 4.5l7.5 6V19a1.5 1.5 0 0 1-1.5 1.5h-4.2v-5.2H10.2V20.5H6A1.5 1.5 0 0 1 4.5 19v-8.5Z" fill="currentColor" />
    </svg>
  )
}

function FramesIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <path d="M4 5h7v7H4V5Zm9 0h7v7h-7V5ZM4 14h7v5H4v-5Zm9 0h7v5h-7v-5Z" fill="currentColor" />
    </svg>
  )
}

function BagIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <path
        d="M7 8.5V7.2A5 5 0 0 1 12 2.2a5 5 0 0 1 5 5v1.3h2.2v11.2a1.6 1.6 0 0 1-1.6 1.6H6.4a1.6 1.6 0 0 1-1.6-1.6V8.5H7Zm1.6 0h6.8V7.2a3.4 3.4 0 0 0-6.8 0v1.3Z"
        fill="currentColor"
      />
    </svg>
  )
}

function GridIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <path d="M4 4h6.5v6.5H4V4Zm9.5 0H20v6.5h-6.5V4ZM4 13.5h6.5V20H4v-6.5Zm9.5 0H20V20h-6.5v-6.5Z" fill="currentColor" />
    </svg>
  )
}

function UserIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <circle cx="12" cy="8.2" r="3.2" fill="currentColor" />
      <path d="M5.4 19.2c1-3 3.3-4.4 6.6-4.4s5.6 1.4 6.6 4.4" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" />
    </svg>
  )
}

function UsersIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <circle cx="9" cy="9" r="2.7" fill="currentColor" />
      <circle cx="16.4" cy="9.4" r="2.1" fill="currentColor" />
      <path d="M3.8 18.4c.8-2.5 2.6-3.7 5.2-3.7s4.4 1.2 5.2 3.7M14.2 14.8c1.6.2 2.9 1.1 3.6 2.9" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" />
    </svg>
  )
}

function GearIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <circle cx="12" cy="12" r="3" fill="none" stroke="currentColor" strokeWidth="1.7" />
      <path
        d="M12 3.8v2.1M12 18.1v2.1M3.8 12h2.1M18.1 12h2.1M6.2 6.2l1.5 1.5M16.3 16.3l1.5 1.5M17.8 6.2l-1.5 1.5M7.7 16.3l-1.5 1.5"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.7"
        strokeLinecap="round"
      />
    </svg>
  )
}

function FlagIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <path d="M6 4.2v15.6" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" />
      <path d="M6 5.4h9.4l-1.7 3.3 1.7 3.2H6" fill="currentColor" />
    </svg>
  )
}

function ShieldIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <path d="M12 3.6 18.6 6.1v5.6c0 3.7-2.5 6.6-6.6 8.3-4.1-1.7-6.6-4.6-6.6-8.3V6.1L12 3.6Z" fill="currentColor" />
    </svg>
  )
}

const items: {
  to: string
  key: 'learn' | 'styles' | 'packs' | 'collection' | 'museum' | 'friends' | 'settings'
  icon: ReactNode
  match: (pathname: string) => boolean
}[] = [
  { to: '/home', key: 'learn', icon: <HomeIcon />, match: (pathname) => pathname === '/home' || pathname.startsWith('/paths') },
  { to: '/styles', key: 'styles', icon: <FramesIcon />, match: (pathname) => pathname === '/styles' },
  { to: '/packs', key: 'packs', icon: <BagIcon />, match: (pathname) => pathname === '/packs' },
  {
    to: '/collection',
    key: 'collection',
    icon: <GridIcon />,
    match: (pathname) => pathname.startsWith('/collection'),
  },
  {
    to: '/museum',
    key: 'museum',
    icon: <UserIcon />,
    match: (pathname) => pathname === '/museum' || pathname === '/profile',
  },
  { to: '/friends', key: 'friends', icon: <UsersIcon />, match: (pathname) => pathname === '/friends' },
  { to: '/settings', key: 'settings', icon: <GearIcon />, match: (pathname) => pathname === '/settings' },
]

export function SideNav() {
  const { t } = useTranslation('nav')
  const { t: tCommon } = useTranslation('common')
  const location = useLocation()
  const session = useSession()
  const admin = session.profile?.role === 'admin'

  return (
    <nav className={`sideNav ${styles.nav}`} aria-label={t('primary')}>
      <NavLink className={styles.brand} to="/home" aria-label={tCommon('appName')}>
        <LogoMark />
        <span className={styles.brandName}>{tCommon('appName')}</span>
      </NavLink>
      <ul className={styles.list}>
        {items.map((item) => {
          const on = item.match(location.pathname)
          return (
            <li key={item.to}>
              <NavLink
                to={item.to}
                className={on ? `${styles.link} ${styles.linkOn}` : styles.link}
                aria-current={on ? 'page' : undefined}
                aria-label={t(item.key)}
              >
                <span className={styles.icon}>{item.icon}</span>
                <span className={styles.label}>{t(item.key)}</span>
              </NavLink>
            </li>
          )
        })}
        <li>
          <NavLink
            to="/"
            end
            className={({ isActive }) => (isActive ? `${styles.link} ${styles.linkOn}` : styles.link)}
            aria-label={t('onboarding')}
          >
            <span className={styles.icon}>
              <FlagIcon />
            </span>
            <span className={styles.label}>{t('onboarding')}</span>
          </NavLink>
        </li>
        {admin ? (
          <li>
            <NavLink
              to="/admin"
              className={({ isActive }) => (isActive ? `${styles.link} ${styles.linkOn}` : styles.link)}
              aria-label={t('admin')}
            >
              <span className={styles.icon}>
                <ShieldIcon />
              </span>
              <span className={styles.label}>{t('admin')}</span>
            </NavLink>
          </li>
        ) : null}
      </ul>
    </nav>
  )
}
