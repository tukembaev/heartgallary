import { useEffect } from 'react'
import { useTranslation } from 'react-i18next'

type PlaceholderProps = {
  ns: string
  titleKey?: string
  leadKey?: string
  values?: Record<string, string>
}

export function Placeholder({
  ns,
  titleKey = 'title',
  leadKey = 'lead',
  values,
}: PlaceholderProps) {
  const { t } = useTranslation([ns, 'common'])
  const title = values ? t(titleKey, values) : t(titleKey)
  const lead = values ? t(leadKey, values) : t(leadKey)
  const appName = t('common:appName')

  useEffect(() => {
    document.title = `${title} · ${appName}`
  }, [title, appName])

  return (
    <>
      <h1>{title}</h1>
      <p>{lead}</p>
    </>
  )
}
