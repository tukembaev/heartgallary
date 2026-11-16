import { Button } from '@heartgallery/ui'
import { useTranslation } from 'react-i18next'
import { useNavigate } from 'react-router-dom'

import { Page } from '../components/Chrome'

export function NotFoundPage() {
  const { t } = useTranslation('common')
  const navigate = useNavigate()
  return (
    <Page title={t('notFoundTitle')} lead={t('notFoundLead')}>
      <Button onClick={() => navigate('/home')}>{t('notFoundHome')}</Button>
    </Page>
  )
}
