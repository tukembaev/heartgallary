/** Rarity means drop frequency, not artistic value. */
import { useState } from 'react'
import {
  ArtworkCard,
  Button,
  CollectionMeter,
  EnergyMeter,
  ExplanationPanel,
  HuntScale,
  IconButton,
  HoverCard,
  Modal,
  MuseumSlots,
  NodeModal,
  StarRating,
  UnlockReveal,
  PackOpener,
  QuizChoices,
  ResourcePills,
  SwipeDeck,
  TabBar,
  TextField,
} from '../index'
import type {
  ArtworkCardProps,
  MuseumSlotsProps,
  PackCard,
  QuizOptions,
  SwipeDirection,
} from '../index'
import { MarkIcon } from '../icons'
import { studyPlate } from './plates'
import styles from './Preview.module.css'

const RARITY_NOTE =
  'Редкость показывает, как часто карточка выпадает, а не насколько картина хороша'

const plates = {
  sand: studyPlate('#c6ad86', 'I'),
  sage: studyPlate('#9aab98', 'II'),
  clay: studyPlate('#c4896a', 'III'),
  stone: studyPlate('#8e8678', 'IV'),
  mist: studyPlate('#d9cbb6', 'V'),
}

const studies: ArtworkCardProps[] = [
  {
    imageUrl: plates.sand,
    alt: 'Однотонная песочная пластина с двойной рамкой',
    title: 'Пластина I',
    artist: 'Мастерская',
    year: '1881',
    rarity: 'common',
    rarityLabel: 'Обычная',
    badge: 'none',
  },
  {
    imageUrl: plates.sage,
    alt: 'Однотонная шалфейная пластина с двойной рамкой',
    title: 'Пластина II',
    artist: 'Мастерская',
    year: '1884',
    rarity: 'rare',
    rarityLabel: 'Редкая',
    badge: 'none',
  },
  {
    imageUrl: plates.clay,
    alt: 'Однотонная глиняная пластина с двойной рамкой',
    title: 'Пластина III',
    artist: 'Мастерская',
    year: '1890',
    rarity: 'epic',
    rarityLabel: 'Эпическая',
    badge: 'none',
  },
  {
    imageUrl: plates.stone,
    alt: 'Однотонная каменная пластина с двойной рамкой',
    title: 'Пластина IV',
    artist: 'Мастерская',
    year: '1902',
    rarity: 'legendary',
    rarityLabel: 'Легендарная',
    badge: 'none',
  },
]

const packCards: PackCard[] = [
  {
    id: 'pack-1',
    imageUrl: plates.sand,
    alt: 'Однотонная песочная пластина с двойной рамкой',
    title: 'Пластина I',
    artist: 'Мастерская',
    year: '1881',
    rarity: 'common',
    rarityLabel: 'Обычная',
    badge: 'new',
    newLabel: 'Новая',
  },
  {
    id: 'pack-2',
    imageUrl: plates.sage,
    alt: 'Однотонная шалфейная пластина с двойной рамкой',
    title: 'Пластина II',
    artist: 'Мастерская',
    year: '1884',
    rarity: 'rare',
    rarityLabel: 'Редкая',
    badge: 'none',
  },
  {
    id: 'pack-3',
    imageUrl: plates.clay,
    alt: 'Однотонная глиняная пластина с двойной рамкой',
    title: 'Пластина III',
    artist: 'Мастерская',
    year: '1890',
    rarity: 'epic',
    rarityLabel: 'Эпическая',
    badge: 'duplicate',
    duplicateText: 'Дубликат: +50 осколков',
  },
  {
    id: 'pack-4',
    imageUrl: plates.stone,
    alt: 'Однотонная каменная пластина с двойной рамкой',
    title: 'Пластина IV',
    artist: 'Мастерская',
    year: '1902',
    rarity: 'legendary',
    rarityLabel: 'Легендарная',
    badge: 'new',
    newLabel: 'Новая',
  },
  {
    id: 'pack-5',
    imageUrl: plates.mist,
    alt: 'Однотонная туманная пластина с двойной рамкой',
    title: 'Пластина V',
    artist: 'Мастерская',
    year: '1877',
    rarity: 'rare',
    rarityLabel: 'Редкая',
    badge: 'duplicate',
    duplicateText: 'Дубликат: +15 осколков',
  },
]

