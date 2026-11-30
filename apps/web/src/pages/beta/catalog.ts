import type { PatchColumn, PatchField, PatchMapping } from '@/components/ui/import-patchbay'

export type ArtWork = {
  id: string
  title: string
  author: string
  born: string
  year: string
  style: string
  country: string
  image: string
  portrait: string | null
}

function commons(file: string, width: number): string {
  const name = file.trim().replace(/ /g, '_')
  return `https://commons.wikimedia.org/wiki/Special:FilePath/${encodeURIComponent(name)}?width=${width}`
}

const painting = (file: string) => commons(file, 1400)
const portrait = (file: string) => commons(file, 640)

export const WORKS: ArtWork[] = [
  {
    id: 'starry',
    title: 'Звёздная ночь',
    author: 'Винсент ван Гог',
    born: '1853',
    year: '1889',
    style: 'Постимпрессионизм',
    country: 'Нидерланды',
    image: painting('Vincent van Gogh - Starry Night - Google Art Project.jpg'),
    portrait: portrait('Vincent van Gogh - Self-Portrait - Google Art Project.jpg'),
  },
  {
    id: 'pearl',
    title: 'Девушка с жемчужной серёжкой',
    author: 'Йоханнес Вермеер',
    born: '1632',
    year: '1665',
    style: 'Голландское барокко',
    country: 'Нидерланды',
    image: painting('Meisje met de parel.jpg'),
    portrait: portrait('Cropped version of Jan Vermeer van Delft 002.jpg'),
  },
  {
    id: 'venus',
    title: 'Рождение Венеры',
    author: 'Сандро Боттичелли',
    born: '1445',
    year: '1485',
    style: 'Раннее Возрождение',
    country: 'Италия',
    image: painting('Sandro Botticelli - La nascita di Venere - Google Art Project.jpg'),
    portrait: portrait('Sandro Botticelli.jpg'),
  },
  {
    id: 'wave',
    title: 'Большая волна в Канагаве',
    author: 'Кацусика Хокусай',
    born: '1760',
    year: '1831',
    style: 'Укиё-э',
    country: 'Япония',
    image: painting('The Great Wave off Kanagawa.jpg'),
    portrait: null,
  },
  {
    id: 'wanderer',
    title: 'Странник над морем тумана',
    author: 'Каспар Давид Фридрих',
    born: '1774',
    year: '1818',
    style: 'Романтизм',
    country: 'Германия',
    image: painting('Caspar David Friedrich - Wanderer above the sea of fog.jpg'),
    portrait: null,
  },
  {
    id: 'sunrise',
    title: 'Впечатление. Восходящее солнце',
    author: 'Клод Моне',
    born: '1840',
    year: '1872',
    style: 'Импрессионизм',
    country: 'Франция',
    image: painting('Claude Monet, Impression, soleil levant.jpg'),
    portrait: portrait('Claude Monet 1899 Nadar crop.jpg'),
  },
  {
    id: 'scream',
    title: 'Крик',
    author: 'Эдвард Мунк',
    born: '1863',
    year: '1893',
    style: 'Экспрессионизм',
    country: 'Норвегия',
    image: painting('Edvard Munch - The Scream - Google Art Project.jpg'),
    portrait: null,
  },
  {
    id: 'meninas',
    title: 'Менины',
    author: 'Диего Веласкес',
    born: '1599',
    year: '1656',
    style: 'Барокко',
    country: 'Испания',
    image: painting('Las Meninas.jpg'),
    portrait: null,
  },
]

const byId = new Map(WORKS.map((work) => [work.id, work]))

function pick(ids: string[]): ArtWork[] {
  return ids.map((id) => {
    const work = byId.get(id)
    if (!work) throw new Error(`unknown work ${id}`)
    return work
  })
}

export type MatchRound = {
  id: string
  title: string
  prompt: string
  sourceHeading: string
  targetHeading: string
  fileName: string
  columns: PatchColumn[]
  fields: PatchField[]
  answer: PatchMapping
}

const FIELD_SHIFT = [2, 0, 4, 1, 3]

