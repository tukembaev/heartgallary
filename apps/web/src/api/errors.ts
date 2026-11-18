export class ApiError extends Error {
  readonly status: number
  readonly code: string
  readonly op?: string
  readonly payload?: unknown

  constructor(status: number, code: string, op?: string, payload?: unknown) {
    super(code)
    this.name = 'ApiError'
    this.status = status
    this.code = code
    this.op = op
    this.payload = payload
  }
}

export class NotImplementedError extends ApiError {
  constructor(op: string) {
    super(501, 'not_implemented', op)
    this.name = 'NotImplementedError'
  }
}

export class ConflictError extends ApiError {
  constructor(payload: unknown) {
    super(409, 'conflict', undefined, payload)
    this.name = 'ConflictError'
  }
}

export function isNotImplemented(error: unknown): error is NotImplementedError {
  return error instanceof NotImplementedError
}

export function isConflict(error: unknown): error is ConflictError {
  return error instanceof ConflictError
}

export type ConflictInfo = {
  code: string
  need: number | null
  have: number | null
}

export function conflictInfo(error: unknown): ConflictInfo | null {
  if (!(error instanceof ConflictError)) return null
  const payload = error.payload
  if (typeof payload !== 'object' || payload === null || Array.isArray(payload)) return null
  const record = payload as Record<string, unknown>
  const code = record.error
  if (typeof code !== 'string' || code.length === 0) return null
  return {
    code,
    need: typeof record.need === 'number' && Number.isFinite(record.need) ? record.need : null,
    have: typeof record.have === 'number' && Number.isFinite(record.have) ? record.have : null,
  }
}

export function isStyleLocked(error: unknown): boolean {
  return conflictInfo(error)?.code === 'style_locked'
}

export type FailureKind = 'not_ready' | 'unauthorized' | 'forbidden' | 'invalid' | 'error'

export function failureKind(error: unknown): FailureKind {
  if (isNotImplemented(error)) return 'not_ready'
  if (error instanceof ApiError && error.status === 401) return 'unauthorized'
  if (error instanceof ApiError && error.status === 403) return 'forbidden'
  if (error instanceof ApiError && error.code === 'invalid') return 'invalid'
  return 'error'
}
