import { useCallback, useEffect, useId, useRef, useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { NavLink, useLocation } from 'react-router-dom'

import { api } from '../api/client'
import { waitParts } from '../lib/present'
import { useSession } from '../session'
import styles from './AppHeader.module.css'

const primary = [
  { to: '/home', key: 'home', end: true },
  { to: '/packs', key: 'packs', end: true },
  { to: '/collection', key: 'collection', end: false },
  { to: '/explore', key: 'explore', end: true },
  { to: '/museum', key: 'museum', end: true },
] as const

const more = [{ to: '/', key: 'onboarding', end: true }] as const

type Wallet = {
  energy: number
  energyMax: number
  nextEnergySeconds: number | null
}

function formatCount(value: number) {
  return new Intl.NumberFormat('ru-RU').format(value)
}

function hashString(value: string) {
  let hash = 2166136261
  for (let index = 0; index < value.length; index += 1) {
    hash ^= value.charCodeAt(index)
    hash = Math.imul(hash, 16777619)
  }
  return hash >>> 0
}

const palettes = [
  ['#241038', '#6d28d9', '#c084fc', '#f5d0fe'],
  ['#102033', '#1d4ed8', '#60a5fa', '#dbeafe'],
  ['#3b160f', '#b4533a', '#f0a07a', '#f8e7df'],
  ['#102418', '#166534', '#86efac', '#dcfce7'],
]

function PixelAvatar({ seed, size }: { seed: string; size: number }) {
  const hash = hashString(seed || 'guest')
  const palette = palettes[hash % palettes.length] ?? palettes[0]
  const cells: string[] = []
  let state = hash
  for (let row = 0; row < 5; row += 1) {
    const left: number[] = []
    for (let column = 0; column < 3; column += 1) {
      state = Math.imul(state ^ (state >>> 15), 2246822519) >>> 0
      left.push(state % palette.length)
    }
    for (const index of [left[0], left[1], left[2], left[1], left[0]]) {
      cells.push(palette[index ?? 0] ?? palette[0])
    }
  }
  return (
    <span className={styles.avatar} style={{ width: size, height: size }} aria-hidden>
      {cells.map((color, index) => (
        <span key={index} style={{ background: color }} />
      ))}
    </span>
  )
}

function Chevron({ open }: { open: boolean }) {
  return (
    <svg className={open ? `${styles.chevron} ${styles.chevronOpen}` : styles.chevron} viewBox="0 0 12 12" aria-hidden>
      <path d="M2.4 4.4 6 8l3.6-3.6" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
    </svg>
  )
}

function BoltIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <path d="M13 3 5.5 13.2h5.2L10.2 21 18.5 10.2h-5.1L13 3Z" fill="currentColor" />
    </svg>
  )
}

function CoinIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <circle cx="12" cy="12" r="7.25" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <circle cx="12" cy="12" r="3.1" fill="none" stroke="currentColor" strokeWidth="1.6" />
    </svg>
  )
}

function ShardIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <path d="M12 3.5 19 9.2 15.5 20.5 7 18.2 5 8.5 12 3.5Z" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <path d="M12 3.5 10.2 12.2 15.5 20.5" fill="none" stroke="currentColor" strokeWidth="1.6" />
    </svg>
  )
}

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

function UserIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <circle cx="12" cy="8.5" r="3.1" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <path d="M6.2 18.4c.9-2.5 2.9-3.7 5.8-3.7s4.9 1.2 5.8 3.7" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
    </svg>
  )
}

function UsersIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <circle cx="9" cy="9" r="3" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <path d="M4.5 18.2c.7-2.3 2.4-3.5 4.5-3.5s3.8 1.2 4.5 3.5" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
      <circle cx="16.5" cy="9.2" r="2.3" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <path d="M16 14.8c1.6.2 2.8 1.1 3.5 2.8" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
    </svg>
  )
}

function GearIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <circle cx="12" cy="12" r="3" fill="none" stroke="currentColor" strokeWidth="1.6" />
      <path
        d="M12 4.2v1.8M12 18v1.8M4.2 12H6M18 12h1.8M6.4 6.4l1.3 1.3M16.3 16.3l1.3 1.3M17.6 6.4l-1.3 1.3M7.7 16.3l-1.3 1.3"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinecap="round"
      />
    </svg>
  )
}

function FlagIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <path d="M6 4.5v15" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
      <path d="M6 5.5h9.2l-1.6 3.2 1.6 3.1H6" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinejoin="round" />
    </svg>
  )
}

function ShieldIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <path d="M12 3.8 18.5 6.2v5.4c0 3.6-2.4 6.4-6.5 8.1-4.1-1.7-6.5-4.5-6.5-8.1V6.2L12 3.8Z" fill="none" stroke="currentColor" strokeWidth="1.6" />
    </svg>
  )
}

