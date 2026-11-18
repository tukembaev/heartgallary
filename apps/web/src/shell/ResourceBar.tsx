import { HoverCard } from '@heartgallery/ui'
import { useEffect, useId, useRef, useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { Link, useNavigate, useSearchParams } from 'react-router-dom'

import { api } from '../api/client'
import type { StyleSummary } from '../api/types'
import { genreFace } from '../lib/genreFaces'
import { waitParts } from '../lib/present'
import { useSession } from '../session'
import styles from './ResourceBar.module.css'

const STYLE_KEY = 'hg.activeStyle'

type OwnedStyle = {
  key: string
  slug: string
  title: string
}

function readStoredStyle() {
  try {
    return sessionStorage.getItem(STYLE_KEY) ?? ''
  } catch {
    return ''
  }
}

function rememberStyle(slug: string) {
  try {
    sessionStorage.setItem(STYLE_KEY, slug)
  } catch {
    /* private mode */
  }
}

function ownedFrom(list: StyleSummary[]): OwnedStyle[] {
  return list
    .filter((style) => style.opened)
    .map((style) => ({
      key: style.path?.slug || style.slug,
      slug: style.slug,
      title: style.title,
    }))
}

function StyleMark({ slug, title }: { slug: string; title: string }) {
  const face = genreFace(slug, title)
  return (
    <span
      className={styles.mark}
      style={{ background: `linear-gradient(160deg, ${face.hi}, ${face.mid} 48%, ${face.low})` }}
      aria-hidden
    >
      <span style={{ color: face.ink }}>{face.stamp.slice(0, 3)}</span>
    </span>
  )
}

function StyleSwitcher({ owned }: { owned: OwnedStyle[] }) {
  const { t } = useTranslation('nav')
  const navigate = useNavigate()
  const [params] = useSearchParams()
  const [open, setOpen] = useState(false)
  const rootRef = useRef<HTMLDivElement>(null)
  const menuId = useId()
  const requested = params.get('style') ?? ''
  const stored = readStoredStyle()
  const active =
    owned.find((style) => style.key === requested || style.slug === requested) ??
    owned.find((style) => style.key === stored || style.slug === stored) ??
    owned[0] ??
    null

  useEffect(() => {
    if (active) rememberStyle(active.key)
  }, [active])

  useEffect(() => {
    if (!open) return
    function onPointer(event: PointerEvent) {
      if (!rootRef.current?.contains(event.target as Node)) setOpen(false)
    }
    function onKey(event: KeyboardEvent) {
      if (event.key === 'Escape') setOpen(false)
    }
    document.addEventListener('pointerdown', onPointer)
    document.addEventListener('keydown', onKey)
    return () => {
      document.removeEventListener('pointerdown', onPointer)
      document.removeEventListener('keydown', onKey)
    }
  }, [open])

  function choose(style: OwnedStyle) {
    rememberStyle(style.key)
    setOpen(false)
    navigate({ pathname: '/home', search: `?style=${encodeURIComponent(style.key)}` })
  }

  return (
    <div className={styles.switcher} ref={rootRef}>
      <button
        type="button"
        className={styles.trigger}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={menuId}
        aria-label={t('styleSwitcher', { name: active?.title ?? t('styles') })}
        onClick={() => setOpen((value) => !value)}
      >
        {active ? <StyleMark slug={active.slug} title={active.title} /> : <span className={styles.markEmpty}>+</span>}
      </button>
      {open ? (
        <div className={styles.menu} id={menuId} role="menu" aria-label={t('myStyles')}>
          <p className={styles.menuLabel}>{t('myStyles')}</p>
          {owned.length === 0 ? <p className={styles.empty}>{t('stylesEmpty')}</p> : null}
          <ul className={styles.list}>
            {owned.map((style) => {
              const current = active?.key === style.key
              return (
                <li key={style.slug}>
                  <button
                    type="button"
                    className={styles.option}
                    role="menuitem"
                    aria-current={current ? 'true' : undefined}
                    onClick={() => choose(style)}
                  >
                    <StyleMark slug={style.slug} title={style.title} />
                    <span>{style.title}</span>
                  </button>
                </li>
              )
            })}
          </ul>
          <Link className={styles.pick} to="/styles" role="menuitem" onClick={() => setOpen(false)}>
            <span className={styles.plus} aria-hidden>
              +
            </span>
            {t('chooseStyle')}
          </Link>
        </div>
      ) : null}
    </div>
  )
}

type Wallet = {
  energy: number
  energyMax: number
  nextEnergySeconds: number | null
}

function formatCount(value: number) {
  return new Intl.NumberFormat('ru-RU').format(value)
}

function FlameIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <path
        fill="currentColor"
        d="M12.2 3s.4 2.2-.8 3.8c-1 1.3-.6 2.6-.6 2.6s-1.7-.5-2.4-2C7.4 9.2 6 11 6 13.4 6 16.6 8.6 19 12 19s6-2.4 6-5.6c0-3.4-2.2-5.2-3.2-7.2-.4 1.3-1.4 2-1.4 2S12.6 6.2 12.2 3Z"
      />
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
      <circle cx="12" cy="12" r="7.25" fill="none" stroke="currentColor" strokeWidth="1.8" />
      <circle cx="12" cy="12" r="3" fill="none" stroke="currentColor" strokeWidth="1.8" />
    </svg>
  )
}

