import { Button, QuizChoices, StarRating, TextField, UnlockReveal } from '@heartgallery/ui'
import type { QuizOptions } from '@heartgallery/ui'
import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Link, useNavigate, useParams } from 'react-router-dom'

import { api } from '../api/client'
import { isStyleLocked } from '../api/errors'
import type {
  PathAttempt,
  PathAttemptResult,
  PathCredit,
  PathNodeDetail,
  PathPreview,
  PathTask,
  PathTestResult,
  UnlockedWork,
} from '../api/types'
import { Failure, Notice, Page } from '../components/Chrome'
import styles from '../home/Home.module.css'
import { MISSING_IMAGE } from '../lib/present'
import { useSession } from '../session'

type AnswerMap = Record<string, string>

function asQuizOptions(options: { id: string; label: string }[]): QuizOptions | null {
  if (options.length === 2) return [options[0], options[1]]
  if (options.length === 3) return [options[0], options[1], options[2]]
  if (options.length >= 4) return [options[0], options[1], options[2], options[3]]
  return null
}

function revealCards(works: UnlockedWork[], rarityLabel: (rarity: UnlockedWork['rarity']) => string) {
  return works.map((work) => ({
    id: work.id,
    imageUrl: work.imageUrl || MISSING_IMAGE,
    title: work.title,
    rarityLabel: rarityLabel(work.rarity),
  }))
}

