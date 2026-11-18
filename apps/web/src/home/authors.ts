import type { PathReward, PathSection } from '../api/types'
import { portraitFromFile } from '../lib/portrait'

export type RoadAuthor = {
  qid: string
  name: string
  years: string
  portrait: string
}

export type RoadUnit = {
  id: string
  sectionPosition: number
  title: string
  author: RoadAuthor | null
  nodes: PathSection['nodes']
  reward: PathReward | null
}

const CATALOG: { test: RegExp; author: RoadAuthor }[] = [
  {
    test: /ван\s*гог|van\s*gogh/gi,
    author: {
      qid: 'Q5582',
      name: 'Винсент Ван Гог',
      years: '1853–1890',
      portrait: portraitFromFile('Vincent van Gogh - Self-Portrait - Google Art Project.jpg'),
    },
  },
  {
    test: /моне/gi,
    author: {
      qid: 'Q296',
      name: 'Клод Моне',
      years: '1840–1926',
      portrait: portraitFromFile('Claude Monet 1899 Nadar crop.jpg'),
    },
  },
  {
    test: /мане/gi,
    author: {
      qid: 'Q40599',
      name: 'Эдуард Мане',
      years: '1832–1883',
      portrait: portraitFromFile('Edouard Manet, en buste, de face.jpg'),
    },
  },
  {
    test: /ренуар/gi,
    author: {
      qid: 'Q39931',
      name: 'Пьер Огюст Ренуар',
      years: '1841–1919',
      portrait: portraitFromFile('Pierre-Auguste Renoir - Portrait de Renoir.jpg'),
    },
  },
  {
    test: /дега/gi,
    author: {
      qid: 'Q46373',
      name: 'Эдгар Дега',
      years: '1834–1917',
      portrait: portraitFromFile('Edgar Degas - Self-Portrait.jpg'),
    },
  },
  {
    test: /караваджо/gi,
    author: {
      qid: 'Q42207',
      name: 'Караваджо',
      years: '1571–1610',
      portrait: portraitFromFile('Portrait of Caravaggio by Ottavio Leoni.jpg'),
    },
  },
  {
    test: /веласкес/gi,
    author: {
      qid: 'Q297',
      name: 'Диего Веласкес',
      years: '1599–1660',
      portrait: portraitFromFile('Diego Velazquez selfportrait01.jpg'),
    },
  },
  {
    test: /рубенс/gi,
    author: {
      qid: 'Q5599',
      name: 'Питер Пауль Рубенс',
      years: '1577–1640',
      portrait: portraitFromFile('Peter Paul Rubens - Self-Portrait.jpg'),
    },
  },
]

export function dominantAuthor(text: string): RoadAuthor | null {
  let best: { author: RoadAuthor; count: number } | null = null
  for (const entry of CATALOG) {
    const count = text.match(entry.test)?.length ?? 0
    if (count > (best?.count ?? 0)) best = { author: entry.author, count }
  }
  return best?.author ?? null
}

const NODES_PER_UNIT = 5

export function buildUnits(sections: PathSection[], rewards: PathReward[]): RoadUnit[] {
  const units: RoadUnit[] = []
  for (const section of sections) {
    if (section.nodes.length === 0) continue
    const author = dominantAuthor([section.title, ...section.nodes.map((node) => node.title)].join('\n'))
    for (let start = 0; start < section.nodes.length; start += NODES_PER_UNIT) {
      units.push({
        id: `${section.id}:${start}`,
        sectionPosition: section.position,
        title: section.title,
        author,
        nodes: section.nodes.slice(start, start + NODES_PER_UNIT),
        reward: null,
      })
    }
  }
  return units.map((unit, index) => ({ ...unit, reward: rewards[index] ?? null }))
}
