import { api } from '../api/client'
import type { ArtistRef } from '../api/types'
import { portraitFromEntity } from './portrait.tsx'

export type StudyPerson = {
  qid: string
  name: string
  artistId: string | null
  birth: string | null
  death: string | null
}

export type AuthorStudy = {
  portrait: string | null
  movements: string[]
  birthPlace: string | null
  deathPlace: string | null
  citizenship: string[]
  occupations: string[]
  inspiredBy: StudyPerson[]
  teachers: StudyPerson[]
  students: StudyPerson[]
  influenced: StudyPerson[]
}

const EMPTY: AuthorStudy = {
  portrait: null,
  movements: [],
  birthPlace: null,
  deathPlace: null,
  citizenship: [],
  occupations: [],
  inspiredBy: [],
  teachers: [],
  students: [],
  influenced: [],
}

const cache = new Map<string, Promise<AuthorStudy>>()

export function authorStudy(qid: string): Promise<AuthorStudy> {
  const cached = cache.get(qid)
  if (cached) return cached
  const pending = loadStudy(qid).catch(() => EMPTY)
  cache.set(qid, pending)
  return pending
}

async function loadStudy(qid: string): Promise<AuthorStudy> {
  const response = await fetch(
    `https://www.wikidata.org/w/api.php?action=wbgetentities&ids=${encodeURIComponent(qid)}&props=claims&format=json&origin=*`,
  )
  if (!response.ok) return EMPTY
  const payload: unknown = await response.json()
  const entity = entityOf(payload, qid)
  if (!entity) return EMPTY
  const inspiredIds = claimIds(entity, 'P737')
  const teacherIds = claimIds(entity, 'P1066')
  const studentIds = claimIds(entity, 'P802')
  const influencedIds = claimIds(entity, 'P738')
  const movementIds = claimIds(entity, 'P135')
  const birthIds = claimIds(entity, 'P19')
  const deathIds = claimIds(entity, 'P20')
  const citizenIds = claimIds(entity, 'P27')
  const occupationIds = claimIds(entity, 'P106')
  const peopleIds = unique([...inspiredIds, ...teacherIds, ...studentIds, ...influencedIds], 32)
  const labelIds = unique(
    [...peopleIds, ...movementIds, ...birthIds, ...deathIds, ...citizenIds, ...occupationIds],
    50,
  )
  const labels = await labelMap(labelIds)
  let local: ArtistRef[] = []
  try {
    local = await api.artistsByQid(peopleIds)
  } catch {
    local = []
  }
  const known = new Map(local.flatMap((artist) => (artist.qid ? [[artist.qid, artist] as const] : [])))
  const person = (id: string): StudyPerson => {
    const match = known.get(id)
    return {
      qid: id,
      name: match?.name || labels.get(id) || id,
      artistId: match?.id ?? null,
      birth: match?.birth ?? null,
      death: match?.death ?? null,
    }
  }
  return {
    portrait: portraitFromEntity(entity),
    movements: namesOf(movementIds, labels),
    birthPlace: namesOf(birthIds.slice(0, 1), labels)[0] ?? null,
    deathPlace: namesOf(deathIds.slice(0, 1), labels)[0] ?? null,
    citizenship: namesOf(citizenIds, labels),
    occupations: namesOf(occupationIds, labels),
    inspiredBy: inspiredIds.map(person),
    teachers: teacherIds.map(person),
    students: studentIds.map(person),
    influenced: influencedIds.map(person),
  }
}

function namesOf(ids: string[], labels: Map<string, string>): string[] {
  return ids.flatMap((id) => {
    const name = labels.get(id)
    return name ? [name] : []
  })
}

function unique(ids: string[], limit: number): string[] {
  return [...new Set(ids)].slice(0, limit)
}

function uniqueKeep(ids: string[]): string[] {
  return [...new Set(ids)]
}

function claimIds(entity: Record<string, unknown>, prop: string): string[] {
  const claims = entity.claims
  if (!claims || typeof claims !== 'object') return []
  const list = (claims as Record<string, unknown>)[prop]
  if (!Array.isArray(list)) return []
  const ids: string[] = []
  for (const claim of list) {
    if (!claim || typeof claim !== 'object') continue
    const row = claim as { rank?: unknown; mainsnak?: { datavalue?: { value?: unknown } } }
    if (row.rank === 'deprecated') continue
    const value = row.mainsnak?.datavalue?.value
    const id = value && typeof value === 'object' ? (value as { id?: unknown }).id : null
    if (typeof id === 'string' && /^Q\d+$/.test(id)) ids.push(id)
    if (ids.length >= 8) break
  }
  return uniqueKeep(ids).slice(0, 8)
}

function entityOf(payload: unknown, qid: string): Record<string, unknown> | null {
  const root = payload && typeof payload === 'object' ? (payload as { entities?: Record<string, unknown> }) : null
  const entity = root?.entities?.[qid]
  return entity && typeof entity === 'object' ? (entity as Record<string, unknown>) : null
}

async function labelMap(ids: string[]): Promise<Map<string, string>> {
  const labels = new Map<string, string>()
  if (ids.length === 0) return labels
  const response = await fetch(
    `https://www.wikidata.org/w/api.php?action=wbgetentities&ids=${ids.map(encodeURIComponent).join('|')}&props=labels&languages=ru|en&format=json&origin=*`,
  )
  if (!response.ok) return labels
  const payload: unknown = await response.json()
  const entities =
    payload && typeof payload === 'object' ? (payload as { entities?: Record<string, unknown> }).entities : null
  if (!entities) return labels
  for (const [id, entity] of Object.entries(entities)) {
    if (!entity || typeof entity !== 'object') continue
    const row = entity as { labels?: { ru?: { value?: unknown }; en?: { value?: unknown } } }
    const ru = row.labels?.ru?.value
    const en = row.labels?.en?.value
    const name = typeof ru === 'string' && ru.trim() ? ru.trim() : typeof en === 'string' ? en.trim() : ''
    if (name) labels.set(id, name)
  }
  return labels
}
