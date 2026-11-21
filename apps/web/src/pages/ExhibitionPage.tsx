import { useEffect, useMemo, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate, useParams } from 'react-router-dom'

import { api } from '../api/client'
import { ApiError } from '../api/errors'
import type { Artwork, MuseumView } from '../api/types'
import { Failure, usePageTitle } from '../components/Chrome'
import { PictureRailGallery, type PictureFrameStyle, type PictureRailItem } from '../components/ui/picture-rail-gallery'
import { MISSING_IMAGE } from '../lib/present'
import { useSession } from '../session'

const FRAMES: PictureFrameStyle[] = ['black', 'oak', 'white']
const DROPS = [0.04, 0.12, -0.02, 0.16, 0.06, 0, 0.1, 0.03]

function uniqueArtworks(artworks: Artwork[]): Artwork[] {
  const seen = new Set<string>()
  const list: Artwork[] = []
  for (const artwork of artworks) {
    if (!artwork.id || seen.has(artwork.id)) continue
    seen.add(artwork.id)
    list.push(artwork)
  }
  return list
}

function slotsOf(museum: MuseumView | null): Artwork[] {
  if (!museum) return []
  return uniqueArtworks(museum.slots.flatMap((slot) => (slot ? [slot.artwork] : [])))
}

function historyIndex(): number {
  const state: unknown = window.history.state
  if (typeof state !== 'object' || state === null || !('idx' in state)) return 0
  const index = state.idx
  return typeof index === 'number' ? index : 0
}