export function PathNodePage() {
  const { slug = '', nodeId = '' } = useParams()
  const { t } = useTranslation(['paths', 'common'])
  const navigate = useNavigate()
  const session = useSession()
  const [preview, setPreview] = useState<PathPreview | null>(null)
  const [node, setNode] = useState<PathNodeDetail | null>(null)
  const [attempt, setAttempt] = useState<PathAttempt | null>(null)
  const [step, setStep] = useState(0)
  const [answers, setAnswers] = useState<AnswerMap>({})
  const [order, setOrder] = useState<string[]>([])
  const [pairs, setPairs] = useState<Record<string, string>>({})
  const [halls, setHalls] = useState<Record<string, string>>({})
  const [loading, setLoading] = useState(true)
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<unknown>(null)
  const [note, setNote] = useState<string | null>(null)
  const [credit, setCredit] = useState<PathCredit | null>(null)
  const [result, setResult] = useState<PathAttemptResult | null>(null)
  const [quizPicks, setQuizPicks] = useState<string[]>([])
  const [quiz, setQuiz] = useState<PathTestResult | null>(null)
  const [reveal, setReveal] = useState(false)

  useEffect(() => {
    let live = true
    setLoading(true)
    setError(null)
    setNote(null)
    setCredit(null)
    setResult(null)
    setQuiz(null)
    setQuizPicks([])
    setAttempt(null)
    setNode(null)
    setStep(0)
    setAnswers({})
    void (async () => {
      try {
        let loaded: PathPreview | null = null
        try {
          loaded = await api.previewPathNode(nodeId)
        } catch {
          loaded = null
        }
        if (!live) return
        setPreview(loaded)
        if (loaded?.status === 'locked') return
        const detail = await api.getPathNode(nodeId)
        if (!live) return
        setNode(detail)
        const kind = loaded?.kind ?? detail.kind
        if (kind === 'lesson') return
        try {
          const started = await api.startPathAttempt(nodeId)
          if (!live) return
          setAttempt(started)
          const first = started.tasks[0]
          if (first?.type === 'chronology') setOrder(first.items.map((item) => item.id))
        } catch {
          // The quiz stays on the node when the attempt API is not available.
        }
      } catch (caught) {
        if (!live) return
        if (isStyleLocked(caught)) {
          navigate('/styles', { replace: true })
          return
        }
        setError(caught)
      } finally {
        if (live) setLoading(false)
      }
    })()
    return () => {
      live = false
    }
  }, [nodeId])

  const kind = preview?.kind ?? node?.kind
  const back = `/home?style=${encodeURIComponent(preview?.pathSlug || node?.pathSlug || slug)}`
  const task = attempt?.tasks[step] ?? null
  const unlocked = result?.unlocked ?? credit?.unlocked ?? []
  const paragraphs = (node?.body || preview?.summary || t('paths:materialPending'))
    .split(/\n{2,}/)
    .map((part) => part.trim())
    .filter(Boolean)

  function remember(id: string, value: string) {
    setAnswers((current) => ({ ...current, [id]: value }))
  }

  function currentValue(item: PathTask): string {
    if (item.type === 'chronology') return order.join(',')
    if (item.type === 'pairs') {
      return item.left.map((left) => `${left.id}=${pairs[left.id] ?? ''}`).join(',')
    }
    if (item.type === 'curator') {
      return item.items.map((piece) => `${piece.id}=${halls[piece.id] ?? ''}`).join(',')
    }
    return answers[item.id] ?? ''
  }

  async function finishReading() {
    if (!node) return
    setPending(true)
    setError(null)
    try {
      const next = await api.completePathNode(node.id)
      setCredit(next)
      setNote(next.xpGained > 0 ? t('paths:xpGain', { count: next.xpGained }) : t('paths:creditedNote'))
      if (next.unlocked.length > 0) setReveal(true)
      await session.refresh()
    } catch (caught) {
      if (isStyleLocked(caught)) {
        navigate('/styles', { replace: true })
        return
      }
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  async function submitQuiz() {
    if (!node) return
    setPending(true)
    setError(null)
    try {
      const graded = await api.submitPathTest(
        node.id,
        node.questions.map((_, index) => quizPicks[index] ?? ''),
      )
      setQuiz(graded)
      if (graded.xpGained > 0) setNote(t('paths:xpGain', { count: graded.xpGained }))
      else if (graded.correct) setNote(t('paths:creditedNote'))
      else setNote(t('paths:wrong'))
      if (graded.unlocked.length > 0) setReveal(true)
      await session.refresh()
    } catch (caught) {
      if (isStyleLocked(caught)) {
        navigate('/styles', { replace: true })
        return
      }
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  async function submitAttempt() {
    if (!attempt) return
    const payload = attempt.tasks.map((item) => ({
      id: item.id,
      value: item.id === task?.id ? currentValue(item) : answers[item.id] ?? currentValue(item),
      stage: item.type === 'reveal' ? 0 : undefined,
    }))
    const stored = { ...answers }
    for (const item of attempt.tasks) stored[item.id] = item.id === task?.id ? currentValue(item) : (stored[item.id] ?? currentValue(item))
    setAnswers(stored)
    setPending(true)
    setError(null)
    try {
      const graded = await api.submitPathAttempt(attempt.attemptId, payload)
      setResult(graded)
      if (graded.practice) setNote(t('paths:trainingNote'))
      else if (graded.passed && graded.xpGained > 0) setNote(t('paths:xpGain', { count: graded.xpGained }))
      else if (graded.passed) setNote(t('paths:creditedNote'))
      else setNote(t('paths:failed', { percent: graded.percent }))
      if (graded.unlocked.length > 0) setReveal(true)
      await session.refresh()
    } catch (caught) {
      if (isStyleLocked(caught)) {
        navigate('/styles', { replace: true })
        return
      }
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  function goNext() {
    if (!attempt || !task) return
    remember(task.id, currentValue(task))
    const next = attempt.tasks[step + 1]
    setStep(step + 1)
    if (next?.type === 'chronology') setOrder(next.items.map((item) => item.id))
  }

  return (
    <Page title={preview?.title || node?.title || t('paths:materialPending')} lead={preview?.sectionTitle || node?.sectionTitle} busy={loading || pending}>
      <div className={styles.reader}>
        <Link className="textLink" to={back} state={result?.completion ? { completion: result.completion } : undefined}>
          {t('paths:back')}
        </Link>
        {loading ? <Notice kind="loading">{t('common:loading')}</Notice> : null}
        {error ? <Failure error={error} onRetry={() => navigate(back)} /> : null}
        {note ? <p className="note">{note}</p> : null}
        {preview?.status === 'locked' ? <p>{preview.lockLabel || t('paths:lockedNode')}</p> : null}
        {preview?.mode === 'training' && attempt && !result ? <p className="note">{t('paths:trainingNote')}</p> : null}
        {node && !attempt
          ? paragraphs.map((paragraph) => (
              <p key={paragraph} className={styles.body}>
                {paragraph}
              </p>
            ))
          : null}
        {node && !attempt && kind === 'lesson' ? (
          <>
            {(preview?.outcomes ?? []).length > 0 ? (
              <ul>
                {preview?.outcomes.map((item) => (
                  <li key={item}>{item}</li>
                ))}
              </ul>
            ) : null}
            {node.status !== 'credited' && !credit ? (
              <Button disabled={pending} onClick={() => void finishReading()}>
                {t('paths:finishLesson')}
              </Button>
            ) : null}
          </>
        ) : null}
        {node && !attempt && node.questions.length > 0 ? (
          <section>
            {node.questions.map((question, index) => {
              const options = asQuizOptions(question.options)
              const revealed = quiz?.results[index]
              if (!options) return <p key={question.prompt}>{question.prompt}</p>
              return (
                <QuizChoices
                  key={question.prompt}
                  legend={question.prompt}
                  name={`path-q-${index}`}
                  options={options}
                  selectedId={quizPicks[index] ?? null}
                  onSelect={(id) =>
                    setQuizPicks((current) => {
                      const next = [...current]
                      next[index] = id
                      return next
                    })
                  }
                  correctLabel={t('paths:correct')}
                  wrongLabel={t('paths:wrong')}
                  {...(revealed
                    ? { phase: 'revealed' as const, correctId: revealed.correctOptionId ?? '' }
                    : { phase: 'idle' as const })}
                />
              )
            })}
            {quiz?.results.map((item, index) =>
              item.explanation ? <p key={`${index}-${item.explanation}`}>{item.explanation}</p> : null,
            )}
            {!quiz ? (
              <Button
                disabled={pending || node.questions.some((_, index) => !quizPicks[index])}
                onClick={() => void submitQuiz()}
              >
                {t('paths:submitAttempt')}
              </Button>
            ) : null}
          </section>
        ) : null}
        {task && !result ? <TaskView task={task} value={answers[task.id] ?? ''} order={order} pairs={pairs} halls={halls} onValue={(value) => remember(task.id, value)} onOrder={setOrder} onPairs={setPairs} onHalls={setHalls} /> : null}
        {attempt && task && !result ? (
          <div className={styles.actions}>
            {step < attempt.tasks.length - 1 ? (
              <Button disabled={pending} onClick={goNext}>
                {t('paths:nextTask')}
              </Button>
            ) : (
              <Button disabled={pending} onClick={() => void submitAttempt()}>
                {t('paths:submitAttempt')}
              </Button>
            )}
          </div>
        ) : null}
        {result ? (
          <section>
            <StarRating value={result.stars} label={t('paths:stars', { count: result.stars })} />
            <p>{t('paths:percent', { count: result.percent })}</p>
            {result.completion ? (
              <p>{t('paths:completion', { coins: result.completion.coins, shards: result.completion.shards })}</p>
            ) : null}
            {result.results.map((item) => (
              <p key={item.id}>{item.explanation}</p>
            ))}
          </section>
        ) : null}
      </div>
      <UnlockReveal
        open={reveal}
        title={preview?.kind === 'exam' ? t('paths:hallOpen') : t('paths:worksOpened')}
        cards={revealCards(unlocked, (rarity) => t(`common:rarity.${rarity}`))}
        mode={preview?.kind === 'exam' ? 'hall' : 'one'}
        nextLabel={t('paths:nextTask')}
        closeLabel={t('common:close')}
        onClose={() => setReveal(false)}
      />
    </Page>
  )
}

function TaskView({
  task,
  value,
  order,
  pairs,
  halls,
  onValue,
  onOrder,
  onPairs,
  onHalls,
}: {
  task: PathTask
  value: string
  order: string[]
  pairs: Record<string, string>
  halls: Record<string, string>
  onValue: (value: string) => void
  onOrder: (ids: string[]) => void
  onPairs: (next: Record<string, string>) => void
  onHalls: (next: Record<string, string>) => void
}) {
  const { t } = useTranslation(['paths', 'common'])
  const choices =
    task.type === 'true_myth'
      ? asQuizOptions([
          { id: 'true', label: t('paths:true') },
          { id: 'false', label: t('paths:false') },
        ])
      : asQuizOptions(task.options)
  const image = task.imageUrl || task.items[0]?.imageUrl

  return (
    <section aria-label={task.prompt || t('paths:taskName')}>
      <h2>{task.prompt || t(`paths:task.${task.type}`, { defaultValue: t('paths:taskName') })}</h2>
      {image ? <img src={image} alt="" /> : null}
      {task.title ? <p>{task.title}</p> : null}
      {choices ? (
        <QuizChoices
          legend={task.prompt || t('paths:taskName')}
          name={`task-${task.id}`}
          options={choices}
          selectedId={value || null}
          onSelect={onValue}
          correctLabel={t('paths:correct')}
          wrongLabel={t('paths:wrong')}
          phase="idle"
        />
      ) : null}
      {task.type === 'signature' ? (
        <TextField label={t('paths:signature')} name={`sign-${task.id}`} value={value} onChange={onValue} />
      ) : null}
      {task.type === 'chronology' ? (
        <ol>
          {order.map((id, index) => {
            const item = task.items.find((piece) => piece.id === id)
            return (
              <li key={id}>
                {item?.title || item?.label || id}
                <Button
                  variant="quiet"
                  disabled={index === 0}
                  onClick={() => {
                    const next = order.slice()
                    const previous = next[index - 1]
                    if (!previous) return
                    next[index - 1] = id
                    next[index] = previous
                    onOrder(next)
                  }}
                >
                  {t('paths:earlier')}
                </Button>
              </li>
            )
          })}
        </ol>
      ) : null}
      {task.type === 'pairs'
        ? task.left.map((left) => (
            <label key={left.id}>
              {left.title || left.label}
              <select
                value={pairs[left.id] ?? ''}
                onChange={(event) => onPairs({ ...pairs, [left.id]: event.target.value })}
              >
                <option value="">{t('paths:choose')}</option>
                {task.right.map((right) => (
                  <option key={right.id} value={right.id}>
                    {right.label}
                  </option>
                ))}
              </select>
            </label>
          ))
        : null}
      {task.type === 'curator'
        ? task.items.map((item) => (
            <label key={item.id}>
              {item.title || item.label}
              <select
                value={halls[item.id] ?? ''}
                onChange={(event) => onHalls({ ...halls, [item.id]: event.target.value })}
              >
                <option value="">{t('paths:choose')}</option>
                {task.halls.map((hall) => (
                  <option key={hall} value={hall}>
                    {hall}
                  </option>
                ))}
              </select>
            </label>
          ))
        : null}
      {task.type === 'odd_one' ? (
        <ul>
          {task.items.map((item) => (
            <li key={item.id}>
              <Button variant={value === item.id ? 'primary' : 'quiet'} onClick={() => onValue(item.id)}>
                {item.title || item.label}
              </Button>
            </li>
          ))}
        </ul>
      ) : null}
    </section>
  )
}
