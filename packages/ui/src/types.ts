export type Rarity = 'common' | 'rare' | 'epic' | 'legendary'

export type ArtworkFields = {
  imageUrl: string
  alt: string
  title: string
  artist: string
  year: string
  rarity: Rarity
  rarityLabel: string
}

export type ArtworkBadgeProps =
  | { badge: 'none' }
  | { badge: 'new'; newLabel: string }
  | { badge: 'duplicate'; duplicateText: string }

export type ArtworkCardProps = ArtworkFields & ArtworkBadgeProps

export type PackCard = ArtworkFields & ArtworkBadgeProps & { id: string; genreSlug?: string | null }
