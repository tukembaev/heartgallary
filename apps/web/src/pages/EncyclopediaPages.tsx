import { Button, CollectionMeter, Modal, TextField } from '@heartgallery/ui'
import { useEffect, useRef, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { useTranslation } from 'react-i18next'
import { Link, useNavigate, useParams } from 'react-router-dom'

import { api } from '../api/client'
import { ApiError } from '../api/errors'
import type { ArtworkBeacon, EncyclopediaArtist, EncyclopediaArtwork, EncyclopediaGenre } from '../api/types'
import { ArtworkViewer } from '../components/ArtworkViewer'
import { Failure, Notice, Page, Section, usePageTitle } from '../components/Chrome'
import { artworkAlt, MISSING_IMAGE, safeHttpUrl } from '../lib/present'

function beaconKey(id: string): string {
  return `hg-beacons:${id}`
}

function readLocalBeacons(id: string): ArtworkBeacon[] {
  try {
    const raw = localStorage.getItem(beaconKey(id))
    const parsed: unknown = raw ? JSON.parse(raw) : []
    if (!Array.isArray(parsed)) return []
    return parsed.flatMap((item) => {
      if (!item || typeof item !== 'object') return []
      const row = item as Record<string, unknown>
      const beaconId = typeof row.id === 'string' ? row.id : ''
      const text = typeof row.text === 'string' ? row.text.trim() : ''
      const x = typeof row.x === 'number' ? row.x : Number.NaN
      const y = typeof row.y === 'number' ? row.y : Number.NaN
      if (!beaconId || !text || x < 0 || x > 1 || y < 0 || y > 1) return []
      return [{ id: beaconId, text, x, y }]
    })
  } catch {
    return []
  }
}

function writeLocalBeacons(id: string, beacons: ArtworkBeacon[]) {
  localStorage.setItem(beaconKey(id), JSON.stringify(beacons))
}

function paragraphs(text: string | null): string[] {
  if (!text) return []
  return text
    .split(/\n{2,}/)
    .map((part) => part.trim())
    .filter((part) => part.length > 0)
}

export function ArtworkPage() {
  const { id = '' } = useParams()
  const { t } = useTranslation(['encyclopedia', 'common'])
  const [artwork, setArtwork] = useState<EncyclopediaArtwork | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<unknown>(null)
  const [tick, setTick] = useState(0)
  const [reportOpen, setReportOpen] = useState(false)
  const [message, setMessage] = useState('')
  const [reportError, setReportError] = useState('')
  const [reportSent, setReportSent] = useState(false)
  const [pending, setPending] = useState(false)
  const [beacons, setBeacons] = useState<ArtworkBeacon[]>([])
  const serverBeacons = useRef(false)
  const navigate = useNavigate()

  useEffect(() => {
    let live = true
    setLoading(true)
    void api.getArtwork(id).then(
      (next) => {
        if (!live) return
        setArtwork(next)
        setError(null)
        setLoading(false)
      },
      (caught: unknown) => {
        if (!live) return
        setArtwork(null)
        setError(caught)
        setLoading(false)
      },
    )
    return () => {
      live = false
    }
  }, [id, tick])

  useEffect(() => {
    if (!artwork) return
    serverBeacons.current = artwork.beaconsFromServer
    setBeacons(artwork.beaconsFromServer ? artwork.beacons : readLocalBeacons(artwork.id))
  }, [artwork])

  useEffect(() => {
    const previous = document.body.style.overflow
    document.body.style.overflow = 'hidden'
    const shell = document.querySelector('.shell')
    if (shell instanceof HTMLElement) shell.inert = true
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || reportOpen || event.defaultPrevented) return
      navigate(-1)
    }
    window.addEventListener('keydown', onKey)
    return () => {
      document.body.style.overflow = previous
      if (shell instanceof HTMLElement) shell.inert = false
      window.removeEventListener('keydown', onKey)
    }
  }, [navigate, reportOpen])

  async function sendReport() {
    const text = message.trim()
    if (!text) {
      setReportError(t('encyclopedia:reportNeed'))
      return
    }
    setPending(true)
    setReportError('')
    try {
      await api.createReport({ artwork_id: id, message: text })
      setReportSent(true)
      setReportOpen(false)
      setMessage('')
    } catch (caught) {
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  function closeStage() {
    navigate(-1)
  }

  async function createBeacon(point: { x: number; y: number; text: string }) {
    try {
      const saved = await api.createBeacon(id, point)
      setBeacons((items) => [...items, saved])
    } catch (caught) {
      const offline =
        caught instanceof ApiError &&
        (caught.status === 0 || caught.status === 401 || caught.status === 403 || caught.status === 404 || caught.status === 501)
      if (!offline) return
      const saved: ArtworkBeacon = { id: crypto.randomUUID(), ...point }
      setBeacons((items) => {
        const next = [...items, saved]
        writeLocalBeacons(id, next)
        return next
      })
    }
  }

  async function removeBeacon(beaconId: string) {
    setBeacons((items) => {
      const next = items.filter((item) => item.id !== beaconId)
      if (!serverBeacons.current) writeLocalBeacons(id, next)
      return next
    })
    if (!serverBeacons.current) return
    try {
      await api.deleteBeacon(id, beaconId)
    } catch (caught) {
      if (caught instanceof ApiError && (caught.status === 404 || caught.status === 0)) return
      setTick((value) => value + 1)
    }
  }

  const title = artwork?.title || t('encyclopedia:artworkFallback')
  const source = safeHttpUrl(artwork?.sourceUrl)
  usePageTitle(t('encyclopedia:artworkTitle', { title }))

  const specs: { key: string; label: string; value: ReactNode }[] = []
  if (artwork?.genreName) {
    specs.push({
      key: 'genre',
      label: t('encyclopedia:byGenre'),
      value: artwork.genreId ? (
        <Link className="textLink" to={`/encyclopedia/genre/${artwork.genreId}`}>
          {artwork.genreName}
        </Link>
      ) : (
        artwork.genreName
      ),
    })
  }
  if (artwork?.medium) specs.push({ key: 'medium', label: t('encyclopedia:medium'), value: artwork.medium })
  if (artwork?.dimensions) specs.push({ key: 'dimensions', label: t('encyclopedia:dimensions'), value: artwork.dimensions })
  if (artwork?.museum) specs.push({ key: 'museum', label: t('common:museum'), value: artwork.museum })
  if (artwork?.license) specs.push({ key: 'license', label: t('common:license'), value: artwork.license })
  if (source) {
    specs.push({
      key: 'source',
      label: t('common:source'),
      value: (
        <a className="textLink" href={source} target="_blank" rel="noreferrer">
          {new URL(source).host.replace(/^www\./, '')}
        </a>
      ),
    })
  }

  const copy = artwork ? (
    <div className="galleryCopy">
      <h1>{title}</h1>
      <p className="galleryByline">
        {artwork.artistId ? (
          <Link to={`/encyclopedia/artist/${artwork.artistId}`}>{artwork.artist || t('common:artistUnknown')}</Link>
        ) : (
          <span>{artwork.artist || t('common:artistUnknown')}</span>
        )}
        <span aria-hidden="true">·</span>
        <span>{artwork.year || t('common:yearUnknown')}</span>
      </p>
      <p className="galleryRarity" data-rarity={artwork.rarity}>
        {t(`common:rarity.${artwork.rarity}`)}
      </p>
      {artwork.owned !== null ? (
        <p className="galleryOwned" data-owned={artwork.owned ? 'true' : 'false'}>
          {artwork.owned ? t('common:owned') : t('common:unowned')}
        </p>
      ) : null}
      {specs.map((row) => (
        <p key={row.key} className="galleryLine">
          <span>{row.label}</span>
          {row.value}
        </p>
      ))}
      {paragraphs(artwork.description).map((part) => (
        <p key={part} className="galleryProse">
          {part}
        </p>
      ))}
      {artwork.look.map((item) => (
        <p key={item} className="galleryLine">
          {item}
        </p>
      ))}
      {artwork.facts.map((item) => (
        <p key={item} className="galleryLine">
          {item}
        </p>
      ))}
      {artwork.similar.map((item) => (
        <Link key={item.id} className="galleryLine" to={`/encyclopedia/artwork/${item.id}`}>
          {item.title}
        </Link>
      ))}
      <button type="button" className="galleryReport" onClick={() => setReportOpen(true)}>
        {t('encyclopedia:report')}
      </button>
      {reportSent ? <p className="galleryOwned">{t('encyclopedia:reportSent')}</p> : null}
    </div>
  ) : null

  return createPortal(
    <div className="galleryVeil" role="dialog" aria-modal="true" aria-label={title} aria-busy={loading || undefined}>
      <button type="button" className="galleryClose" onClick={closeStage} autoFocus>
        {t('common:close')}
      </button>
      {loading ? <p className="galleryStatus">{t('common:loading')}</p> : null}
      {error ? <Failure error={error} onRetry={() => setTick((value) => value + 1)} /> : null}
      {!loading && !error && !artwork ? <p className="galleryStatus">{t('encyclopedia:missing')}</p> : null}
      {artwork ? (
        <ArtworkViewer
          src={artwork.imageUrl || MISSING_IMAGE}
          alt={artworkAlt(artwork, (values) => t('common:artworkAlt', values)) || t('common:missingImage')}
          beacons={beacons}
          onCreate={(point) => void createBeacon(point)}
          onRemove={(beaconId) => void removeBeacon(beaconId)}
        />
      ) : null}
      {copy}
      <Modal
        open={reportOpen}
        title={t('encyclopedia:reportTitle')}
        closeLabel={t('common:close')}
        onClose={() => setReportOpen(false)}
      >
        <form
          className="stack"
          onSubmit={(event) => {
            event.preventDefault()
            void sendReport()
          }}
        >
          <TextField
            label={t('encyclopedia:reportLabel')}
            hint={t('encyclopedia:reportHint')}
            value={message}
            onChange={setMessage}
            name="report"
            error={reportError || undefined}
          />
          <Button type="submit" disabled={pending}>
            {t('encyclopedia:reportSend')}
          </Button>
        </form>
      </Modal>
    </div>,
    document.body,
  )
}

export function ArtistPage() {
  const { id = '' } = useParams()
  const { t } = useTranslation(['encyclopedia', 'common'])
  const [artist, setArtist] = useState<EncyclopediaArtist | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<unknown>(null)
  const [tick, setTick] = useState(0)

  useEffect(() => {
    let live = true
    setLoading(true)
    void api.getArtist(id).then(
      (next) => {
        if (!live) return
        setArtist(next)
        setError(null)
        setLoading(false)
      },
      (caught: unknown) => {
        if (!live) return
        setError(caught)
        setLoading(false)
      },
    )
    return () => {
      live = false
    }
  }, [id, tick])

  const name = artist?.name || t('encyclopedia:artistFallback')

  return (
    <Page title={t('encyclopedia:artistTitle', { name })} lead={t('encyclopedia:artistLead')} busy={loading}>
      {loading ? <Notice kind="loading">{t('common:loading')}</Notice> : null}
      {error ? <Failure error={error} onRetry={() => setTick((value) => value + 1)} /> : null}
      {artist ? (
        <div className="stack">
          {artist.birth || artist.death ? (
            <p>{t('encyclopedia:life', { birth: artist.birth ?? '…', death: artist.death ?? '…' })}</p>
          ) : null}
          {paragraphs(artist.bio).map((part) => (
            <p key={part} className="copy">
              {part}
            </p>
          ))}
          {artist.genres.length > 0 ? (
            <Section title={t('encyclopedia:genres')}>
              <ul className="plain">
                {artist.genres.map((genre) => (
                  <li key={genre.id}>
                    <Link className="textLink" to={`/encyclopedia/genre/${genre.id}`}>
                      {genre.name}
                    </Link>
                  </li>
                ))}
              </ul>
            </Section>
          ) : null}
          <Section title={t('encyclopedia:works')}>
            {artist.artworks.length === 0 ? <Notice kind="empty">{t('encyclopedia:missing')}</Notice> : null}
            <WorkLinks artworks={artist.artworks} />
          </Section>
          {artist.related.length > 0 ? (
            <Section title={t('encyclopedia:related')}>
              <ul className="plain">
                {artist.related.map((person) => (
                  <li key={person.id}>
                    <Link className="textLink" to={`/encyclopedia/artist/${person.id}`}>
                      {person.name}
                    </Link>
                  </li>
                ))}
              </ul>
            </Section>
          ) : null}
        </div>
      ) : null}
    </Page>
  )
}

export function GenrePage() {
  const { id = '' } = useParams()
  const { t } = useTranslation(['encyclopedia', 'collection', 'common'])
  const [genre, setGenre] = useState<EncyclopediaGenre | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<unknown>(null)
  const [tick, setTick] = useState(0)

  useEffect(() => {
    let live = true
    setLoading(true)
    void api.getGenre(id).then(
      (next) => {
        if (!live) return
        setGenre(next)
        setError(null)
        setLoading(false)
      },
      (caught: unknown) => {
        if (!live) return
        setError(caught)
        setLoading(false)
      },
    )
    return () => {
      live = false
    }
  }, [id, tick])

  const name = genre?.name || t('encyclopedia:genreFallback')

  return (
    <Page title={t('encyclopedia:genreTitle', { name })} lead={t('encyclopedia:genreLead')} busy={loading}>
      {loading ? <Notice kind="loading">{t('common:loading')}</Notice> : null}
      {error ? <Failure error={error} onRetry={() => setTick((value) => value + 1)} /> : null}
      {genre ? (
        <div className="stack">
          {genre.owned !== null && genre.total !== null ? (
            <CollectionMeter label={t('collection:ownedMeter', { name: genre.name })} value={genre.owned} total={genre.total} />
          ) : null}
          {genre.era ? (
            <p>
              {t('encyclopedia:era')}: {genre.era}
            </p>
          ) : null}
          {paragraphs(genre.description).map((part) => (
            <p key={part} className="copy">
              {part}
            </p>
          ))}
          {genre.traits.length > 0 ? (
            <Section title={t('encyclopedia:traits')}>
              <ul className="plain">
                {genre.traits.map((trait) => (
                  <li key={trait}>{trait}</li>
                ))}
              </ul>
            </Section>
          ) : null}
          {genre.authors.length > 0 ? (
            <Section title={t('encyclopedia:authors')}>
              <ul className="plain">
                {genre.authors.map((author) => (
                  <li key={author.id}>
                    <Link className="textLink" to={`/encyclopedia/artist/${author.id}`}>
                      {author.name}
                    </Link>
                  </li>
                ))}
              </ul>
            </Section>
          ) : null}
          <Section title={t('encyclopedia:works')}>
            <WorkLinks artworks={genre.artworks} />
          </Section>
        </div>
      ) : null}
    </Page>
  )
}

function WorkLinks({ artworks }: { artworks: { id: string; title: string; owned: boolean | null }[] }) {
  const { t } = useTranslation('common')
  return (
    <ul className="plain">
      {artworks.map((artwork) => (
        <li key={artwork.id}>
          <Link className="textLink" to={`/encyclopedia/artwork/${artwork.id}`}>
            {artwork.title}
          </Link>
          <span className="note">{artwork.owned ? t('owned') : t('unowned')}</span>
        </li>
      ))}
    </ul>
  )
}
