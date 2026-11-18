import { Button, PackOpener, TextField } from '@heartgallery/ui'
import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router-dom'

import { api } from '../api/client'
import { conflictInfo } from '../api/errors'
import type { AnswerResult, OpenedCard, Question, StyleSummary } from '../api/types'
import { Failure, Notice, Page, Section } from '../components/Chrome'
import { QuestionView } from '../components/QuestionView'
import { artworkAlt, duplicateCaption, toPackCard } from '../lib/present'
import { useSession } from '../session'

const QUESTION_TOTAL = 3

type Step = 'welcome' | 'style' | 'quiz' | 'pack'

export function OnboardingPage() {
  const { t } = useTranslation(['onboarding', 'common', 'packs'])
  const navigate = useNavigate()
  const session = useSession()
  const [step, setStep] = useState<Step>('welcome')
  const [styles, setStyles] = useState<StyleSummary[]>([])
  const [chosen, setChosen] = useState<StyleSummary | null>(null)
  const [index, setIndex] = useState(0)
  const [question, setQuestion] = useState<Question | null>(null)
  const [answer, setAnswer] = useState<AnswerResult | null>(null)
  const [selectedId, setSelectedId] = useState<string | null>(null)
  const [text, setText] = useState('')
  const [pending, setPending] = useState(false)
  const [error, setError] = useState<unknown>(null)
  const [rewardCoins, setRewardCoins] = useState<number | null>(null)
  const [cost, setCost] = useState<number | null>(null)
  const [size, setSize] = useState<number | null>(null)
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

  async function beginQuiz() {
    setStep('quiz')
    setIndex(0)
    await loadQuestion()
  }

  async function start() {
    setPending(true)
    setError(null)
    try {
      if (!session.profile) {
        const profile = await api.createGuest()
        session.setProfile(profile)
      }
      const listed = await api.listStyles()
      const openable = listed.filter((style) => style.status === 'ready' && !style.opened)
      setStyles(openable)
      if (openable.length === 0) {
        const opened = listed.find((style) => style.opened) ?? null
        setChosen(opened)
        await beginQuiz()
        return
      }
      setStep('style')
    } catch (caught) {
      setError(caught)
      setStep('style')
    } finally {
      setPending(false)
    }
  }

  async function chooseStyle(style: StyleSummary) {
    setPending(true)
    setError(null)
    setChosen(style)
    try {
      await api.openStyle(style.slug, 'starter')
      await session.refresh()
      await beginQuiz()
    } catch (caught) {
      if (conflictInfo(caught)?.code === 'starter_not_allowed') {
        await beginQuiz()
        return
      }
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
      if (result.coins !== null) {
        setRewardCoins((current) => (current ?? 0) + result.coins!)
      }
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
        setCost(odds.genreCost)
        setSize(odds.genreSize)
      } catch (caught) {
        setError(caught)
      }
      return
    }
    setIndex((value) => value + 1)
    await loadQuestion()
  }

  async function openPack() {
    if (!chosen) return
    setPending(true)
    setError(null)
    try {
      const opened = await api.openPack({ genre_slug: chosen.slug, pack_type: 'genre' })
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

  function finish() {
    const slug = chosen?.slug
    navigate(slug ? `/home?style=${encodeURIComponent(slug)}` : '/home')
  }

  const packCards = cards.map((card) =>
    toPackCard(card, {
      rarity: t(`common:rarity.${card.artwork.rarity}`),
      alt: artworkAlt(card.artwork, (values) => t('common:artworkAlt', values)) || t('common:missingImage'),
      artist: t('common:artistUnknown'),
      year: t('common:yearUnknown'),
      newLabel: t('packs:newCard'),
      earlyLabel: t('packs:earlyCard'),
      duplicateText: card.isNew
        ? ''
        : duplicateCaption(
            card,
            (count, shards) => t('packs:duplicateLine', { count, shards }),
            t('packs:duplicateOnly'),
          ),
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

      {step === 'style' ? (
        <Section title={t('onboarding:styleTitle')}>
          <p className="note">{t('onboarding:styleLead')}</p>
          {pending && styles.length === 0 && !error ? <Notice kind="loading">{t('common:loading')}</Notice> : null}
          {error ? <Failure error={error} onRetry={() => void start()} /> : null}
          {!pending && styles.length === 0 && !error ? <Notice kind="empty">{t('onboarding:styleEmpty')}</Notice> : null}
          <div className="styleGrid">
            {styles.map((style) => (
              <article key={style.slug} className="stack">
                <h3>{style.title}</h3>
                {style.description ? <p className="note">{style.description}</p> : null}
                {style.examples.length > 0 ? (
                  <ul className="styleExamples">
                    {style.examples.map((example) => (
                      <li key={example.id}>
                        <img src={example.imageUrl} alt={example.title} />
                        <span>{example.title}</span>
                      </li>
                    ))}
                  </ul>
                ) : null}
                <Button disabled={pending} onClick={() => void chooseStyle(style)}>
                  {t('onboarding:chooseStyle', { title: style.title })}
                </Button>
              </article>
            ))}
          </div>
          {styles.length === 0 && !pending ? (
            <div className="actions">
              <Button onClick={() => void beginQuiz()}>{t('common:continue')}</Button>
            </div>
          ) : null}
        </Section>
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
          {chosen ? <p className="note">{t('onboarding:packStyle', { title: chosen.title })}</p> : null}
          {rewardCoins !== null ? <p className="note">{t('onboarding:rewardCoins', { count: rewardCoins })}</p> : null}
          <p className="note">{t('packs:rarityNote')}</p>
          {size !== null && cost !== null ? <p className="note">{t('packs:genrePrice', { size, cost })}</p> : null}
          {error ? <Failure error={error} onRetry={() => void openPack()} /> : null}
          {!chosen ? <Notice kind="empty">{t('onboarding:noGenres')}</Notice> : null}
          <div className="actions">
            <Button onClick={() => void openPack()} disabled={!chosen || pending}>
              {cost !== null ? t('packs:open', { cost }) : t('onboarding:openPack')}
            </Button>
          </div>
          <PackOpener
            cards={packCards}
            emptyMessage={cost !== null ? t('packs:emptyPack', { cost }) : t('onboarding:openPack')}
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
          <div className="actions">
            <Button variant="quiet" onClick={finish}>
              {t('onboarding:homeLink')}
            </Button>
          </div>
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
              <Button variant="quiet" onClick={finish}>
                {t('onboarding:homeLink')}
              </Button>
            </div>
          </form>
        </Section>
      ) : null}
    </Page>
  )
}
