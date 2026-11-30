import { Button } from '@heartgallery/ui'
import { useEffect, useState } from 'react'
import { useNavigate } from 'react-router-dom'

import { ImportPatchbay, type PatchColumn, type PatchField, type PatchMapping } from '@/components/ui/import-patchbay'
import { Page, usePageTitle } from '../../components/Chrome'
import { initials } from '../../lib/portrait'
import { WHOSE_QUESTIONS } from './catalog'
import styles from './Beta.module.css'

export function BetaTestPage() {
  const navigate = useNavigate()
  return (
    <Page title="Бета-тест" lead="Два черновика: соединить пары и узнать работу по картине.">
      <div className={styles.menu}>
        <div>
          <button type="button" className={styles.menuButton} onClick={() => navigate('/beta-test/match')}>
            тест-два конца
          </button>
          <p className={styles.menuHint}>Название с автором, автор с годом рождения и другие пары.</p>
        </div>
        <div>
          <button type="button" className={styles.menuButton} onClick={() => navigate('/beta-test/whose')}>
            тест-чья работа?
          </button>
          <p className={styles.menuHint}>Картина по центру. Снизу четыре ответа: автор, стиль или название.</p>
        </div>
      </div>
    </Page>
  )
}

const WORKS = [
  { id: 'jug', title: 'Молодая женщина с кувшином воды', author: 'Ян Вермеер', born: '1632', year: '1657', style: 'Золотой век Голландии' },
  { id: 'ave', title: 'Аве Мария', author: 'Поль Гоген', born: '1848', year: '1891', style: 'Постимпрессионизм' },
  { id: 'whale', title: 'Китобойное судно', author: 'Уильям Тёрнер', born: '1775', year: '1840', style: 'Романтизм' },
  { id: 'venus', title: 'Венера и Адонис', author: 'Тициан', born: '1488', year: '1550', style: 'Возрождение' },
  { id: 'pareja', title: 'Портрет Хуана де Парехи', author: 'Диего Веласкес', born: '1599', year: '1650', style: 'Барокко' },
]

const FIELD_SHIFT = [2, 0, 4, 1, 3]

const ROUNDS: {
  id: string
  title: string
  fileName: string
  left: (work: (typeof WORKS)[number]) => string
  right: (work: (typeof WORKS)[number]) => string
  samples: (work: (typeof WORKS)[number]) => string[]
}[] = [
  {
    id: 'title-author',
    title: 'Название и автор',
    fileName: 'название — автор',
    left: (work) => work.title,
    right: (work) => work.author,
    samples: (work) => [work.year, work.style],
  },
  {
    id: 'author-born',
    title: 'Автор и год рождения',
    fileName: 'автор — год рождения',
    left: (work) => work.author,
    right: (work) => work.born,
    samples: (work) => [work.title],
  },
  {
    id: 'title-style',
    title: 'Название и стиль',
    fileName: 'название — стиль',
    left: (work) => work.title,
    right: (work) => work.style,
    samples: (work) => [work.author, work.year],
  },
  {
    id: 'title-year',
    title: 'Название и год',
    fileName: 'название — год картины',
    left: (work) => work.title,
    right: (work) => work.year,
    samples: (work) => [work.author, work.style],
  },
]

function roundBoard(round: (typeof ROUNDS)[number]): { columns: PatchColumn[]; fields: PatchField[]; answer: PatchMapping } {
  const columns = WORKS.map((work) => ({ id: `c-${work.id}`, name: round.left(work), samples: round.samples(work) }))
  const fields = FIELD_SHIFT.map((index) => WORKS[index]).map((work) => ({
    id: `f-${work.id}`,
    label: round.right(work),
    required: true,
  }))
  const answer: PatchMapping = {}
  for (const work of WORKS) answer[`f-${work.id}`] = `c-${work.id}`
  return { columns, fields, answer }
}