function ShardIcon() {
  return (
    <svg viewBox="0 0 24 24" aria-hidden>
      <path d="M12 3.2 19.2 9.4 15.6 20.6 7.2 18.2 4.8 8.4 12 3.2Z" fill="currentColor" />
    </svg>
  )
}

export function ResourceBar() {
  const { t } = useTranslation('nav')
  const { t: tCommon } = useTranslation('common')
  const session = useSession()
  const profile = session.profile
  const [wallet, setWallet] = useState<Wallet | null>(null)
  const [owned, setOwned] = useState<OwnedStyle[]>([])
  const [stylesReady, setStylesReady] = useState(false)
  const [focusTick, setFocusTick] = useState(0)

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

  useEffect(() => {
    if (!profile) {
      setOwned([])
      setStylesReady(false)
      return
    }
    let live = true
    void api.listStyles().then(
      (list) => {
        if (!live) return
        setOwned(ownedFrom(list))
        setStylesReady(true)
      },
      () => {
        if (live) setStylesReady(true)
      },
    )
    return () => {
      live = false
    }
  }, [profile, focusTick])

  const energy = wallet?.energy ?? profile?.energy ?? 0
  const energyMax = wallet?.energyMax ?? profile?.energyMax ?? 20
  const nextSeconds = wallet?.nextEnergySeconds ?? profile?.nextEnergySeconds ?? null
  const wait = nextSeconds && nextSeconds > 0 && energy < energyMax ? waitParts(nextSeconds) : null
  const energyTitle = wait ? tCommon('energyNext', { time: tCommon(wait.key, wait.values) }) : tCommon('energy')
  const coins = profile?.coins ?? 0
  const shards = profile?.shards ?? 0
  const streak = profile?.streak ?? 0

  const cards: { kind: string; title: string; label: string; href?: string; icon: ReactNode; body: ReactNode }[] = [
    {
      kind: 'streak',
      title: t('streakTitle'),
      label: t('streak', { count: streak }),
      icon: <FlameIcon />,
      body: (
        <>
          <p>{t('streakCount', { count: streak })}</p>
          <p>{t('streakHint')}</p>
        </>
      ),
    },
    {
      kind: 'energy',
      title: t('energyTitle'),
      label: energyTitle,
      href: '/home',
      icon: <BoltIcon />,
      body: (
        <>
          <p>{t('energyCount', { current: formatCount(energy), max: formatCount(energyMax) })}</p>
          <p>{wait ? tCommon('energyNext', { time: tCommon(wait.key, wait.values) }) : t('energyFull')}</p>
          <p>{t('energyHint')}</p>
        </>
      ),
    },
    {
      kind: 'coins',
      title: t('coinsTitle'),
      label: `${tCommon('coins')} ${formatCount(coins)}`,
      href: '/packs',
      icon: <CoinIcon />,
      body: (
        <>
          <p>{t('coinsCount', { count: formatCount(coins) })}</p>
          <p>{t('coinsHint')}</p>
        </>
      ),
    },
    {
      kind: 'shards',
      title: t('shardsTitle'),
      label: `${tCommon('shards')} ${formatCount(shards)}`,
      href: '/collection',
      icon: <ShardIcon />,
      body: (
        <>
          <p>{t('shardsCount', { count: formatCount(shards) })}</p>
          <p>{t('shardsHint')}</p>
        </>
      ),
    },
  ]

  return (
    <div className={`resourceBar ${styles.bar}`} aria-label={t('resources')}>
      {profile && stylesReady ? <StyleSwitcher owned={owned} /> : null}
      {cards.map((card) => {
        const value =
          card.kind === 'energy' ? (
            <span>
              {formatCount(energy)}
              <span className={styles.max}>/{formatCount(energyMax)}</span>
            </span>
          ) : (
            <span>
              {formatCount(card.kind === 'streak' ? streak : card.kind === 'coins' ? coins : shards)}
            </span>
          )
        const pill = card.href ? (
          <Link className={styles.pill} data-kind={card.kind} to={card.href} aria-label={card.label}>
            {card.icon}
            {value}
          </Link>
        ) : (
          <span className={styles.pill} data-kind={card.kind} aria-label={card.label}>
            {card.icon}
            {value}
          </span>
        )
        return (
          <HoverCard key={card.kind} title={card.title} content={card.body}>
            {pill}
          </HoverCard>
        )
      })}
    </div>
  )
}
