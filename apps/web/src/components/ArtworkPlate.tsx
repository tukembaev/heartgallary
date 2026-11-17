import type { ReactNode } from 'react'

import type { Rarity } from '../api/types'
import { cardStyle } from '../lib/cardStyle'
import { MISSING_IMAGE } from '../lib/present'

export function ArtworkPlate({
  rarity,
  imageUrl,
  title,
  artist,
  styleSlug,
  note,
  caption = 'overlay',
}: {
  rarity: Rarity
  imageUrl: string
  title?: string
  artist?: string
  styleSlug?: string | null
  note?: ReactNode
  caption?: 'below' | 'overlay'
}) {
  const overlay = caption === 'overlay'
  const belowTitle = !overlay && Boolean(title)
  const belowArtist = !overlay && Boolean(artist)
  const named = belowTitle || belowArtist || Boolean(note)
  return (
    <>
      <span className="profilePlate" data-rarity={rarity}>
        <span className="profilePlateCut">
          <img className="profileCardImage" src={imageUrl || MISSING_IMAGE} alt="" />
          {overlay && (title || artist) ? (
            <span className="plateCaption">
              {title ? (
                <span className="plateTitle plateCaptionTitle" data-style={cardStyle(styleSlug)}>
                  {title}
                </span>
              ) : null}
              {artist ? <span className="plateAuthor plateCaptionAuthor">{artist}</span> : null}
            </span>
          ) : null}
          {rarity === 'legendary' ? <span className="profileSeal" aria-hidden="true" /> : null}
        </span>
      </span>
      {named ? (
        <span className="plateMeta">
          {belowTitle ? (
            <span className="plateTitle" data-style={cardStyle(styleSlug)}>
              {title}
            </span>
          ) : null}
          {belowArtist ? <span className="plateAuthor">{artist}</span> : null}
          {note ? <span className="plateNote">{note}</span> : null}
        </span>
      ) : null}
    </>
  )
}