export function BetaMatchPage() {
  const navigate = useNavigate()
  usePageTitle('тест-два конца')
  const [roundId, setRoundId] = useState(ROUNDS[0].id)
  const [mapping, setMapping] = useState<PatchMapping>({})
  const [note, setNote] = useState<string | null>(null)
  const round = ROUNDS.find((item) => item.id === roundId) ?? ROUNDS[0]
  const board = roundBoard(round)

  function openRound(id: string) {
    setRoundId(id)
    setMapping({})
    setNote(null)
  }

  return (
    <div className={styles.stage}>
      <button type="button" className={`textButton ${styles.back}`} onClick={() => navigate('/beta-test')}>
        К бета-тесту
      </button>
      <div className={styles.rounds} role="tablist" aria-label="Вид сопоставления">
        {ROUNDS.map((item) => {
          const on = item.id === round.id
          return (
            <button
              key={item.id}
              type="button"
              role="tab"
              aria-selected={on}
              className={on ? `${styles.round} ${styles.roundOn}` : styles.round}
              onClick={() => openRound(item.id)}
            >
              {item.title}
            </button>
          )
        })}
      </div>
      <ImportPatchbay
        key={round.id}
        columns={board.columns}
        fields={board.fields}
        value={mapping}
        onValueChange={(next) => {
          setMapping(next)
          setNote(null)
        }}
        onConfirm={(next) => {
          const ok = board.fields.filter((field) => next[field.id] === board.answer[field.id]).length
          setNote(ok === board.fields.length ? 'Все пары верны.' : `Верно ${ok} из ${board.fields.length}.`)
        }}
        fileName={round.fileName}
        rowCount={WORKS.length}
        showSamples
        showKinds={false}
        confirmLabel="Проверить"
        autoPatchLabel="Подсказать"
      />
      {note ? (
        <p className={styles.caption} role="status">
          {note}
        </p>
      ) : null}
    </div>
  )
}

function Painting({ src }: { src: string }) {
  const [failed, setFailed] = useState(false)
  useEffect(() => {
    setFailed(false)
  }, [src])
  if (failed) return <div className={styles.plateMissing}>Репродукция не открылась</div>
  return <img className={styles.plate} src={src} alt="" onError={() => setFailed(true)} />
}

function Face({ src, name }: { src: string | null; name: string }) {
  const [failed, setFailed] = useState(false)
  useEffect(() => {
    setFailed(false)
  }, [src])
  if (!src || failed) return <span className={styles.avatarFallback}>{initials(name)}</span>
  return <img className={styles.avatarImg} src={src} alt="" onError={() => setFailed(true)} />
}

function choiceState(optionId: string, answerId: string, picked: string | null) {
  if (!picked) return undefined
  if (optionId === answerId) return 'correct'
  if (optionId === picked) return 'wrong'
  return undefined
}

export function BetaWhosePage() {
  const navigate = useNavigate()
  const [step, setStep] = useState(0)
  const [picked, setPicked] = useState<string | null>(null)
  const [correctCount, setCorrectCount] = useState(0)
  const question = WHOSE_QUESTIONS[step]

  function restart() {
    setStep(0)
    setPicked(null)
    setCorrectCount(0)
  }

  function choose(id: string) {
    if (!question || picked) return
    setPicked(id)
    if (id === question.answerId) setCorrectCount((count) => count + 1)
  }

  if (!question) {
    return (
      <Page title="тест-чья работа?" lead="Итог этой попытки.">
        <div className={styles.whose}>
          <p className={styles.score}>
            {correctCount} из {WHOSE_QUESTIONS.length}
          </p>
          <div className="actions">
            <Button onClick={restart}>Ещё раз</Button>
            <Button variant="quiet" onClick={() => navigate('/beta-test')}>
              К бета-тесту
            </Button>
          </div>
        </div>
      </Page>
    )
  }

  const revealed = picked !== null

  return (
    <Page title="тест-чья работа?" lead="Выберите один ответ из четырёх.">
      <button type="button" className="textButton" onClick={() => navigate('/beta-test')}>
        К бета-тесту
      </button>
      <div className={styles.whose}>
        <p className={styles.progress}>
          {step + 1} из {WHOSE_QUESTIONS.length}
        </p>
        <h2 className={styles.ask}>{question.prompt}</h2>
        <figure
          className={styles.frame}
          role="img"
          aria-label={revealed ? question.caption : 'Репродукция картины'}
        >
          <Painting src={question.image} />
        </figure>
        <div className={styles.choices} data-kind={question.kind} role="group" aria-label={question.prompt}>
          {question.options.map((option) => (
            <button
              key={option.id}
              type="button"
              className={styles.choice}
              data-kind={question.kind}
              data-state={choiceState(option.id, question.answerId, picked)}
              aria-pressed={picked === option.id}
              onClick={() => choose(option.id)}
            >
              {question.kind === 'author' ? <Face src={option.portrait} name={option.label} /> : null}
              <span>{option.label}</span>
            </button>
          ))}
        </div>
        {revealed ? (
          <p className={styles.caption} role="status">
            {picked === question.answerId ? 'Верно. ' : 'Мимо. '}
            {question.caption}
          </p>
        ) : null}
        {revealed ? (
          <Button
            onClick={() => {
              setPicked(null)
              setStep((value) => value + 1)
            }}
          >
            {step + 1 === WHOSE_QUESTIONS.length ? 'К итогу' : 'Дальше'}
          </Button>
        ) : null}
      </div>
    </Page>
  )
}