export function ExhibitionPage() {
  const { userId = '' } = useParams()
  const navigate = useNavigate()
  const session = useSession()
  const { t } = useTranslation(['museum', 'common'])
  const [museum, setMuseum] = useState<MuseumView | null>(null)
  const [owned, setOwned] = useState<Artwork[] | null>(null)
  const [museumError, setMuseumError] = useState<unknown>(null)
  const [cardsError, setCardsError] = useState<unknown>(null)
  const [museumLoading, setMuseumLoading] = useState(true)
  const [cardsLoading, setCardsLoading] = useState(true)
  const [tick, setTick] = useState(0)
  const detailOpen = useRef(false)

  const sessionReady = session.status !== 'loading'
  const mine = sessionReady && session.profile?.userId === userId
  const name = museum?.nickname || (mine ? session.profile?.nickname : '') || ''
  const title = name ? t('museum:exhibitionTitle', { name }) : t('museum:exhibitionTitlePlain')
  usePageTitle(title)

  useEffect(() => {
    const previous = document.body.style.overflow
    document.body.style.overflow = 'hidden'
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || detailOpen.current) return
      event.preventDefault()
      leave()
    }
    window.addEventListener('keydown', onKey, true)
    return () => {
      document.body.style.overflow = previous
      window.removeEventListener('keydown', onKey, true)
    }
  }, [navigate, mine])

  useEffect(() => {
    let live = true
    if (!userId) {
      setMuseum(null)
      setMuseumError(new ApiError(404, 'not_found'))
      setMuseumLoading(false)
      return () => {
        live = false
      }
    }
    setMuseumLoading(true)
    void api.getMuseum(userId).then(
      (next) => {
        if (!live) return
        setMuseum(next)
        setMuseumError(null)
        setMuseumLoading(false)
      },
      (caught: unknown) => {
        if (!live) return
        setMuseum(null)
        setMuseumError(caught)
        setMuseumLoading(false)
      },
    )
    return () => {
      live = false
    }
  }, [userId, tick])

  useEffect(() => {
    let live = true
    if (!sessionReady) {
      return () => {
        live = false
      }
    }
    if (!mine) {
      setOwned(null)
      setCardsError(null)
      setCardsLoading(false)
      return () => {
        live = false
      }
    }
    setCardsLoading(true)
    void (async () => {
      try {
        const genres = await api.getCollection()
        const pages = await Promise.all(genres.map((genre) => api.getCollectionGenre(genre.slug).catch(() => null)))
        if (!live) return
        setOwned(uniqueArtworks(pages.flatMap((page) => (page?.items ?? []).flatMap((item) => (item.owned ? [item.artwork] : [])))))
        setCardsError(null)
      } catch (caught) {
        if (!live) return
        setOwned(null)
        setCardsError(caught)
      } finally {
        if (live) setCardsLoading(false)
      }
    })()
    return () => {
      live = false
    }
  }, [mine, sessionReady, tick])

  const paintings = useMemo(() => {
    const slots = slotsOf(museum)
    if (mine && owned && owned.length > 0) return owned
    return slots
  }, [mine, owned, museum])

  const items = useMemo<PictureRailItem[]>(
    () =>
      paintings.map((artwork, index) => {
        const rarity = t(`common:rarity.${artwork.rarity}`)
        const tag = artwork.genreName || rarity
        const details = [rarity, artwork.genreName, artwork.museum, artwork.license].filter(
          (line): line is string => Boolean(line && line.trim() && line !== tag),
        )
        const item: PictureRailItem = {
          id: artwork.id,
          title: artwork.title || rarity,
          image: artwork.imageUrl || MISSING_IMAGE,
          frame: FRAMES[index % FRAMES.length] ?? 'black',
          mat: index % 2 === 0,
          drop: DROPS[index % DROPS.length] ?? 0,
          tag,
        }
        if (artwork.artist) item.artist = artwork.artist
        if (artwork.year) item.year = artwork.year
        if (details.length > 0) item.details = details
        return item
      }),
    [paintings, t],
  )

  const waiting = !sessionReady || museumLoading || (mine && cardsLoading)
  const blocked = Boolean(museumError) || (paintings.length === 0 && Boolean(cardsError))
  const closed = Boolean(museum?.hidden)
  const showRail = !waiting && !blocked && !closed && items.length > 0

  function leave() {
    if (historyIndex() > 0) navigate(-1)
    else navigate(mine ? '/museum' : '/home')
  }

  return (
    <div className="exhibitionVeil dark" role="dialog" aria-modal="true" aria-label={title}>
      <button type="button" className="galleryClose" onClick={leave} autoFocus>
        {t('common:close')}
      </button>
      {waiting ? <p className="exhibitionStatus">{t('common:loading')}</p> : null}
      {!waiting && museumError ? (
        museumError instanceof ApiError && museumError.status === 403 ? (
          <p className="exhibitionStatus">{t('museum:privateMuseum')}</p>
        ) : (
          <Failure error={museumError} onRetry={() => setTick((value) => value + 1)} />
        )
      ) : null}
      {!waiting && !museumError && cardsError && paintings.length === 0 ? (
        <Failure error={cardsError} onRetry={() => setTick((value) => value + 1)} />
      ) : null}
      {!waiting && !blocked && (closed || items.length === 0) ? (
        <p className="exhibitionStatus">{closed ? t('museum:privateMuseum') : t('museum:exhibitionEmpty')}</p>
      ) : null}
      {showRail ? (
        <PictureRailGallery
          items={items}
          eyebrow={t('museum:exhibitionEyebrow')}
          heading={title}
          caption={t('museum:exhibitionCaption')}
          autoplay
          labels={{
            front: t('museum:exhibitionFront'),
            back: t('museum:exhibitionBack'),
            close: t('common:close'),
            open: t('museum:exhibitionOpen'),
          }}
          onOpenChange={(index) => {
            detailOpen.current = index !== null
          }}
          action={
            mine ? (
              <button
                type="button"
                className="cursor-pointer rounded-full border-0 bg-foreground px-5 py-2.5 text-sm font-medium text-background shadow-sm outline-none transition-[transform,box-shadow] hover:-translate-y-px hover:shadow-md focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background motion-reduce:transition-none"
                onClick={() => navigate('/museum')}
              >
                {t('museum:exhibitionCards')}
              </button>
            ) : null
          }
        />
      ) : null}
    </div>
  )
}