function useCloseOnLeave(open: boolean, close: () => void, root: React.RefObject<HTMLDivElement | null>) {
  useEffect(() => {
    if (!open) return
    function onPointer(event: PointerEvent) {
      if (!root.current?.contains(event.target as Node)) close()
    }
    function onKey(event: KeyboardEvent) {
      if (event.key !== 'Escape') return
      close()
      root.current?.querySelector('button')?.focus()
    }
    document.addEventListener('pointerdown', onPointer)
    document.addEventListener('keydown', onKey)
    return () => {
      document.removeEventListener('pointerdown', onPointer)
      document.removeEventListener('keydown', onKey)
    }
  }, [open, close, root])
}

function MenuLink({
  to,
  end,
  icon,
  children,
}: {
  to: string
  end: boolean
  icon: ReactNode
  children: ReactNode
}) {
  return (
    <NavLink
      to={to}
      end={end}
      className={({ isActive }) => (isActive ? `${styles.item} ${styles.itemOn}` : styles.item)}
    >
      <span className={styles.itemIcon}>{icon}</span>
      <span>{children}</span>
    </NavLink>
  )
}

export function AppHeader() {
  const { t } = useTranslation('nav')
  const { t: tCommon } = useTranslation('common')
  const session = useSession()
  const location = useLocation()
  const profile = session.profile
  const moreId = useId()
  const accountId = useId()
  const moreRoot = useRef<HTMLDivElement>(null)
  const accountRoot = useRef<HTMLDivElement>(null)
  const [moreOpen, setMoreOpen] = useState(false)
  const [accountOpen, setAccountOpen] = useState(false)
  const [focusTick, setFocusTick] = useState(0)
  const [wallet, setWallet] = useState<Wallet | null>(null)

  useEffect(() => {
    setMoreOpen(false)
    setAccountOpen(false)
  }, [location.pathname])

  useEffect(() => {
    function bump() {
      setFocusTick((value) => value + 1)
    }
    window.addEventListener('focus', bump)
    return () => window.removeEventListener('focus', bump)
  }, [])

  useEffect(() => {
    if (!profile) {
      setWallet(null)
      return
    }
    const current = profile
    let live = true
    void api.getHome().then(
      (home) => {
        if (!live) return
        setWallet({
          energy: home.energy,
          energyMax: home.energyMax,
          nextEnergySeconds: home.nextEnergySeconds,
        })
      },
      () => {
        if (!live) return
        setWallet((previous) =>
          previous ?? {
            energy: current.energy,
            energyMax: current.energyMax || 20,
            nextEnergySeconds: current.nextEnergySeconds,
          },
        )
      },
    )
    return () => {
      live = false
    }
  }, [profile, focusTick])

  const closeMore = useCallback(() => setMoreOpen(false), [])
  const closeAccount = useCallback(() => setAccountOpen(false), [])
  useCloseOnLeave(moreOpen, closeMore, moreRoot)
  useCloseOnLeave(accountOpen, closeAccount, accountRoot)

  const energy = wallet?.energy ?? (profile && profile.energy > 0 ? profile.energy : null)
  const energyMax = wallet?.energyMax ?? profile?.energyMax ?? 20
  const nextSeconds = wallet?.nextEnergySeconds ?? profile?.nextEnergySeconds ?? null
  const wait = nextSeconds && nextSeconds > 0 && energy !== null && energy < energyMax ? waitParts(nextSeconds) : null
  const energyTitle = wait ? tCommon('energyNext', { time: tCommon(wait.key, wait.values) }) : tCommon('energy')
  const energyLabel =
    energy === null
      ? tCommon('energy')
      : `${tCommon('energy')} ${tCommon('progress', { current: energy, total: energyMax })}`
  const coins = profile?.coins ?? 0
  const shards = profile?.shards ?? 0
  const admin = profile?.role === 'admin'
  const moreItems = admin ? [...more, { to: '/admin', key: 'admin' as const, end: false }] : [...more]

  return (
    <header className={styles.bar}>
      <NavLink className={styles.brand} to="/home" aria-label={tCommon('appName')}>
        <LogoMark />
        <span className={styles.brandName}>{tCommon('appName')}</span>
      </NavLink>

      <div className={styles.navCluster}>
        <nav className={styles.links} aria-label={t('primary')}>
          {primary.map((item) => (
            <NavLink
              key={item.to}
              to={item.to}
              end={item.end}
              className={({ isActive }) => (isActive ? `${styles.link} ${styles.linkOn}` : styles.link)}
            >
              {t(item.key)}
            </NavLink>
          ))}
        </nav>
        <div className={styles.pop} ref={moreRoot}>
          <button
            type="button"
            className={moreOpen ? `${styles.link} ${styles.linkOn}` : styles.link}
            aria-expanded={moreOpen}
            aria-controls={moreId}
            onClick={() => {
              setAccountOpen(false)
              setMoreOpen((open) => !open)
            }}
          >
            {t('more')}
            <Chevron open={moreOpen} />
          </button>
          {moreOpen ? (
            <div className={styles.menu} id={moreId} data-align="start">
              {moreItems.map((item) => (
                <MenuLink key={item.to} to={item.to} end={item.end} icon={item.key === 'admin' ? <ShieldIcon /> : <FlagIcon />}>
                  {t(item.key)}
                </MenuLink>
              ))}
            </div>
          ) : null}
        </div>
      </div>

      <div className={styles.end}>
        {profile ? (
          <div className={styles.stats} aria-label={t('resources')}>
            <NavLink className={`${styles.stat} ${styles.statEnergy}`} to="/home" aria-label={energyLabel} title={energyTitle}>
              <BoltIcon />
              <span className={styles.statValue}>
                {energy === null ? '…' : formatCount(energy)}
                {energy === null ? null : <span className={styles.statMax}>/{formatCount(energyMax)}</span>}
              </span>
            </NavLink>
            <NavLink
              className={`${styles.stat} ${styles.statCoins}`}
              to="/packs"
              aria-label={`${tCommon('coins')} ${formatCount(coins)}`}
              title={tCommon('coins')}
            >
              <CoinIcon />
              <span className={styles.statValue}>{formatCount(coins)}</span>
            </NavLink>
            <NavLink
              className={`${styles.stat} ${styles.statShards}`}
              to="/collection"
              aria-label={`${tCommon('shards')} ${formatCount(shards)}`}
              title={tCommon('shards')}
            >
              <ShardIcon />
              <span className={styles.statValue}>{formatCount(shards)}</span>
            </NavLink>
          </div>
        ) : null}

        <div className={styles.pop} ref={accountRoot}>
          <button
            type="button"
            className={accountOpen ? `${styles.account} ${styles.accountOn}` : styles.account}
            aria-label={t('accountMenu')}
            aria-expanded={accountOpen}
            aria-controls={accountId}
            onClick={() => {
              setMoreOpen(false)
              setAccountOpen((open) => !open)
            }}
          >
            <PixelAvatar seed={profile?.nickname || profile?.userId || 'guest'} size={32} />
          </button>
          {accountOpen ? (
            <div className={styles.menu} id={accountId} data-align="end">
              <div className={styles.identity}>
                <PixelAvatar seed={profile?.nickname || profile?.userId || 'guest'} size={40} />
                <div className={styles.identityText}>
                  <p className={styles.name}>{profile?.nickname || t('guest')}</p>
                  <p className={styles.sub}>
                    {profile
                      ? profile.streak > 0
                        ? t('accountMeta', {
                            role: profile.isGuest ? t('guest') : t('player'),
                            streak: t('streak', { count: profile.streak }),
                          })
                        : profile.isGuest
                          ? t('guest')
                          : t('player')
                      : t('guest')}
                  </p>
                  {profile ? (
                    <p className={styles.wallet}>
                      {t('walletLine', { coins: formatCount(coins), shards: formatCount(shards) })}
                    </p>
                  ) : null}
                </div>
              </div>
              {profile ? (
                <ul className={styles.walletList}>
                  <li>
                    <span className={`${styles.itemIcon} ${styles.energyIcon}`}>
                      <BoltIcon />
                    </span>
                    <span>{tCommon('energy')}</span>
                    <b>{energy === null ? '…' : `${formatCount(energy)}/${formatCount(energyMax)}`}</b>
                  </li>
                  <li>
                    <span className={`${styles.itemIcon} ${styles.coinIcon}`}>
                      <CoinIcon />
                    </span>
                    <span>{tCommon('coins')}</span>
                    <b>{formatCount(coins)}</b>
                  </li>
                  <li>
                    <span className={`${styles.itemIcon} ${styles.shardIcon}`}>
                      <ShardIcon />
                    </span>
                    <span>{tCommon('shards')}</span>
                    <b>{formatCount(shards)}</b>
                  </li>
                </ul>
              ) : null}
              {wait ? <p className={styles.hint}>{energyTitle}</p> : null}
              <div className={styles.divider} />
              <MenuLink to="/museum" end icon={<UserIcon />}>
                {t('museum')}
              </MenuLink>
              <MenuLink to="/friends" end icon={<UsersIcon />}>
                {t('friends')}
              </MenuLink>
              <MenuLink to="/settings" end icon={<GearIcon />}>
                {t('settings')}
              </MenuLink>
            </div>
          ) : null}
        </div>
      </div>
    </header>
  )
}
