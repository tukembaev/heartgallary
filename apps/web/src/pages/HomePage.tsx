import { Button, PackOpener } from '@heartgallery/ui'
import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Link, useNavigate } from 'react-router-dom'

import { api } from '../api/client'
import { isConflict } from '../api/errors'
import { parseHunts } from '../api/parse'
import type { AnswerResult, HomeView, Hunt, OpenedCard, Question, QuestionMode, TaskItem } from '../api/types'
import { Failure, Notice, Page, Section } from '../components/Chrome'
import { QuestionView } from '../components/QuestionView'
import { ShareCard } from '../components/ShareCard'
import { artworkAlt, MISSING_IMAGE, rememberSquare, readSquares, toPackCard } from '../lib/present'
import { useSession } from '../session'

const DAILY_ORDER: QuestionMode[] = ['daily_genre', 'daily_era', 'daily_region']

const BOARD: TaskItem[] = [
  boardTask('daily_genre', 'daily_genre', 6, 10, 0),
  boardTask('daily_era', 'daily_era', 6, 10, 0),
  boardTask('daily_region', 'daily_region', 6, 10, 0),
  boardTask('style', 'style', 6, 10, 0),
  boardTask('older_younger', 'older_younger', 6, 10, 0),
  boardTask('odd_one_out', 'odd_one_out', 6, 10, 0),
  boardTask('bonus_author', 'bonus_author', 3, 3, 0),
  boardTask('bonus_title', 'bonus_title', 5, 5, 0),
  boardTask('claim', 'claim', 30, 30, 10),
]

function boardTask(
  id: string,
  kind: NonNullable<TaskItem['kind']>,
  coinsMin: number,
  coinsMax: number,
  shards: number,
): TaskItem {
  return {
    id,
    label: '',
    done: false,
    mode: kind === 'claim' || kind === 'review' ? null : kind,
    kind,
    coinsMin,
    coinsMax,
    shards,
    count: 1,
  }
}

function hydrateTasks(tasks: TaskItem[], claimed: boolean): TaskItem[] {
  const source = tasks.length > 0 ? tasks : BOARD
  return source.map((item) => {
    const known = BOARD.find((row) => row.id === item.id)
    const coinsMax = item.coinsMax > 0 ? item.coinsMax : (known?.coinsMax ?? 0)
    const coinsMin = item.coinsMin > 0 ? item.coinsMin : (known?.coinsMin ?? coinsMax)
    return {
      ...item,
      coinsMin,
      coinsMax,
      shards: item.shards > 0 ? item.shards : (known?.shards ?? 0),
      done: item.id === 'claim' ? item.done || claimed : item.done,
      count: item.count > 0 ? item.count : 1,
    }
  })
}

function countsForShare(mode: QuestionMode | undefined): boolean {
  return (
    mode === 'daily_genre' ||
    mode === 'daily_era' ||
    mode === 'daily_region' ||
    mode === 'bonus_author' ||
    mode === 'bonus_title'
  )
}

function ruPlural(count: number, one: string, few: string, many: string): string {
  const n = Math.abs(count) % 100
  const last = n % 10
  if (n > 10 && n < 20) return `${count} ${many}`
  if (last === 1) return `${count} ${one}`
  if (last >= 2 && last <= 4) return `${count} ${few}`
  return `${count} ${many}`
}

function coinPhrase(count: number): string {
  return ruPlural(count, 'монета', 'монеты', 'монет')
}

function shardPhrase(count: number): string {
  return ruPlural(count, 'осколок', 'осколка', 'осколков')
}

function initial(name: string): string {
  const letter = name.trim().charAt(0)
  return letter ? letter.toLocaleUpperCase('ru') : '?'
}

