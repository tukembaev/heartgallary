import { Button, PackOpener, TextField } from '@heartgallery/ui'
import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router-dom'

import { api } from '../api/client'
import { isNotImplemented } from '../api/errors'
import type { AnswerResult, GenreRef, OpenedCard, Question } from '../api/types'
import { Failure, Notice, Page, Section } from '../components/Chrome'
import { QuestionView } from '../components/QuestionView'
import { artworkAlt, toPackCard } from '../lib/present'
import { useSession } from '../session'

const QUESTION_TOTAL = 3

export function OnboardingPage() {
  const { t } = useTranslation(['onboarding', 'common', 'packs'])
  const navigate = useNavigate()
  const session = useSession()
  const [step, setStep] = useState<'welcome' | 'quiz' | 'pack'>('welcome')
  const [index, setIndex] = useState(0)
  const [question, setQuestion] = useState<Question | null>(null)
  const [answer, setAnswer] = useState<AnswerResult | null>(null)
  const [selectedId, setSelectedId] = useState<string | null>(null)
  const [text, setText] = useState('')
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<unknown>(null)
  const [genres, setGenres] = useState<GenreRef[]>([])
  const [slug, setSlug] = useState('')
  const [cost, setCost] = useState(100)
  const [size, setSize] = useState(5)
  const [cards, setCards] = useState<OpenedCard[]>([])
  const [email, setEmail] = useState('')
  const [emailError, setEmailError] = useState('')
  const [linkSent, setLinkSent] = useState(false)

  async function loadQuestion() {
    setPending(true)
    setError(null)
    setAnswer(null)
    setSelectedId(null)
    setText('')
    try {
      const next = await api.nextTask({ mode: 'style', onboarding: true })
      setQuestion(next)
    } catch (caught) {
      setQuestion(null)
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  async function start() {
    setPending(true)
    setError(null)
    try {
      if (!session.profile) {
        const profile = await api.createGuest()
        session.setProfile(profile)
      }
      setStep('quiz')
      setIndex(0)
      await loadQuestion()
    } catch (caught) {
      setStep('quiz')
      setError(caught)
      setPending(false)
    }
  }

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
    } catch (caught) {
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  async function continueQuiz() {
    if (index >= QUESTION_TOTAL - 1) {
      setStep('pack')
      await session.refresh()
      try {
        const odds = await api.getPackOdds()
        setCost(odds.genreCost || 100)
        setSize(odds.genreSize || 5)
        const list = odds.genres.length > 0 ? odds.genres : await api.getCollection()
        setGenres(list)
        setSlug(list[0]?.slug ?? '')
      } catch (caught) {
        if (!isNotImplemented(caught)) setError(caught)
        try {
          const list = await api.getCollection()
          setGenres(list)
          setSlug(list[0]?.slug ?? '')
        } catch (genreError) {
          setError(genreError)
        }
      }
      return
    }
    setIndex((value) => value + 1)
    await loadQuestion()
  }

  async function openPack() {
    if (!slug) return
    setPending(true)
    setError(null)
    try {
      const opened = await api.openPack({ genre_slug: slug, pack_type: 'genre' })
      setCards(opened.cards)
      await session.refresh()
    } catch (caught) {
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  async function sendLink() {
    const value = email.trim()
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(value)) {
      setEmailError(t('onboarding:emailError'))
      return
    }
    setEmailError('')
    setPending(true)
    setError(null)
    try {
      await api.requestMagicLink(value)
      setLinkSent(true)
    } catch (caught) {
      setError(caught)
    } finally {
      setPending(false)
    }
  }

  const packCards = cards.map((card) =>
    toPackCard(card, {
      rarity: t(`common:rarity.${card.artwork.rarity}`),
      alt: artworkAlt(card.artwork, (values) => t('common:artworkAlt', values)) || t('common:missingImage'),
      artist: t('common:artistUnknown'),
      year: t('common:yearUnknown'),
      newLabel: t('packs:newCard'),
      earlyLabel: t('packs:earlyCard'),
      duplicateText: t('packs:duplicateShards', { count: card.shards }),
    }),
  )

  const showSave = step === 'pack' || (step === 'quiz' && !question)

  return (
    <Page title={t('onboarding:title')} lead={t('onboarding:lead')} busy={pending}>
      {step === 'welcome' ? (
        <div className="actions">
          <Button onClick={() => void start()} disabled={pending || session.status === 'loading'}>
            {t('onboarding:start')}
          </Button>
        </div>
      ) : null}

      {step === 'quiz' ? (
        <Section title={t('onboarding:questionStep', { current: index + 1, total: QUESTION_TOTAL })}>
          {pending && !question ? <Notice kind="loading">{t('common:loading')}</Notice> : null}
          {error ? <Failure error={error} onRetry={() => void (question ? submit() : loadQuestion())} /> : null}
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
                const artworkId = answer?.artworkId ?? question.artworks[0]?.id
                if (artworkId) navigate(`/encyclopedia/artwork/${artworkId}`)
              }}
            />
          ) : null}
        </Section>
      ) : null}

      {step === 'pack' ? (
        <Section title={t('onboarding:packTitle')}>
          <p className="note">{t('onboarding:packLead')}</p>
          <p className="note">{t('packs:rarityNote')}</p>
          <p className="note">{t('packs:genrePrice', { size, cost })}</p>
          {genres.length > 0 ? (
            <div className="actions" role="group" aria-label={t('onboarding:genrePick')}>
              {genres.map((genre) => (
                <Button
                  key={genre.slug}
                  variant={genre.slug === slug ? 'primary' : 'quiet'}
                  aria-pressed={genre.slug === slug}
                  onClick={() => setSlug(genre.slug)}
                >
                  {genre.name}
                </Button>
              ))}
            </div>
          ) : (
            <Notice kind="empty">{t('onboarding:noGenres')}</Notice>
          )}
          {error ? <Failure error={error} onRetry={() => void openPack()} /> : null}
          <div className="actions">
            <Button onClick={() => void openPack()} disabled={!slug || pending}>
              {t('packs:open', { cost })}
            </Button>
          </div>
          <PackOpener
            cards={packCards}
            emptyMessage={t('packs:emptyPack', { cost })}
            nextLabel={t('packs:next')}
            doneLabel={t('packs:done')}
            skipLabel={t('packs:skip')}
            backLabel={t('packs:back')}
            learnMoreLabel={t('packs:learnMore')}
            summaryTitle={t('packs:summary')}
            formatProgress={(current, total) => t('packs:progress', { current, total })}
            onLearnMore={(card) => {
              const source = cards.find((item) => item.id === card.id)
              const artworkId = source?.artwork.id
              if (artworkId) navigate(`/encyclopedia/artwork/${artworkId}`)
            }}
          />
        </Section>
      ) : null}

      {showSave ? (
        <Section title={t('onboarding:saveTitle')}>
          <p className="note">{t('onboarding:saveLead')}</p>
          {linkSent ? <Notice kind="pending">{t('onboarding:linkSent')}</Notice> : null}
          <form
            className="stack"
            onSubmit={(event) => {
              event.preventDefault()
              void sendLink()
            }}
          >
            <TextField
              label={t('onboarding:email')}
              hint={t('onboarding:emailHint')}
              value={email}
              onChange={setEmail}
              name="email"
              autoComplete="email"
              error={emailError || undefined}
              required
            />
            <div className="actions">
              <Button type="submit" disabled={pending}>
                {t('onboarding:sendLink')}
              </Button>
              <Button variant="quiet" onClick={() => navigate('/home')}>
                {t('onboarding:homeLink')}
              </Button>
            </div>
          </form>
        </Section>
      ) : null}
    </Page>
  )
}
