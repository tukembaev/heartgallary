import { Button, ExplanationPanel, QuizChoices, TextField } from '@heartgallery/ui'
import type { QuizOptions } from '@heartgallery/ui'
import { useState } from 'react'
import { useTranslation } from 'react-i18next'

import type { AnswerResult, Question, QuizOption } from '../api/types'
import { artworkAlt, MISSING_IMAGE } from '../lib/present'

function asQuizOptions(options: QuizOption[]): QuizOptions | null {
  if (options.length === 2) return [options[0], options[1]]
  if (options.length === 3) return [options[0], options[1], options[2]]
  if (options.length >= 4) return [options[0], options[1], options[2], options[3]]
  return null
}

export function QuestionView({
  question,
  selectedId,
  text,
  answer,
  pending,
  onSelect,
  onText,
  onSubmit,
  onContinue,
  onExplain,
}: {
  question: Question
  selectedId: string | null
  text: string
  answer: AnswerResult | null
  pending: boolean
  onSelect: (id: string) => void
  onText: (value: string) => void
  onSubmit: () => void
  onContinue: () => void
  onExplain: () => void
}) {
  const { t } = useTranslation(['quiz', 'common'])
  const [localError, setLocalError] = useState<string | null>(null)
  const options = asQuizOptions(question.options)
  const revealed = answer !== null
  const correctId = answer
    ? (answer.correctOptionId ?? (answer.correct ? selectedId ?? '' : ''))
    : undefined
  const inputKind =
    question.input ??
    (question.mode === 'bonus_author' ? 'author' : question.mode === 'bonus_title' ? 'title' : null)

  function submit() {
    if (pending || revealed) return
    if (options && !selectedId) {
      setLocalError(t('quiz:needChoice'))
      return
    }
    if (!options && inputKind && text.trim().length === 0) {
      setLocalError(t('quiz:needText'))
      return
    }
    setLocalError(null)
    onSubmit()
  }

  return (
    <div className="stack">
      {question.review ? <p className="mark">{t('quiz:reviewMark')}</p> : null}
      {question.practice ? <p className="note">{t('home:practice')}</p> : null}
      {question.artworks.length > 0 ? (
        <ul className="stageImages" data-count={Math.min(question.artworks.length, 4)}>
          {question.artworks.slice(0, 4).map((artwork, index) => {
            const alt = artworkAlt(artwork, (values) => t('common:artworkAlt', values)) || t('common:missingImage')
            const described = question.artworks.length > 1 ? t('common:imagePosition', { position: index + 1, alt }) : alt
            return (
              <li key={artwork.id} className="shot">
                <img src={artwork.imageUrl || MISSING_IMAGE} alt={described} />
                {question.artworks.length > 1 ? (
                  <span className="shotIndex" aria-hidden="true">
                    {index + 1}
                  </span>
                ) : null}
              </li>
            )
          })}
        </ul>
      ) : null}
      {options ? (
        <QuizChoices
          legend={question.prompt || t('quiz:promptFallback')}
          name={question.id}
          options={options}
          selectedId={selectedId}
          onSelect={(id) => {
            setLocalError(null)
            onSelect(id)
          }}
          correctLabel={t('quiz:correct')}
          wrongLabel={t('quiz:wrong')}
          {...(revealed ? { phase: 'revealed' as const, correctId: correctId || selectedId || options[0].id } : { phase: 'idle' as const })}
        />
      ) : inputKind ? (
        <form
          className="stack"
          onSubmit={(event) => {
            event.preventDefault()
            submit()
          }}
        >
          <TextField
            label={inputKind === 'author' ? t('quiz:authorLabel') : t('quiz:titleLabel')}
            hint={inputKind === 'author' ? t('quiz:authorHint') : t('quiz:titleHint')}
            value={text}
            onChange={(value) => onText(value.slice(0, 100))}
            name={inputKind}
            disabled={revealed || pending}
          />
        </form>
      ) : (
        <NoticeFallback />
      )}
      {localError ? (
        <p className="fieldError" role="alert">
          {localError}
        </p>
      ) : null}
      {answer ? (
        <div aria-live="polite">
          <p className="mark">{answer.correct ? t('home:correctStatus') : t('home:wrongStatus')}</p>
          {answer.practice ? <p className="note">{t('home:practice')}</p> : null}
          {answer.coins !== null || answer.shards !== null ? (
            <p className="note">
              {t('home:reward', { coins: answer.coins ?? 0, shards: answer.shards ?? 0 })}
            </p>
          ) : null}
          <ExplanationPanel
            title={t('quiz:explanationTitle')}
            body={answer.explanation || t('quiz:explanationEmpty')}
            linkLabel={t('common:openEncyclopedia')}
            onLink={onExplain}
          />
          <div className="actions">
            <Button onClick={onContinue}>{t('common:continue')}</Button>
          </div>
        </div>
      ) : (
        <div className="actions">
          <Button onClick={submit} disabled={pending}>
            {t('quiz:submit')}
          </Button>
        </div>
      )}
    </div>
  )
}

function NoticeFallback() {
  const { t } = useTranslation('quiz')
  return <p className="note">{t('unavailable')}</p>
}
