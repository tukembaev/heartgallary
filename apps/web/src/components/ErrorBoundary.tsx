import { Component, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'

type BoundaryProps = { children: ReactNode }
type BoundaryState = { failed: boolean }

export class ErrorBoundary extends Component<BoundaryProps, BoundaryState> {
  state: BoundaryState = { failed: false }

  static getDerivedStateFromError(): BoundaryState {
    return { failed: true }
  }

  render() {
    if (this.state.failed) return <Crash />
    return this.props.children
  }
}

function Crash() {
  const { t } = useTranslation('common')
  return (
    <p className="notice" role="alert" data-kind="error">
      {t('crash')}
    </p>
  )
}
