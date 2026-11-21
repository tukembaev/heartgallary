import { Button, CollectionMeter, Modal, TextField } from '@heartgallery/ui'
import { useEffect, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { useTranslation } from 'react-i18next'
import { Link, useNavigate, useParams } from 'react-router-dom'

import { api } from '../api/client'
import type { ArtworkNote, EncyclopediaArtist, EncyclopediaArtwork, EncyclopediaGenre } from '../api/types'
import { ArtworkViewer } from '../components/ArtworkViewer'
import { Failure, Notice, Page, Section, usePageTitle } from '../components/Chrome'
import { cardStyle } from '../lib/cardStyle'
import { AuthorPortrait, portraitFor } from '../lib/portrait'
import { artworkAlt, MISSING_IMAGE, safeHttpUrl } from '../lib/present'

type StageMode = 'split' | 'picture' | 'read'

function paragraphs(text: string | null): string[] {
  if (!text) return []
  return text
    .split(/\n{2,}/)
    .map((part) => part.trim())
    .filter((part) => part.length > 0)
}

function tagRank(kind: string): number {
  if (kind === 'era') return 0
  if (kind === 'region') return 1
  return 2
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
  const [notes, setNotes] = useState<ArtworkNote[]>([])
  const [comment, setComment] = useState('')
  const [commentError, setCommentError] = useState('')
  const [stage, setStage] = useState<StageMode>('split')
  const [author, setAuthor] = useState<EncyclopediaArtist | null>(null)
  const [portrait, setPortrait] = useState<string | null>(null)
  const [genreDetail, setGenreDetail] = useState<EncyclopediaGenre | null>(null)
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

  const tier = artwork?.access?.tier ?? (artwork ? 'full' : null)
  const teaser = tier === 'teaser'
  const basic = tier === 'basic'
  const collected = artwork?.owned === true

  useEffect(() => {
    if (!artwork || teaser) {
      setNotes([])
      return
    }
    let live = true
    void api.listNotes(artwork.id).then(
      (next) => {
        if (live) setNotes(next)
      },
      () => {
        if (live) setNotes([])
      },
    )
    return () => {
      live = false
    }
  }, [artwork, teaser])

  useEffect(() => {
    setStage('split')
    setAuthor(null)
    setPortrait(null)
    setGenreDetail(null)
  }, [id])

  useEffect(() => {
    if (stage !== 'read' || !artwork) return
    let live = true
    if (artwork.artistId) {
      void api.getArtist(artwork.artistId).then(
        (next) => {
          if (live) setAuthor(next)
        },
        () => undefined,
      )
    }
    if (artwork.genreId) {
      void api.getGenre(artwork.genreId).then(
        (next) => {
          if (live) setGenreDetail(next)
        },
        () => undefined,
      )
    }
    return () => {
      live = false
    }
  }, [stage, artwork])

  useEffect(() => {
    const qid = author?.qid
    if (!qid) {
      setPortrait(null)
      return
    }
    let live = true
    void portraitFor(qid).then((next) => {
      if (live) setPortrait(next)
    })
    return () => {
      live = false
    }
  }, [author])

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

  function chooseStage(next: StageMode) {
    if (next === 'read' && artwork?.owned !== true) return
    setStage(next)
    document.querySelector('.galleryVeil')?.scrollTo(0, 0)
  }

  async function createMarker(point: { x: number; y: number; text: string }) {
    const saved = await api.createNote(id, { kind: 'marker', x: point.x, y: point.y, body: point.text })
    setNotes((items) => [...items, saved])
  }

  async function removeNote(noteId: string) {
    await api.deleteNote(id, noteId)
    setNotes((items) => items.filter((item) => item.id !== noteId))
  }

  async function sendComment() {
    const body = comment.trim()
    if (!body) {
      setCommentError(t('encyclopedia:commentNeed'))
      return
    }
    setCommentError('')
    const saved = await api.createNote(id, { kind: 'comment', body })
    setNotes((items) => [...items, saved])
    setComment('')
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
      <h1 data-style={cardStyle(artwork.genreSlug)}>{title}</h1>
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
      {teaser ? null : paragraphs(artwork.description).map((part) => (
        <p key={part} className="galleryProse">
          {part}
        </p>
      ))}
      {basic && artwork.access?.hint === 'depth_locked' ? (
        <p className="galleryLine">
          {t('encyclopedia:depthLocked', {
            required: artwork.access.requiredLevel,
            current: artwork.access.currentLevel,
          })}
        </p>
      ) : null}
      {!basic && !teaser
        ? artwork.look.map((item) => (
            <p key={item} className="galleryLine">
              {item}
            </p>
          ))
        : null}
      {!basic && !teaser
        ? artwork.facts.map((item) => (
            <p key={item} className="galleryLine">
              {item}
            </p>
          ))
        : null}
      {!basic && !teaser
        ? artwork.similar.map((item) => (
            <Link key={item.id} className="galleryLine" to={`/encyclopedia/artwork/${item.id}`}>
              {item.title}
            </Link>
          ))
        : null}
      <button type="button" className="galleryReport" onClick={() => setReportOpen(true)}>
        {t('encyclopedia:report')}
      </button>
      {reportSent ? <p className="galleryOwned">{t('encyclopedia:reportSent')}</p> : null}
    </div>
  ) : null

  const story = teaser ? [] : paragraphs(artwork?.description ?? null).filter((part) => !part.startsWith('Автор —'))
  const markers = notes.flatMap((note) =>
    note.kind === 'marker' && note.x !== null && note.y !== null ? [{ id: note.id, x: note.x, y: note.y, text: note.body }] : [],
  )
  const comments = notes.filter((note) => note.kind === 'comment')
  const aliases = (artwork?.aliases ?? []).filter(
    (name) => name.localeCompare(title, undefined, { sensitivity: 'accent' }) !== 0,
  )
  const tags = [...(artwork?.tags ?? [])].sort((left, right) => tagRank(left.kind) - tagRank(right.kind))
  const popular = [...(author?.artworks ?? [])]
    .sort((left, right) => (right.fame ?? -1) - (left.fame ?? -1))
    .slice(0, 4)
  const authorName = author?.name || artwork?.artist || t('common:artistUnknown')

  const essay = artwork ? (
    <article className="galleryEssay">
      <div className="galleryDossier">
        <div className="galleryDossierMain">
          <h1 data-style={cardStyle(artwork.genreSlug)}>{title}</h1>
          <p className="galleryByline">
            {artwork.artistId ? (
              <Link to={`/encyclopedia/artist/${artwork.artistId}`}>{artwork.artist || t('common:artistUnknown')}</Link>
            ) : (
              <span>{artwork.artist || t('common:artistUnknown')}</span>
            )}
            <span aria-hidden="true">·</span>
            <span>{artwork.year || t('common:yearUnknown')}</span>
          </p>
          {!basic && tags.length > 0 ? <p className="galleryTags">{tags.map((tag) => tag.name).join(' · ')}</p> : null}
          <p className="galleryRarity" data-rarity={artwork.rarity}>
            {t(`common:rarity.${artwork.rarity}`)}
          </p>
          {artwork.owned !== null ? (
            <p className="galleryOwned" data-owned={artwork.owned ? 'true' : 'false'}>
              {artwork.owned ? t('common:owned') : t('common:unowned')}
            </p>
          ) : null}
          <section>
            <h2 className="galleryChapter">{t('encyclopedia:paintingSection')}</h2>
            {story.map((part) => (
              <p key={part} className="galleryProse">
                {part}
              </p>
            ))}
            {specs.map((row) => (
              <p key={row.key} className="galleryLine">
                <span>{row.label}</span>
                {row.value}
              </p>
            ))}
          </section>
          {!basic && aliases.length > 0 ? (
            <section>
              <h2 className="galleryChapter">{t('encyclopedia:otherTitles')}</h2>
              {aliases.map((name) => (
                <p key={name} className="galleryLine">
                  {name}
                </p>
              ))}
            </section>
          ) : null}
          {!basic && artwork.look.length > 0 ? (
            <section>
              <h2 className="galleryChapter">{t('encyclopedia:look')}</h2>
              {artwork.look.map((item) => (
                <p key={item} className="galleryProse">
                  {item}
                </p>
              ))}
            </section>
          ) : null}
          {!basic && artwork.facts.length > 0 ? (
            <section>
              <h2 className="galleryChapter">{t('encyclopedia:facts')}</h2>
              {artwork.facts.map((item) => (
                <p key={item} className="galleryProse">
                  {item}
                </p>
              ))}
            </section>
          ) : null}
          {!basic && artwork.genreId ? (
            <section>
              <h2 className="galleryChapter">{t('encyclopedia:howToLook')}</h2>
              {!genreDetail ? <p className="galleryWait">{t('common:loading')}</p> : null}
              {genreDetail ? (
                <p className="galleryByline">
                  <Link to={`/encyclopedia/genre/${genreDetail.id}`}>{genreDetail.name}</Link>
                  {genreDetail.era ? (
                    <>
                      <span aria-hidden="true">·</span>
                      <span>{genreDetail.era}</span>
                    </>
                  ) : null}
                </p>
              ) : null}
              {paragraphs(genreDetail?.description ?? null).map((part) => (
                <p key={part} className="galleryProse">
                  {part}
                </p>
              ))}
              {genreDetail && genreDetail.traits.length > 0 ? (
                <ul className="galleryTraits">
                  {genreDetail.traits.map((trait) => (
                    <li key={trait}>{trait}</li>
                  ))}
                </ul>
              ) : null}
            </section>
          ) : null}
          {!basic && artwork.similar.length > 0 ? (
            <section>
              <h2 className="galleryChapter">{t('encyclopedia:similar')}</h2>
              <ul className="galleryWorks">
                {artwork.similar.map((item) => (
                  <li key={item.id}>
                    <Link to={`/encyclopedia/artwork/${item.id}`}>{item.title}</Link>
                  </li>
                ))}
              </ul>
            </section>
          ) : null}
          <button type="button" className="galleryReport" onClick={() => setReportOpen(true)}>
            {t('encyclopedia:report')}
          </button>
          {reportSent ? <p className="galleryOwned">{t('encyclopedia:reportSent')}</p> : null}
        </div>
        {artwork.artistId ? (
          <aside className="galleryAuthor" aria-label={t('encyclopedia:authorSection')}>
            {!author ? <p className="galleryWait">{t('common:loading')}</p> : null}
            {author ? (
              <>
                <AuthorPortrait src={portrait} name={authorName} />
                <h2 className="galleryAuthorName">
                  <Link to={`/encyclopedia/artist/${author.id}`}>{author.name}</Link>
                </h2>
                {paragraphs(author.bio).length > 0 ? (
                  paragraphs(author.bio).map((part) => (
                    <p key={part} className="galleryProse">
                      {part}
                    </p>
                  ))
                ) : author.birth || author.death ? (
                  <p className="galleryProse">{t('encyclopedia:life', { birth: author.birth ?? '…', death: author.death ?? '…' })}</p>
                ) : null}
                {popular.length > 0 ? (
                  <>
                    <h3 className="galleryChapter">{t('encyclopedia:popularWorks')}</h3>
                    <div className="galleryAuthorWorks">
                      {popular.map((item) => (
                        <Link key={item.id} to={`/encyclopedia/artwork/${item.id}`} data-current={item.id === artwork.id ? 'true' : 'false'}>
                          <img src={item.imageUrl || MISSING_IMAGE} alt="" />
                          <span>{item.title}</span>
                        </Link>
                      ))}
                    </div>
                  </>
                ) : null}
              </>
            ) : null}
          </aside>
        ) : null}
      </div>
    </article>
  ) : null

  const stages = [
    ['split', 'stageSplit'],
    ['picture', 'stagePicture'],
    ['read', 'stageRead'],
  ] as const

  return createPortal(
    <div
      className="galleryVeil"
      data-stage={artwork ? stage : undefined}
      role="dialog"
      aria-modal="true"
      aria-label={title}
      aria-busy={loading || undefined}
    >
      <button type="button" className="galleryClose" onClick={closeStage} autoFocus>
        {t('common:close')}
      </button>
      {artwork ? (
        <div className="galleryStageSwitch" role="radiogroup" aria-label={t('encyclopedia:stageLabel')}>
          {stages.map(([mode, label]) => {
            const locked = mode === 'read' && !collected
            return (
              <button
                key={mode}
                type="button"
                role="radio"
                aria-checked={!locked && stage === mode}
                aria-disabled={locked || undefined}
                aria-describedby={locked ? 'stage-read-lock' : undefined}
                onClick={() => {
                  if (locked) return
                  chooseStage(mode)
                }}
              >
                {locked ? (
                  <svg className="galleryStageLock" viewBox="0 0 16 16" aria-hidden="true">
                    <rect x="3.1" y="7" width="9.8" height="6.6" rx="1.2" fill="none" stroke="currentColor" strokeWidth="1.4" />
                    <path d="M5.2 7V5.1a2.8 2.8 0 0 1 5.6 0V7" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
                  </svg>
                ) : null}
                {t(`encyclopedia:${label}`)}
                {locked ? (
                  <span id="stage-read-lock" className="galleryStageTip" role="tooltip">
                    {t('encyclopedia:stageReadLocked')}
                  </span>
                ) : null}
              </button>
            )
          })}
        </div>
      ) : null}
      {loading ? <p className="galleryStatus">{t('common:loading')}</p> : null}
      {error ? <Failure error={error} onRetry={() => setTick((value) => value + 1)} /> : null}
      {!loading && !error && !artwork ? <p className="galleryStatus">{t('encyclopedia:missing')}</p> : null}
      {artwork ? (
        <ArtworkViewer
          src={artwork.imageUrl || MISSING_IMAGE}
          alt={artworkAlt(artwork, (values) => t('common:artworkAlt', values)) || t('common:missingImage')}
          beacons={markers}
          tools={collected}
          onCreate={(point) => void createMarker(point)}
          onRemove={(noteId) => void removeNote(noteId)}
        />
      ) : null}
      {stage === 'picture' || !artwork ? null : stage === 'read' && collected ? essay : copy}
      {artwork && !teaser ? (
        <section className="galleryCopy">
          <h2 className="galleryChapter">{t('encyclopedia:notesTitle')}</h2>
          {comments.length === 0 ? <p className="galleryLine">{t('encyclopedia:commentHint')}</p> : null}
          {comments.map((note) => (
            <p key={note.id} className="galleryProse">
              {note.body}{' '}
              <button type="button" onClick={() => void removeNote(note.id)}>
                {t('encyclopedia:noteRemove')}
              </button>
            </p>
          ))}
          <form
            className="stack"
            onSubmit={(event) => {
              event.preventDefault()
              void sendComment()
            }}
          >
            <TextField
              label={t('encyclopedia:commentLabel')}
              value={comment}
              onChange={setComment}
              name="note"
              error={commentError || undefined}
            />
            <Button type="submit">{t('encyclopedia:commentSend')}</Button>
          </form>
        </section>
      ) : null}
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
          {genre.opened !== null && genre.total !== null ? (
            <p className="note">
              {t('encyclopedia:openedLine', { opened: genre.opened, total: genre.total })}
            </p>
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
