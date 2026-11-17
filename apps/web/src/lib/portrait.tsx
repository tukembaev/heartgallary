import { useEffect, useState } from 'react'

const portraitCache = new Map<string, Promise<string | null>>()

export function initials(name: string): string {
  const parts = name.split(/\s+/).filter((part) => part.length > 0).slice(0, 2)
  return parts.map((part) => part[0] ?? '').join('')
}

export function portraitFor(qid: string): Promise<string | null> {
  const cached = portraitCache.get(qid)
  if (cached) return cached
  const pending = fetch(
    `https://www.wikidata.org/w/api.php?action=wbgetentities&ids=${encodeURIComponent(qid)}&props=claims&format=json&origin=*`,
  )
    .then(async (response) => {
      if (!response.ok) return null
      const payload: unknown = await response.json()
      return portraitFromEntity(entityOf(payload, qid))
    })
    .catch(() => null)
  portraitCache.set(qid, pending)
  return pending
}

export function portraitFromFile(file: string): string {
  const name = file.trim().replace(/ /g, '_')
  return `https://commons.wikimedia.org/wiki/Special:FilePath/${encodeURIComponent(name)}?width=480`
}

export function portraitFromEntity(entity: Record<string, unknown> | null): string | null {
  const claims = entity && typeof entity.claims === 'object' ? (entity.claims as { P18?: unknown[] }).P18 : null
  const first = Array.isArray(claims) ? claims[0] : null
  const file =
    first && typeof first === 'object'
      ? (first as { mainsnak?: { datavalue?: { value?: unknown } } }).mainsnak?.datavalue?.value
      : null
  if (typeof file !== 'string' || file.trim().length === 0) return null
  return portraitFromFile(file)
}

function entityOf(payload: unknown, qid: string): Record<string, unknown> | null {
  const root = payload && typeof payload === 'object' ? (payload as { entities?: Record<string, unknown> }) : null
  const entity = root?.entities?.[qid]
  return entity && typeof entity === 'object' ? (entity as Record<string, unknown>) : null
}

export function AuthorPortrait({ src, name }: { src: string | null; name: string }) {
  const [failed, setFailed] = useState(false)
  useEffect(() => {
    setFailed(false)
  }, [src])
  if (!src || failed) {
    return (
      <span className="galleryPortrait galleryPortraitEmpty" aria-hidden="true">
        {initials(name)}
      </span>
    )
  }
  return <img className="galleryPortrait" src={src} alt="" onError={() => setFailed(true)} />
}