function matchRound(
  id: string,
  title: string,
  prompt: string,
  sourceHeading: string,
  targetHeading: string,
  works: ArtWork[],
  left: (work: ArtWork) => string,
  right: (work: ArtWork) => string,
): MatchRound {
  const columns: PatchColumn[] = works.map((work) => ({ id: `c-${work.id}`, name: left(work) }))
  const fields: PatchField[] = FIELD_SHIFT.map((index) => works[index])
    .filter((work): work is ArtWork => work !== undefined)
    .map((work) => ({ id: `f-${work.id}`, label: right(work), required: true }))
  const answer: PatchMapping = {}
  for (const work of works) answer[`f-${work.id}`] = `c-${work.id}`
  return { id, title, prompt, sourceHeading, targetHeading, fileName: title, columns, fields, answer }
}

export const MATCH_ROUNDS: MatchRound[] = [
  matchRound(
    'title-author',
    'Название и автор',
    'Соедините название картины с автором.',
    'Название',
    'Автор',
    pick(['starry', 'pearl', 'venus', 'wave', 'sunrise']),
    (work) => work.title,
    (work) => work.author,
  ),
  matchRound(
    'author-born',
    'Автор и год рождения',
    'Соедините автора с годом рождения.',
    'Автор',
    'Год рождения',
    pick(['pearl', 'venus', 'wave', 'wanderer', 'scream']),
    (work) => work.author,
    (work) => work.born,
  ),
  matchRound(
    'title-style',
    'Название и стиль',
    'Соедините название картины со стилем.',
    'Название',
    'Стиль',
    pick(['starry', 'pearl', 'wave', 'sunrise', 'scream']),
    (work) => work.title,
    (work) => work.style,
  ),
  matchRound(
    'author-country',
    'Автор и страна',
    'Соедините автора со страной.',
    'Автор',
    'Страна',
    pick(['starry', 'venus', 'wave', 'sunrise', 'meninas']),
    (work) => work.author,
    (work) => work.country,
  ),
  matchRound(
    'title-year',
    'Название и год',
    'Соедините название картины с годом создания.',
    'Название',
    'Год',
    pick(['pearl', 'wanderer', 'sunrise', 'scream', 'meninas']),
    (work) => work.title,
    (work) => work.year,
  ),
]

export type WhoseKind = 'author' | 'style' | 'title'

export type WhoseOption = {
  id: string
  label: string
  portrait: string | null
}

export type WhoseQuestion = {
  id: string
  kind: WhoseKind
  prompt: string
  image: string
  answerId: string
  caption: string
  options: WhoseOption[]
}

const PROMPTS: Record<WhoseKind, string> = {
  author: 'Чья это работа?',
  style: 'В каком стиле картина?',
  title: 'Как называется картина?',
}

const PLAN: { id: string; kind: WhoseKind }[] = [
  { id: 'starry', kind: 'author' },
  { id: 'wave', kind: 'style' },
  { id: 'wanderer', kind: 'title' },
  { id: 'pearl', kind: 'author' },
  { id: 'scream', kind: 'style' },
  { id: 'meninas', kind: 'title' },
  { id: 'venus', kind: 'author' },
  { id: 'sunrise', kind: 'style' },
]

function mix(seed: string): number {
  let hash = 2166136261
  for (let index = 0; index < seed.length; index += 1) {
    hash ^= seed.charCodeAt(index)
    hash = Math.imul(hash, 16777619)
  }
  return hash >>> 0
}

function shuffled<T>(items: T[], seed: string): T[] {
  return items
    .map((item, index) => ({ item, rank: mix(`${seed}:${index}`) }))
    .sort((left, right) => left.rank - right.rank)
    .map((entry) => entry.item)
}

function labelOf(work: ArtWork, kind: WhoseKind): string {
  if (kind === 'author') return work.author
  if (kind === 'style') return work.style
  return work.title
}

export const WHOSE_QUESTIONS: WhoseQuestion[] = PLAN.map((item, index) => {
  const work = byId.get(item.id)
  if (!work) throw new Error(`unknown work ${item.id}`)
  const rest = WORKS.filter((other) => other.id !== work.id)
  const start = index % rest.length
  const pool = rest.slice(start).concat(rest.slice(0, start)).slice(0, 3)
  const options = shuffled([work, ...pool], `${work.id}:${item.kind}`).map((option) => ({
    id: option.id,
    label: labelOf(option, item.kind),
    portrait: item.kind === 'author' ? option.portrait : null,
  }))
  return {
    id: `${work.id}-${item.kind}`,
    kind: item.kind,
    prompt: PROMPTS[item.kind],
    image: work.image,
    answerId: work.id,
    caption: `${work.title} · ${work.author}, ${work.year}. ${work.style}.`,
    options,
  }
})
