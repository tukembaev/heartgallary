import { useEffect, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router-dom'

import { api } from '../api/client'
import type { AnswerResult, Question, QuestionMode } from '../api/types'
import { Failure, Notice } from '../components/Chrome'
import { QuestionView } from '../components/QuestionView'
import { ShareCard } from '../components/ShareCard'
import { rememberSquare, readSquares } from '../lib/present'
import { useSession } from '../session'

const DAILY_ORDER: QuestionMode[] = ['daily_genre', 'daily_era', 'daily_region']

export function InlineQuiz({
  review = false,
  onActivity,
}: {
  review?: boolean
  onActivity?: () => void
}) {
  const { t } = useTranslation(['home', 'quiz', 'common'])
  const navigate = useNavigate()
  const session = useSession()
  const [question, setQuestion] = useState<Question | null>(null)
  const [answer, setAnswer] = useState<AnswerResult | null>(null)
  const [selectedId, setSelectedId] = useState<string | null>(null)
  const [text, setText] = useState('')
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<unknown>(null)
  const [squares, setSquares] = useState<boolean[]>(() => readSquares())
  const [optional, setOptional] = useState(false)

  async function load(body: { mode?: QuestionMode; review?: boolean }) {
    setPending(true)
    setError(null)
    setAnswer(null)
    setSelectedId(null)
    setText('')
    try {
      setQuestion(await api.nextTask(body))
    } catch (caught) {
      setQuestion(null)
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  useEffect(() => {
    void load(review ? { review: true } : { mode: 'daily_genre' })
  }, [review])

  async function submit() {
    if (!question) return
    setPending(true)
    setError(null)
    try {
      const result = await api.answerTask({
        question_id: question.id,
        option_id: selectedId ?? undefined,
        text: text.trim() || undefined,
      })
      setAnswer(result)
      if (!review && DAILY_ORDER.includes(question.mode)) setSquares(rememberSquare(result.correct))
      onActivity?.()
      await session.refresh()
    } catch (caught) {
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  async function continueQuiz() {
    const current = question?.mode
    const hinted = answer?.nextMode
    if (review) {
      await load({ review: true })
      return
    }
    if (hinted && hinted !== current && hinted !== 'bonus_author' && hinted !== 'bonus_title') {
      await load({ mode: hinted })
      return
    }
    if (current && DAILY_ORDER.includes(current)) {
      const follow = DAILY_ORDER[DAILY_ORDER.indexOf(current) + 1]
      if (follow) {
        await load({ mode: follow })
        return
      }
      setOptional(true)
      setQuestion(null)
      setAnswer(null)
      return
    }
    setQuestion(null)
    setAnswer(null)
  }

  return (
    <div className="stack">
      {error ? <Failure error={error} onRetry={() => void load(review ? { review: true } : { mode: 'daily_genre' })} /> : null}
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
      {squares.length > 0 && !review ? (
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
      ) : null}
      {optional ? (
        <div className="actions">
          <button type="button" className="textLink" onClick={() => void load({ mode: 'bonus_author' })}>
            {t('home:bonusAuthor')}
          </button>
          <button type="button" className="textLink" onClick={() => void load({ mode: 'bonus_title' })}>
            {t('home:bonusTitle')}
          </button>
        </div>
      ) : null}
    </div>
  )
}
