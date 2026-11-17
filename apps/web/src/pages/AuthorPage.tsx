import { useEffect, useMemo, useState } from 'react'
import { createPortal } from 'react-dom'
import { useTranslation } from 'react-i18next'
import { Link, useNavigate, useParams } from 'react-router-dom'

import { api } from '../api/client'
import { ApiError } from '../api/errors'
import type { Artwork, EncyclopediaArtist } from '../api/types'
import { ArtworkPlate } from '../components/ArtworkPlate'
import { Failure, usePageTitle } from '../components/Chrome'
import type { AuthorStudy, StudyPerson } from '../lib/authorStudy'
import { authorStudy } from '../lib/authorStudy'
import { cardStyle } from '../lib/cardStyle'
import { AuthorPortrait, portraitFor } from '../lib/portrait.tsx'

type WorkFilter = 'all' | 'owned' | 'missing'
type WorkSort = 'year' | 'fame'

function paragraphs(text: string | null): string[] {
  if (!text) return []
  return text
    .split(/\n{2,}/)
    .map((part) => part.trim())
    .filter((part) => part.length > 0)
}

function yearsOf(birth: string | null, death: string | null, life: (birth: string, death: string) => string, born: (year: string) => string) {
  if (birth && death) return life(birth, death)
  if (birth) return born(birth)
  if (death) return death
  return ''
}

function workSpan(artworks: Artwork[]): string {
  const years = artworks.flatMap((work) => {
    const match = work.year.match(/\d{3,4}/g)
    return match ? match.map((year) => Number(year)) : []
  })
  if (years.length === 0) return ''
  const earliest = Math.min(...years)
  const latest = Math.max(...years)
  return earliest === latest ? String(earliest) : `${earliest}–${latest}`
}

function usePortrait(qid: string | null) {
  const [src, setSrc] = useState<string | null>(null)
  useEffect(() => {
    if (!qid || !/^Q\d+$/.test(qid)) {
      setSrc(null)
      return
    }
    let live = true
    void portraitFor(qid).then((next) => {
      if (live) setSrc(next)
    })
    return () => {
      live = false
    }
  }, [qid])
  return src
}