const centuryOptions = [
  { id: '17', label: 'XVII век' },
  { id: '18', label: 'XVIII век' },
  { id: '19', label: 'XIX век' },
  { id: '20', label: 'XX век' },
] as const satisfies QuizOptions

const swipeCards = [
  {
    imageUrl: plates.clay,
    alt: 'Однотонная глиняная пластина с двойной рамкой',
    title: 'Пластина III',
    artist: 'Мастерская',
  },
  {
    imageUrl: plates.sage,
    alt: 'Однотонная шалфейная пластина с двойной рамкой',
    title: 'Пластина II',
    artist: 'Мастерская',
  },
  {
    imageUrl: plates.mist,
    alt: 'Однотонная туманная пластина с двойной рамкой',
    title: 'Пластина V',
    artist: 'Мастерская',
  },
]

const museumSlots: MuseumSlotsProps['slots'] = [
  {
    id: 'slot-1',
    imageUrl: plates.sand,
    alt: 'Однотонная песочная пластина с двойной рамкой',
    title: 'Пластина I',
  },
  null,
  {
    id: 'slot-3',
    imageUrl: plates.stone,
    alt: 'Однотонная каменная пластина с двойной рамкой',
    title: 'Пластина IV',
  },
  null,
  null,
]

const tabs = [
  { id: 'folio', label: 'Главная' },
  { id: 'packs', label: 'Паки' },
  { id: 'collection', label: 'Коллекция' },
  { id: 'explore', label: 'Поиск' },
  { id: 'hall', label: 'Зал' },
] as const

const swipeLabels: Record<SwipeDirection, string> = {
  like: 'Нравится',
  hunt: 'Охота',
  dislike: 'Не нравится',
  skip: 'Пропуск',
}

function CatalogueNote({ text }: { text: string }) {
  return <p className={styles.note}>{text}</p>
}

