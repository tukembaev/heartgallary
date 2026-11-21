import { useEffect, useMemo, useState, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router-dom'
import {
  CloudLightning,
  Crown,
  Eye,
  Flower2,
  Frame,
  Home,
  Landmark,
  Palette,
  Sun,
  type LucideIcon,
} from 'lucide-react'

import { api } from '../api/client'
import { conflictInfo } from '../api/errors'
import type { Profile, StyleSummary } from '../api/types'
import { Failure, usePageTitle } from '../components/Chrome'
import { InteractiveSelector, type SelectorOption } from '../components/ui/interactive-selector'
import { genreFace } from '../lib/genreFaces'
import { useSession } from '../session'
import styles from './OnboardingPage.module.css'

const GENRE_ORDER = [
  'renaissance',
  'baroque',
  'dutch-golden-age',
  'rococo',
  'romanticism',
  'realism',
  'impressionism',
  'post-impressionism',
]

const GENRE_ICONS: Record<string, LucideIcon> = {
  renaissance: Landmark,
  baroque: Crown,
  'dutch-golden-age': Home,
  rococo: Flower2,
  romanticism: CloudLightning,
  realism: Eye,
  impressionism: Sun,
  'post-impressionism': Palette,
}

function orderStyles(list: StyleSummary[]) {
  return [...list].sort((a, b) => {
    const left = GENRE_ORDER.indexOf(a.slug)
    const right = GENRE_ORDER.indexOf(b.slug)
    return (left === -1 ? 99 : left) - (right === -1 ? 99 : right)
  })
}

function brief(text: string | null, fallback: string) {
  const trimmed = text?.replace(/\s+/g, ' ').trim() ?? ''
  if (!trimmed) return fallback
  const end = trimmed.search(/[.!?]/)
  const sentence = end === -1 ? trimmed : trimmed.slice(0, end + 1)
  return sentence.length > 220 ? `${sentence.slice(0, 217).trim()}…` : sentence
}

let guestPromise: Promise<Profile> | null = null

function ensureGuest() {
  if (!guestPromise) {
    guestPromise = api.createGuest().catch((error: unknown) => {
      guestPromise = null
      throw error
    })
  }
  return guestPromise
}

function StyleIcon({ slug }: { slug: string }) {
  const Icon = GENRE_ICONS[slug] ?? Frame
  return <Icon aria-hidden />
}

export function OnboardingPage() {
  const { t } = useTranslation(['onboarding', 'common'])
  const navigate = useNavigate()
  const session = useSession()
  const [stylesList, setStylesList] = useState<StyleSummary[]>([])
  const [activeIndex, setActiveIndex] = useState(0)
  const [loading, setLoading] = useState(true)
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<unknown>(null)
  const [tick, setTick] = useState(0)

  usePageTitle(t('onboarding:title'))

  useEffect(() => {
    if (session.status === 'loading') return
    let live = true
    setLoading(true)
    setError(null)
    void (async () => {
      try {
        if (!session.profile) {
          const profile = await ensureGuest()
          if (!live) return
          session.setProfile(profile)
        }
        const listed = await api.listStyles()
        if (!live) return
        const known = listed.filter((style) => GENRE_ORDER.includes(style.slug))
        const source = known.length > 0 ? known : listed
        const ordered = orderStyles(source)
        const readyAt = ordered.findIndex((style) => style.status === 'ready')
        setStylesList(ordered)
        setActiveIndex(readyAt === -1 ? 0 : readyAt)
      } catch (caught) {
        if (live) setError(caught)
      } finally {
        if (live) setLoading(false)
      }
    })()
    return () => {
      live = false
    }
  }, [session.status, session.profile, session.setProfile, tick])

  const fallbackLead = t('onboarding:fallbackLead')
  const options = useMemo<SelectorOption[]>(
    () =>
      stylesList.map((style) => {
        const face = genreFace(style.slug, style.title)
        const painting = style.examples[0]
        return {
          key: style.slug,
          title: style.title,
          description: brief(style.description, fallbackLead),
          detail: painting?.title || brief(style.description, fallbackLead),
          image: painting?.imageUrl ?? null,
          wash: face.deep,
          icon: <StyleIcon slug={style.slug} />,
        }
      }),
    [stylesList, fallbackLead],
  )

  const active = stylesList[activeIndex] ?? null
  const canStart = active?.status === 'ready'

  async function confirm() {
    if (!active || !canStart) return
    setPending(true)
    setError(null)
    try {
      if (!session.profile) {
        const profile = await ensureGuest()
        session.setProfile(profile)
      }
      if (!active.opened) {
        try {
          await api.openStyle(active.slug, 'starter')
        } catch (caught) {
          if (conflictInfo(caught)?.code !== 'already_open') throw caught
        }
      }
      await session.refresh()
      const key = active.path?.slug || active.slug
      navigate(`/home?style=${encodeURIComponent(key)}`)
    } catch (caught) {
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  let notice: ReactNode = null
  if (loading && options.length === 0) notice = <p className={styles.status}>{t('common:loading')}</p>
  else if (!loading && options.length === 0 && !error) notice = <p className={styles.status}>{t('onboarding:styleEmpty')}</p>
  else if (active && !canStart) notice = <p className={styles.status}>{t('onboarding:noPath')}</p>

  return (
    <div className={styles.screen}>
      <InteractiveSelector
        options={options}
        activeIndex={Math.min(activeIndex, Math.max(options.length - 1, 0))}
        onChange={setActiveIndex}
        emptyTitle={t('onboarding:title')}
        emptyLead={t('onboarding:lead')}
        groupLabel={t('onboarding:styleTitle')}
      >
        {error ? <Failure error={error} onRetry={() => setTick((value) => value + 1)} /> : null}
        {notice}
        <div className={styles.actions}>
          <button type="button" className={styles.confirm} disabled={!canStart || pending || loading} onClick={() => void confirm()}>
            {t('onboarding:confirm')}
          </button>
          <button type="button" className={styles.skip} disabled={pending} onClick={() => navigate('/home')}>
            {t('onboarding:skip')}
          </button>
        </div>
      </InteractiveSelector>
    </div>
  )
}
