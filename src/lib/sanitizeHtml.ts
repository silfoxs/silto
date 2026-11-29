import DOMPurify from 'dompurify'

const sanitizeConfig = {
  USE_PROFILES: { html: true },
  ALLOWED_URI_REGEXP: /^(?:(?:https?|mailto):|[^a-z]|[a-z+.-]+(?:[^a-z+.-:]|$))/i,
}

export function sanitizeHtml(value: string | null | undefined): string {
  return DOMPurify.sanitize(value ?? '', sanitizeConfig)
}

export function htmlToPlainText(value: string | null | undefined): string {
  const sanitized = sanitizeHtml(value)
  if (typeof document === 'undefined') {
    return sanitized.replace(/<[^>]*>/g, ' ')
  }

  const container = document.createElement('div')
  container.innerHTML = sanitized
  return container.textContent ?? ''
}