export function Preview() {
  const [tab, setTab] = useState<(typeof tabs)[number]['id']>('folio')
  const [marked, setMarked] = useState(false)
  const [packKey, setPackKey] = useState(0)
  const [followUp, setFollowUp] = useState('Кнопка «Узнать больше» пока не нажата.')
  const [answer, setAnswer] = useState<string | null>(null)
  const [swipeIndex, setSwipeIndex] = useState(0)
  const [previousIndex, setPreviousIndex] = useState<number | null>(null)
  const [lastSwipe, setLastSwipe] = useState('Жест ещё не выбран.')
  const [museumIndex, setMuseumIndex] = useState<number | null>(null)
  const [artistName, setArtistName] = useState('')
  const [artistError, setArtistError] = useState<string | undefined>()
  const [modalOpen, setModalOpen] = useState(false)
  const [nodeOpen, setNodeOpen] = useState(false)
  const [revealOpen, setRevealOpen] = useState(false)
  const [caption, setCaption] = useState('')

  const currentSwipe = swipeCards[swipeIndex] ?? swipeCards[0]
  const activeTab = tabs.find((item) => item.id === tab)

  if (!currentSwipe) return null

  return (
    <div className={styles.page}>
      <header className={styles.masthead}>
        <p className={styles.kicker}>Бумажная витрина</p>
        <h1 className={styles.title}>Heart Gallery</h1>
        <CatalogueNote text={RARITY_NOTE} />
      </header>

      <section className={styles.section} aria-labelledby="tabs-title">
        <h2 id="tabs-title" className={styles.sectionTitle}>
          Пять вкладок
        </h2>
        <div className={styles.sheet}>
          <TabBar
            label="Разделы витрины"
            tabs={tabs}
            value={tab}
            onChange={(id) => {
              const next = tabs.find((item) => item.id === id)
              if (next) setTab(next.id)
            }}
          />
        </div>
        <p className={styles.choice}>Сейчас открыта вкладка «{activeTab?.label}».</p>
      </section>

      <section className={styles.section} aria-labelledby="resources-title">
        <h2 id="resources-title" className={styles.sectionTitle}>
          Энергия и ресурсы
        </h2>
        <div className={styles.split}>
          <EnergyMeter
            amount={14}
            max={20}
            label="Энергия"
            nextPointLabel="Следующая единица через 18 минут"
          />
          <ResourcePills coins={240} shards={35} coinsLabel="Монеты" shardsLabel="Осколки" />
        </div>
      </section>

      <section className={styles.section} aria-labelledby="rarity-title">
        <h2 id="rarity-title" className={styles.sectionTitle}>
          Четыре редкости
        </h2>
        <p className={styles.lede}>{RARITY_NOTE}</p>
        <div className={styles.rarityGrid}>
          {studies.map((study) => (
            <ArtworkCard key={study.rarity} {...study} />
          ))}
        </div>
      </section>

      <section className={styles.section} aria-labelledby="pack-title">
        <h2 id="pack-title" className={styles.sectionTitle}>
          Пак из пяти карточек
        </h2>
        <PackOpener
          key={packKey}
          cards={packCards}
          emptyMessage="В этом паке нет карточек."
          nextLabel="Далее"
          doneLabel="Продолжить"
          skipLabel="Пропустить"
          backLabel="Назад"
          learnMoreLabel="Узнать больше"
          summaryTitle="Ваши карточки"
          formatProgress={(current, total) => `Ваши карточки: ${current}/${total}`}
          onLearnMore={(card) => {
            setFollowUp(`Энциклопедия не открывается сама. Запрос: ${card.title}.`)
          }}
        />
        <div className={styles.row}>
          <Button variant="quiet" onClick={() => setPackKey((value) => value + 1)}>
            Собрать снова
          </Button>
        </div>
        <p className={styles.choice} role="status">
          {followUp}
        </p>
        <div className={styles.quietBlock}>
          <h3 className={styles.sectionTitle}>Пустой список</h3>
          <PackOpener
            cards={[]}
            emptyMessage="В этом паке нет карточек."
            nextLabel="Далее"
            doneLabel="Продолжить"
            skipLabel="Пропустить"
            backLabel="Назад"
            learnMoreLabel="Узнать больше"
            summaryTitle="Ваши карточки"
            formatProgress={(current, total) => `Ваши карточки: ${current}/${total}`}
            onLearnMore={() => undefined}
          />
        </div>
      </section>

      <section className={styles.section} aria-labelledby="quiz-title">
        <h2 id="quiz-title" className={styles.sectionTitle}>
          Вопрос до и после ответа
        </h2>
        <div className={styles.quizGrid}>
          <div>
            <p className={styles.lede}>До ответа</p>
            <QuizChoices
              legend="Какой век ближе к этой манере?"
              name="century-idle"
              options={centuryOptions}
              selectedId={answer}
              onSelect={setAnswer}
              phase="idle"
              correctLabel="Верно"
              wrongLabel="Неверно"
            />
          </div>
          <div>
            <p className={styles.lede}>После ответа</p>
            <QuizChoices
              legend="Какой век ближе к этой манере?"
              name="century-revealed"
              options={centuryOptions}
              selectedId="18"
              onSelect={() => undefined}
              phase="revealed"
              correctId="19"
              correctLabel="Верно"
              wrongLabel="Неверно"
            />
          </div>
        </div>
      </section>

      <section className={styles.section} aria-labelledby="explain-title">
        <h2 id="explain-title" className={styles.sectionTitle}>
          Разбор
        </h2>
        <ExplanationPanel
          title="На что смотреть"
          body="Короткий разбор держится на двух-трёх предложениях и остаётся на экране после любого ответа. Здесь цвет лежит отдельными пятнами, а контур не обведён жёсткой линией. Кнопка только вызывает переданное действие."
          linkLabel="Узнать больше"
          onLink={() => {
            setFollowUp('Разбор просит энциклопедию и остаётся на этой странице.')
          }}
        />
      </section>

      <section className={styles.section} aria-labelledby="swipe-title">
        <h2 id="swipe-title" className={styles.sectionTitle}>
          Свайп
        </h2>
        <SwipeDeck
          imageUrl={currentSwipe.imageUrl}
          alt={currentSwipe.alt}
          title={currentSwipe.title}
          artist={currentSwipe.artist}
          deckLabel="Карточка для оценки"
          hint="Стрелки: вправо — нравится, вверх — охота, влево — не нравится, вниз — пропуск. Вернуть — отдельная кнопка."
          likeLabel={swipeLabels.like}
          huntLabel={swipeLabels.hunt}
          dislikeLabel={swipeLabels.dislike}
          skipLabel={swipeLabels.skip}
          undoLabel="Вернуть"
          undoDisabled={previousIndex === null}
          onUndo={() => {
            if (previousIndex === null) return
            setSwipeIndex(previousIndex)
            setPreviousIndex(null)
            setLastSwipe('Последний жест отменён.')
          }}
          onAction={(action) => {
            setPreviousIndex(swipeIndex)
            setLastSwipe(swipeLabels[action])
            setSwipeIndex((value) => (value + 1) % swipeCards.length)
          }}
        />
        <p className={styles.choice} role="status">
          {lastSwipe}
        </p>
      </section>

      <section className={styles.section} aria-labelledby="progress-title">
        <h2 id="progress-title" className={styles.sectionTitle}>
          Коллекция и охота
        </h2>
        <div className={styles.split}>
          <CollectionMeter label="Импрессионизм" value={12} total={150} />
          <HuntScale
            progress={4}
            goal={10}
            caption="Гарантия охоты: паки жанра без цели"
          />
        </div>
      </section>

      <section className={styles.section} aria-labelledby="museum-title">
        <h2 id="museum-title" className={styles.sectionTitle}>
          Пять слотов музея
        </h2>
        <MuseumSlots
          label="Витрина музея"
          emptyLabel="Пусто"
          slots={museumSlots}
          onSelect={setMuseumIndex}
        />
        <p className={styles.choice}>
          {museumIndex === null ? 'Слот ещё не выбран.' : `Выбран слот ${museumIndex + 1}.`}
        </p>
      </section>

      <section className={styles.section} aria-labelledby="controls-title">
        <h2 id="controls-title" className={styles.sectionTitle}>
          Поля и кнопки
        </h2>
        <div className={styles.stack}>
          <div className={styles.row}>
            <Button onClick={() => setMarked(true)}>Основная</Button>
            <Button variant="quiet" onClick={() => setMarked(false)}>
              Тихая
            </Button>
            <Button variant="oxide" onClick={() => setModalOpen(true)}>
              Окно
            </Button>
            <Button variant="gold" onClick={() => setFollowUp('Золотая кнопка ничего не покупает.')}>
              Золотая
            </Button>
            <IconButton label="Поставить печать" onClick={() => setMarked((value) => !value)}>
              <MarkIcon />
            </IconButton>
          </div>
          <p className={styles.choice}>{marked ? 'Печать стоит.' : 'Печати нет.'}</p>
          <TextField
            label="Имя художника"
            name="artist"
            value={artistName}
            onChange={(value) => {
              setArtistName(value)
              if (artistError) setArtistError(undefined)
            }}
            placeholder="Например, Моне"
            hint="Поле только показывает ввод."
            error={artistError}
            autoComplete="off"
          />
          <Button
            variant="quiet"
            onClick={() => {
              setArtistError(artistName.trim() ? undefined : 'Напишите хотя бы одну букву.')
            }}
          >
            Проверить поле
          </Button>
        </div>
      </section>

      <Modal open={modalOpen} title="Подпись к пластине" closeLabel="Закрыть" onClose={() => setModalOpen(false)}>
        <p>Фокус остаётся в этом окне. Escape или кнопка закрывают его.</p>
        <TextField
          label="Короткая подпись"
          name="caption"
          value={caption}
          onChange={setCaption}
          hint="Текст никуда не отправляется."
        />
      </Modal>
      <section className={styles.section}>
        <HoverCard title="Итоговый тест" content={<span>Энергия 6 · откроет 48 работ</span>}>
          <Button onClick={() => setNodeOpen(true)}>Точка пути</Button>
        </HoverCard>
        <StarRating value={2} label="2 из 3" />
        <Button onClick={() => setRevealOpen(true)}>Показать открытие</Button>
      </section>
      <NodeModal
        open={nodeOpen}
        title="Итоговый тест"
        closeLabel="Закрыть"
        onClose={() => setNodeOpen(false)}
        kicker="Раздел 1"
        summary="Смесь заданий по пройденным урокам."
        insideTitle="Внутри"
        inside={<p>12 заданий</p>}
        rewardTitle="Награда"
        reward={<p>+150 XP · +30 монет · 48 работ</p>}
        requirementTitle="Чтобы открыть"
        requirement={<p>Пройдите предыдущую точку</p>}
        actionLabel="Начать"
        onAction={() => setNodeOpen(false)}
      />
      <UnlockReveal
        open={revealOpen}
        title="Зал открыт"
        mode="hall"
        nextLabel="Дальше"
        closeLabel="Закрыть"
        onClose={() => setRevealOpen(false)}
        cards={[{ id: 'a', imageUrl: '', title: 'Работа', rarityLabel: 'Редкая' }]}
      />
    </div>
  )
}
