import { Modal } from '@heartgallery/ui'
import { useTranslation } from 'react-i18next'

import type { Artwork } from '../api/types'
import { artworkAlt, MISSING_IMAGE } from '../lib/present'
import styles from './Home.module.css'
import { InlineQuiz } from './InlineQuiz'

export function DailyPaintingModal({
  open,
  artwork,
  onClose,
  onActivity,
}: {
  open: boolean
  artwork: Artwork | null
  onClose: () => void
  onActivity: () => void
}) {
  const { t } = useTranslation(['paths', 'common'])
  return (
    <Modal open={open} title={t('paths:paintingTitle')} closeLabel={t('common:close')} onClose={onClose}>
      <div className={styles.painting}>
        {artwork ? (
          <img
            src={artwork.imageUrl || MISSING_IMAGE}
            alt={artworkAlt(artwork, (values) => t('common:artworkAlt', values)) || t('common:missingImage')}
          />
        ) : (
          <p>{t('paths:paintingEmpty')}</p>
        )}
        {open ? <InlineQuiz onActivity={onActivity} /> : null}
      </div>
    </Modal>
  )
}