export function HomePage() {
  const { t } = useTranslation(['home', 'quiz', 'common', 'packs'])
  const navigate = useNavigate()
  const session = useSession()
  const [home, setHome] = useState<HomeView | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<unknown>(null)
  const [tick, setTick] = useState(0)
  const [mode, setMode] = useState<QuestionMode | 'review' | null>(null)
  const [question, setQuestion] = useState<Question | null>(null)
  const [answer, setAnswer] = useState<AnswerResult | null>(null)
  const [selectedId, setSelectedId] = useState<string | null>(null)
  const [text, setText] = useState('')
  const [quizError, setQuizError] = useState<unknown>(null)
  const [pending, setPending] = useState(false)
  const [optional, setOptional] = useState(false)
  const [dailyDone, setDailyDone] = useState(false)
  const [squares, setSquares] = useState<boolean[]>(() => readSquares())
  const [gift, setGift] = useState<OpenedCard[]>([])
  const [claimNote, setClaimNote] = useState<string | null>(null)
  const [taste, setTaste] = useState<'like' | 'hunt' | null>(null)
  const [replace, setReplace] = useState<Hunt[] | null>(null)

  useEffect(() => {
    let live = true
    setLoading(true)
    setError(null)
    void (async () => {
      const [homeResult, dailyResult] = await Promise.allSettled([api.getHome(), api.getDaily()])
      if (!live) return
      if (homeResult.status === 'fulfilled') {
        const next = homeResult.value
        if (dailyResult.status === 'fulfilled' && dailyResult.value) {
          next.daily = {
            artwork: next.daily?.artwork ?? dailyResult.value.artwork,
            answered: next.daily?.answered || dailyResult.value.answered,
            claimed: next.daily?.claimed || dailyResult.value.claimed,
            streak: next.daily?.streak || dailyResult.value.streak,
            liked: Boolean(next.daily?.liked || dailyResult.value.liked),
            hunting: Boolean(next.daily?.hunting || dailyResult.value.hunting),
          }
        }
        setHome(next)
        setError(null)
      } else if (dailyResult.status === 'fulfilled' && dailyResult.value) {
        setHome({
          energy: session.profile?.energy ?? 0,
          energyMax: session.profile?.energyMax ?? 20,
          nextEnergySeconds: session.profile?.nextEnergySeconds ?? null,
          coins: session.profile?.coins ?? 0,
          shards: session.profile?.shards ?? 0,
          daily: dailyResult.value,
          reviewsDue: 0,
          tasks: [],
          collectors: [],
        })
        setError(homeResult.reason)
      } else {
        setHome(null)
        if (homeResult.status === 'rejected') setError(homeResult.reason)
        else if (dailyResult.status === 'rejected') setError(dailyResult.reason)
        else setError(null)
      }
      setLoading(false)
    })()
    return () => {
      live = false
    }
  }, [tick, session.profile])

  const artworkId = home?.daily?.artwork?.id ?? ''
  useEffect(() => {
    setTaste(null)
    setReplace(null)
  }, [artworkId])

  async function loadQuestion(body: { mode?: QuestionMode; review?: boolean }) {
    setPending(true)
    setQuizError(null)
    setAnswer(null)
    setSelectedId(null)
    setText('')
    setOptional(false)
    try {
      const next = await api.nextTask(body)
      setQuestion(next)
    } catch (caught) {
      setQuestion(null)
      setQuizError(caught)
    } finally {
      setPending(false)
    }
  }

  function openMode(next: QuestionMode | 'review') {
    setMode(next)
    setDailyDone(false)
    void loadQuestion(next === 'review' ? { review: true } : { mode: next })
  }

  async function submit() {
    if (!question) return
    setPending(true)
    setQuizError(null)
    try {
      const result = await api.answerTask({
        question_id: question.id,
        option_id: selectedId ?? undefined,
        text: text.trim() || undefined,
      })
      setAnswer(result)
      if (countsForShare(question.mode)) setSquares(rememberSquare(result.correct))
      await session.refresh()
    } catch (caught) {
      setQuizError(caught)
    } finally {
      setPending(false)
    }
  }

  async function continueQuiz() {
    const current = question?.mode
    const hinted = answer?.nextMode
    if (hinted && hinted !== current && hinted !== 'bonus_author' && hinted !== 'bonus_title') {
      await loadQuestion({ mode: hinted })
      return
    }
    if (current && DAILY_ORDER.includes(current)) {
      const follow = DAILY_ORDER[DAILY_ORDER.indexOf(current) + 1]
      if (follow && hinted !== 'bonus_author' && hinted !== 'bonus_title') {
        await loadQuestion({ mode: follow })
        return
      }
      setDailyDone(true)
      setOptional(true)
      setQuestion(null)
      setAnswer(null)
      return
    }
    if (hinted === 'bonus_author' || hinted === 'bonus_title') {
      setOptional(true)
      setQuestion(null)
      setAnswer(null)
      return
    }
    setMode(null)
    setQuestion(null)
    setAnswer(null)
    setTick((value) => value + 1)
  }

  async function claim() {
    setPending(true)
    setClaimNote(null)
    try {
      const result = await api.claimDaily()
      setGift(result.cards)
      if (result.coins !== null || result.shards !== null) {
        setClaimNote(t('home:reward', { coins: result.coins ?? 0, shards: result.shards ?? 0 }))
      }
      await session.refresh()
      setTick((value) => value + 1)
    } catch (caught) {
      setQuizError(caught)
    } finally {
      setPending(false)
    }
  }

  async function markTaste(direction: 'like' | 'hunt', replaceId?: string) {
    if (!artwork || pending) return
    setPending(true)
    setQuizError(null)
    try {
      await api.swipe({ artwork_id: artwork.id, direction, replace_id: replaceId })
      setTaste(direction)
      setReplace(null)
    } catch (caught) {
      if (isConflict(caught) && direction === 'hunt') {
        setReplace(parseHunts(caught.payload))
      } else {
        setQuizError(caught)
      }
    } finally {
      setPending(false)
    }
  }

  const daily = home?.daily ?? null
  const artwork = daily?.artwork ?? null
  const encyclopediaOpen = Boolean(daily?.answered || dailyDone)
  const energy = home?.energy ?? session.profile?.energy ?? 0
  const energyMax = home?.energyMax ?? session.profile?.energyMax ?? 20
  const liked = taste ? taste === 'like' : Boolean(daily?.liked)
  const hunting = taste ? taste === 'hunt' : Boolean(daily?.hunting)
  const tasks = hydrateTasks(home?.tasks ?? [], Boolean(daily?.claimed))
  const coinsCap = tasks.reduce((sum, task) => sum + task.coinsMax * (task.count || 1), 0)
  const shardsCap = tasks.reduce((sum, task) => sum + task.shards * (task.count || 1), 0)
  const claimTask = tasks.find((task) => task.id === 'claim')
  const quizTask = tasks.find((task) => task.id === 'style')
  const eyebrow = [artwork?.genreName, artwork?.museum, artwork?.year].filter((item) => item && item.length > 0)
  const giftCards = gift.map((card) =>
    toPackCard(card, {
      rarity: t(`common:rarity.${card.artwork.rarity}`),
      alt: artworkAlt(card.artwork, (values) => t('common:artworkAlt', values)) || t('common:missingImage'),
      artist: t('common:artistUnknown'),
      year: t('common:yearUnknown'),
      newLabel: t('packs:newCard'),
      duplicateText: t('packs:duplicateShards', { count: card.shards }),
    }),
  )

  function rewardLabel(task: TaskItem): string {
    if (task.shards > 0) {
      return `${coinPhrase(task.coinsMax)} · ${shardPhrase(task.shards)}`
    }
    if (task.id === 'review') {
      return t('home:taskRewardEach', { min: task.coinsMin, max: task.coinsMax })
    }
    if (task.coinsMin === task.coinsMax) {
      return coinPhrase(task.coinsMax)
    }
    return t('home:taskRewardRange', { min: task.coinsMin, max: task.coinsMax })
  }

  function openTask(task: TaskItem) {
    if (task.id === 'claim' || task.kind === 'claim') {
      if (!task.done) void claim()
      return
    }
    if (task.id === 'review' || task.kind === 'review') {
      openMode('review')
      return
    }
    if (task.mode) openMode(task.mode)
  }

  return (
    <Page title={t('home:title')} lead={t('home:lead')} busy={loading || pending}>
      <div className="market">
        {loading ? <Notice kind="loading">{t('common:loading')}</Notice> : null}
        {error ? <Failure error={error} onRetry={() => setTick((value) => value + 1)} /> : null}
        {quizError ? <Failure error={quizError} onRetry={() => setQuizError(null)} /> : null}

        <div className="marketStage">
          <section className="hero" aria-label={t('home:pictureTitle')}>
            {artwork ? (
              <Link className="heroFrame" to={`/encyclopedia/artwork/${artwork.id}`}>
                <img
                  src={artwork.imageUrl || MISSING_IMAGE}
                  alt={artworkAlt(artwork, (values) => t('common:artworkAlt', values)) || t('common:missingImage')}
                />
              </Link>
            ) : null}
            <div className="heroBody">
              <div className="heroCopy">
                <p className="heroEyebrow">{eyebrow.length > 0 ? eyebrow.join(' · ') : t('home:heroEyebrow')}</p>
                <h2>{artwork?.title || t('home:pictureTitle')}</h2>
                {artwork?.artist ? <p className="heroArtist">{artwork.artist}</p> : null}
                {!artwork && !loading ? <p className="heroArtist">{t('home:pictureEmpty')}</p> : null}
                <div className="taste">
                  <button
                    type="button"
                    aria-pressed={hunting}
                    disabled={!artwork || pending}
                    onClick={() => void markTaste('hunt')}
                  >
                    {t('home:hunt')}
                  </button>
                  <button
                    type="button"
                    aria-pressed={liked}
                    disabled={!artwork || pending}
                    onClick={() => void markTaste('like')}
                  >
                    {t('home:like')}
                  </button>
                </div>
                {replace ? (
                  <div className="replaceHunt">
                    <p>{t('home:huntFull')}</p>
                    <div className="taste">
                      {replace.map((hunt) => (
                        <button
                          key={hunt.id}
                          type="button"
                          disabled={pending}
                          onClick={() => void markTaste('hunt', hunt.id)}
                        >
                          {t('home:replaceHunt', { title: hunt.artwork?.title || hunt.id })}
                        </button>
                      ))}
                    </div>
                  </div>
                ) : null}
                {artwork && encyclopediaOpen ? (
                  <Link className="textLink heroLink" to={`/encyclopedia/artwork/${artwork.id}`}>
                    {t('home:encyclopedia')}
                  </Link>
                ) : (
                  <p className="heroLock">{t('home:encyclopediaLocked')}</p>
                )}
              </div>
              <dl className="heroStats">
                <div>
                  <dt>{t('home:statReward')}</dt>
                  <dd>{t('home:statCoins', { count: claimTask?.coinsMax ?? 30 })}</dd>
                  {(claimTask?.shards ?? 0) > 0 ? <dd>{t('home:statShards', { count: claimTask?.shards ?? 0 })}</dd> : null}
                </div>
                <div>
                  <dt>{t('home:statQuestions')}</dt>
                  <dd>{t('home:statQuiz', { min: quizTask?.coinsMin ?? 6, max: quizTask?.coinsMax ?? 10 })}</dd>
                </div>
                <div>
                  <dt>{t('home:statStreak')}</dt>
                  <dd>{t('home:statStreakValue', { count: daily?.streak ?? 0 })}</dd>
                </div>
                <div>
                  <dt>{t('home:statEnergy')}</dt>
                  <dd>
                    {energy}/{energyMax}
                  </dd>
                </div>
              </dl>
            </div>
          </section>

          <aside className="rail" aria-label={t('home:collectorsTitle')}>
            <div className="railHead">
              <div>
                <h2>{t('home:collectorsTitle')}</h2>
                <p>{t('home:collectorsLead')}</p>
              </div>
              <span>{t('home:collectorsMetric')}</span>
            </div>
            {(home?.collectors.length ?? 0) === 0 && !loading ? (
              <p className="railEmpty">{t('home:collectorsEmpty')}</p>
            ) : (
              <ul className="railList">
                {(home?.collectors ?? []).map((person) => {
                  const percent =
                    person.total > 0 ? Math.min(100, Math.max(1, Math.round((person.owned / person.total) * 100))) : null
                  const mine = person.userId === session.profile?.userId
                  return (
                    <li key={person.userId}>
                      <Link className="railRow" to={`/museum?user=${encodeURIComponent(person.userId)}`}>
                        {person.imageUrl ? (
                          <img className="railAvatar" src={person.imageUrl} alt="" />
                        ) : (
                          <span className="railAvatar railLetter" aria-hidden="true">
                            {initial(person.nickname)}
                          </span>
                        )}
                        <span className="railName">
                          <strong>
                            {person.nickname}
                            {mine ? <em> · {t('home:collectorsYou')}</em> : null}
                          </strong>
                          {person.genreName ? <span>{person.genreName}</span> : null}
                        </span>
                        <span className="railStat">
                          <strong>{person.owned}</strong>
                          {person.legendary > 0 ? (
                            <span className="railUp">{t('home:collectorsLegendary', { count: person.legendary })}</span>
                          ) : percent !== null ? (
                            <span className="railUp">{t('home:collectorsFill', { percent })}</span>
                          ) : null}
                        </span>
                      </Link>
                    </li>
                  )
                })}
              </ul>
            )}
          </aside>
        </div>

        {mode ? (
          <Section title={t('quiz:title')}>
            <div className="actions">
              <Button
                variant="quiet"
                onClick={() => {
                  setMode(null)
                  setQuestion(null)
                  setAnswer(null)
                  setOptional(false)
                  setTick((value) => value + 1)
                }}
              >
                {t('home:quizBack')}
              </Button>
            </div>
            {pending && !question ? <Notice kind="loading">{t('common:loading')}</Notice> : null}
            {question ? (
              <QuestionView
                question={question}
                selectedId={selectedId}
                text={text}
                answer={answer}
                pending={pending}
                onSelect={setSelectedId}
                onText={setText}
                onSubmit={() => void submit()}
                onContinue={() => void continueQuiz()}
                onExplain={() => {
                  const explained = answer?.artworkId ?? question.artworks[0]?.id
                  if (explained) navigate(`/encyclopedia/artwork/${explained}`)
                }}
              />
            ) : null}
            {optional ? (
              <div className="stack">
                <p className="note">{t('home:optionalBonus')}</p>
                <div className="actions">
                  <Button variant="quiet" onClick={() => void loadQuestion({ mode: 'bonus_author' })}>
                    {t('home:bonusAuthor')}
                  </Button>
                  <Button variant="quiet" onClick={() => void loadQuestion({ mode: 'bonus_title' })}>
                    {t('home:bonusTitle')}
                  </Button>
                </div>
              </div>
            ) : null}
          </Section>
        ) : (
          <>
            <section className="taskBoard" aria-label={t('home:tasksHeading')}>
              <div className="taskHead">
                <h2>{t('home:tasksHeading')}</h2>
                <p>
                  {shardsCap > 0
                    ? t('home:tasksLead', { coins: coinsCap, shards: shardsCap })
                    : t('home:tasksLeadCoins', { coins: coinsCap })}
                </p>
              </div>
              <ul className="taskRow">
                {tasks.map((task) => (
                  <li key={task.id}>
                    <button
                      type="button"
                      className="taskCard"
                      data-done={task.done ? 'true' : 'false'}
                      disabled={pending || (task.id === 'claim' && (task.done || !artwork))}
                      onClick={() => openTask(task)}
                    >
                      <span className="taskKicker">{task.done ? t('home:taskDone') : t('home:taskOpen')}</span>
                      <strong>{task.label || t(`home:task.${task.id}`, { defaultValue: task.id })}</strong>
                      {task.count > 1 ? <span className="taskCount">{t('home:taskCount', { count: task.count })}</span> : null}
                      <span className="taskPay">{rewardLabel(task)}</span>
                    </button>
                  </li>
                ))}
              </ul>
              {daily?.claimed ? <p className="note">{t('home:claimed')}</p> : null}
              {claimNote ? <p className="note">{claimNote}</p> : null}
            </section>

            <Section title={t('home:reviewsTitle')}>
              <p className="note">{t('home:reviewsDue', { count: home?.reviewsDue ?? 0 })}</p>
              {(home?.reviewsDue ?? 0) > 0 ? <p className="note">{t('home:reviewsHint')}</p> : <p className="note">{t('home:reviewsEmpty')}</p>}
              <div className="actions">
                <Button variant="quiet" onClick={() => openMode('review')} disabled={(home?.reviewsDue ?? 0) === 0}>
                  {t('home:reviewStart')}
                </Button>
              </div>
            </Section>

            <Section title={t('home:shareHeading')}>
              {squares.length === 0 ? <Notice kind="empty">{t('home:shareEmpty')}</Notice> : null}
              <ShareCard
                results={squares}
                label={t('home:shareLabel', {
                  correct: squares.filter(Boolean).length,
                  wrong: squares.filter((item) => !item).length,
                })}
                shareLabel={t('home:shareAction')}
                downloadLabel={t('home:shareDownload')}
                title={t('home:shareTitle')}
                text={t('home:shareText')}
                correctWord={t('home:correctStatus')}
                wrongWord={t('home:wrongStatus')}
              />
            </Section>
          </>
        )}

        {giftCards.length > 0 ? (
          <PackOpener
            cards={giftCards}
            emptyMessage={t('packs:emptyPack', { cost: 100 })}
            nextLabel={t('packs:next')}
            doneLabel={t('packs:done')}
            skipLabel={t('packs:skip')}
            backLabel={t('packs:back')}
            learnMoreLabel={t('packs:learnMore')}
            summaryTitle={t('packs:summary')}
            formatProgress={(current, total) => t('packs:progress', { current, total })}
            onLearnMore={(card) => {
              const source = gift.find((item) => item.id === card.id)
              if (source) navigate(`/encyclopedia/artwork/${source.artwork.id}`)
            }}
            onDone={() => setGift([])}
          />
        ) : null}
      </div>
    </Page>
  )
}