export function ArtistPage() {
  const { id = '' } = useParams()
  const { t } = useTranslation(['encyclopedia', 'common'])
  const navigate = useNavigate()
  const [artist, setArtist] = useState<EncyclopediaArtist | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<unknown>(null)
  const [tick, setTick] = useState(0)
  const [study, setStudy] = useState<AuthorStudy | null>(null)
  const [favorite, setFavorite] = useState(false)
  const [favoritePending, setFavoritePending] = useState(false)
  const [favoriteError, setFavoriteError] = useState('')
  const [filter, setFilter] = useState<WorkFilter>('all')
  const [sort, setSort] = useState<WorkSort>('year')

  useEffect(() => {
    let live = true
    setLoading(true)
    setArtist(null)
    setStudy(null)
    setFavoriteError('')
    void api.getArtist(id).then(
      (next) => {
        if (!live) return
        setArtist(next)
        setFavorite(next.favorite)
        setError(null)
        setLoading(false)
      },
      (caught: unknown) => {
        if (!live) return
        setArtist(null)
        setError(caught)
        setLoading(false)
      },
    )
    return () => {
      live = false
    }
  }, [id, tick])

  useEffect(() => {
    const qid = artist?.qid
    if (!qid) {
      setStudy(null)
      return
    }
    let live = true
    void authorStudy(qid).then((next) => {
      if (live) setStudy(next)
    })
    return () => {
      live = false
    }
  }, [artist])

  useEffect(() => {
    const previous = document.body.style.overflow
    document.body.style.overflow = 'hidden'
    const shell = document.querySelector('.shell')
    if (shell instanceof HTMLElement) shell.inert = true
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && !event.defaultPrevented) navigate(-1)
    }
    window.addEventListener('keydown', onKey)
    return () => {
      document.body.style.overflow = previous
      if (shell instanceof HTMLElement) shell.inert = false
      window.removeEventListener('keydown', onKey)
    }
  }, [navigate])

  const name = artist?.name || t('encyclopedia:artistFallback')
  usePageTitle(t('encyclopedia:artistTitle', { name }))

  const shown = useMemo(() => {
    const works = artist?.artworks ?? []
    const picked = works.filter((work) => {
      if (filter === 'owned') return work.owned === true
      if (filter === 'missing') return work.owned !== true
      return true
    })
    if (sort === 'fame') {
      return [...picked].sort((left, right) => (right.fame ?? -1) - (left.fame ?? -1) || left.title.localeCompare(right.title, 'ru'))
    }
    return picked
  }, [artist, filter, sort])

  async function toggleFavorite() {
    if (!artist || favoritePending) return
    const next = !favorite
    setFavorite(next)
    setFavoritePending(true)
    setFavoriteError('')
    try {
      await api.setFavoriteArtist(artist.id, next)
    } catch (caught) {
      setFavorite(!next)
      setFavoriteError(caught instanceof ApiError && caught.status === 401 ? t('common:unauthorized') : t('common:error'))
    } finally {
      setFavoritePending(false)
    }
  }

  const life = artist
    ? yearsOf(
        artist.birth,
        artist.death,
        (birth, death) => t('encyclopedia:life', { birth, death }),
        (year) => t('encyclopedia:born', { year }),
      )
    : ''
  const english = artist?.nameEn && artist.nameEn.localeCompare(artist.name, undefined, { sensitivity: 'accent' }) !== 0 ? artist.nameEn : ''
  const span = workSpan(artist?.artworks ?? [])
  const ownedCount = artist?.artworks.filter((work) => work.owned).length ?? artist?.owned ?? 0
  const openedCount = artist?.artworks.length ?? artist?.opened ?? 0
  const places = [
    study?.birthPlace ? { key: 'born', label: t('encyclopedia:bornIn'), value: study.birthPlace } : null,
    study?.deathPlace ? { key: 'died', label: t('encyclopedia:diedIn'), value: study.deathPlace } : null,
    study && study.citizenship.length > 0
      ? { key: 'citizen', label: t('encyclopedia:citizenship'), value: study.citizenship.join(' · ') }
      : null,
  ].flatMap((row) => (row ? [row] : []))
  const studyVisible =
    (study?.movements.length ?? 0) > 0 ||
    places.length > 0 ||
    (study?.occupations.length ?? 0) > 0 ||
    (artist?.museums.length ?? 0) > 0 ||
    span.length > 0

  const filters = [
    ['all', 'worksAll', artist?.artworks.length ?? 0],
    ['owned', 'worksOwned', ownedCount],
    ['missing', 'worksMissing', Math.max(0, openedCount - ownedCount)],
  ] as const

  return createPortal(
    <div className="galleryVeil authorVeil" data-stage="read" role="dialog" aria-modal="true" aria-label={name} aria-busy={loading || undefined}>
      <button type="button" className="galleryClose" onClick={() => navigate(-1)} autoFocus>
        {t('common:close')}
      </button>
      {loading ? <p className="galleryStatus">{t('common:loading')}</p> : null}
      {error ? <Failure error={error} onRetry={() => setTick((value) => value + 1)} /> : null}
      {!loading && !error && !artist ? <p className="galleryStatus">{t('encyclopedia:missing')}</p> : null}
      {artist ? (
        <article className="galleryEssay">
          <header className="authorHero">
            <AuthorPortrait src={study?.portrait ?? null} name={name} />
            <div className="authorHeroCopy">
              <h1 data-style={cardStyle(artist.genres[0]?.slug)}>{name}</h1>
              {english || life ? (
                <p className="galleryByline">
                  {english ? <span>{english}</span> : null}
                  {english && life ? <span aria-hidden="true">·</span> : null}
                  {life ? <span>{life}</span> : null}
                </p>
              ) : null}
              {artist.genres.length > 0 ? (
                <p className="galleryTags">
                  {artist.genres.map((genre, index) => (
                    <span key={genre.id}>
                      {index > 0 ? ' · ' : null}
                      <Link to={`/encyclopedia/genre/${genre.slug || genre.id}`}>{genre.name}</Link>
                    </span>
                  ))}
                </p>
              ) : null}
              {openedCount > 0 ? (
                <p className="galleryOwned" data-owned={ownedCount > 0 ? 'true' : 'false'}>
                  {t('encyclopedia:collected', { owned: ownedCount, opened: openedCount })}
                </p>
              ) : null}
              <button
                type="button"
                className="authorFavorite"
                aria-pressed={favorite}
                disabled={favoritePending}
                onClick={() => void toggleFavorite()}
              >
                {favorite ? t('encyclopedia:favoriteOn') : t('encyclopedia:favoriteAdd')}
              </button>
              {favoriteError ? <p className="galleryWait">{favoriteError}</p> : null}
            </div>
          </header>

          {paragraphs(artist.bio).map((part) => (
            <p key={part} className="galleryProse">
              {part}
            </p>
          ))}

          {studyVisible ? (
            <section>
              <h2 className="galleryChapter">{t('encyclopedia:studySection')}</h2>
              {study && study.movements.length > 0 ? (
                <p className="galleryLine">
                  <span>{t('encyclopedia:movements')}</span>
                  {study.movements.join(' · ')}
                </p>
              ) : null}
              {study && study.occupations.length > 0 ? (
                <p className="galleryLine">
                  <span>{t('encyclopedia:occupations')}</span>
                  {study.occupations.join(' · ')}
                </p>
              ) : null}
              {places.map((row) => (
                <p key={row.key} className="galleryLine">
                  <span>{row.label}</span>
                  {row.value}
                </p>
              ))}
              {span ? (
                <p className="galleryLine">
                  <span>{t('encyclopedia:workYears')}</span>
                  {span}
                </p>
              ) : null}
              {artist.museums.map((museum) => (
                <p key={museum} className="galleryLine">
                  <span>{t('common:museum')}</span>
                  {museum}
                </p>
              ))}
            </section>
          ) : null}

          <section>
            <h2 className="galleryChapter">{t('encyclopedia:works')}</h2>
            {artist.artworks.length > 0 ? (
              <div className="authorFilters">
                <div role="group" aria-label={t('encyclopedia:worksFilter')}>
                  {filters.map(([key, label, count]) => (
                    <button key={key} type="button" aria-pressed={filter === key} onClick={() => setFilter(key)}>
                      {t(`encyclopedia:${label}`)}
                      <span>{count}</span>
                    </button>
                  ))}
                </div>
                <div role="group" aria-label={t('encyclopedia:worksSort')}>
                  <button type="button" aria-pressed={sort === 'year'} onClick={() => setSort('year')}>
                    {t('encyclopedia:sortYear')}
                  </button>
                  <button type="button" aria-pressed={sort === 'fame'} onClick={() => setSort('fame')}>
                    {t('encyclopedia:sortFame')}
                  </button>
                </div>
              </div>
            ) : (
              <p className="galleryWait">{t('encyclopedia:worksEmpty')}</p>
            )}
            {artist.artworks.length > 0 && shown.length === 0 ? <p className="galleryWait">{t('encyclopedia:worksFilterEmpty')}</p> : null}
            <div className="authorWorks">
              {shown.map((work) => {
                const title = work.title || t('encyclopedia:artworkFallback')
                const owned = work.owned === true
                const state = owned ? t('common:owned') : t('common:unowned')
                return (
                  <Link
                    key={work.id}
                    className="worldCard platePeek"
                    data-owned={owned ? 'true' : 'false'}
                    to={`/encyclopedia/artwork/${work.id}`}
                    aria-label={`${title}. ${state}`}
                  >
                    <ArtworkPlate
                      rarity={work.rarity}
                      imageUrl={work.imageUrl}
                      title={title}
                      styleSlug={work.genreSlug}
                      caption="below"
                      note={
                        <>
                          {work.year ? <span>{work.year}</span> : null}
                          <span>{state}</span>
                        </>
                      }
                    />
                  </Link>
                )
              })}
            </div>
          </section>

          <People title={t('encyclopedia:inspiredBy')} people={study?.inspiredBy ?? []} />
          <People title={t('encyclopedia:teachers')} people={study?.teachers ?? []} />
          <People title={t('encyclopedia:influenced')} people={study?.influenced ?? []} />
          <People title={t('encyclopedia:students')} people={study?.students ?? []} />
          <People
            title={t('encyclopedia:similarAuthors')}
            people={artist.similar
              .filter((person) => person.id !== artist.id)
              .map((person) => ({
                qid: person.qid ?? '',
                name: person.name,
                artistId: person.id,
                birth: person.birth,
                death: person.death,
              }))}
          />
        </article>
      ) : null}
    </div>,
    document.body,
  )
}

function People({ title, people }: { title: string; people: StudyPerson[] }) {
  const { t } = useTranslation('encyclopedia')
  if (people.length === 0) return null
  return (
    <section>
      <h2 className="galleryChapter">{title}</h2>
      <ul className="authorPeople">
        {people.map((person) => (
          <li key={person.artistId || person.qid}>
            <PersonCard
              name={person.name}
              qid={person.qid}
              years={yearsOf(
                person.birth,
                person.death,
                (birth, death) => t('life', { birth, death }),
                (year) => t('born', { year }),
              )}
              href={person.artistId ? `/encyclopedia/artist/${person.artistId}` : null}
            />
          </li>
        ))}
      </ul>
    </section>
  )
}

function PersonCard({ name, qid, years, href }: { name: string; qid: string | null; years: string; href: string | null }) {
  const portrait = usePortrait(qid)
  const body = (
    <>
      <AuthorPortrait src={portrait} name={name} />
      <span className="authorPersonName">{name}</span>
      {years ? <span className="authorPersonYears">{years}</span> : null}
    </>
  )
  if (!href) return <div className="authorPerson">{body}</div>
  return (
    <Link className="authorPerson" to={href}>
      {body}
    </Link>
  )
}
