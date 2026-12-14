import DOMPurify from 'dompurify'
import { marked } from 'marked'

// Only absolute http(s) URLs, mail links, in-page anchors and the guide's own uploaded images.
const ALLOWED_URI = /^(?:https?:|mailto:|#|\/api\/guide\/images\/)/i
const ALLOWED_IMAGE_SRC = /^(?:https?:\/\/|\/api\/guide\/images\/)/i

// Hooks are global to DOMPurify; register once at module load.
DOMPurify.addHook('afterSanitizeAttributes', (node) => {
  if (node.tagName === 'A') {
    if (node.getAttribute('href')?.startsWith('#')) return
    node.setAttribute('target', '_blank')
    node.setAttribute('rel', 'noopener noreferrer')
  } else if (node.tagName === 'IMG') {
    if (!ALLOWED_IMAGE_SRC.test(node.getAttribute('src') ?? '')) {
      node.remove()
      return
    }
    node.setAttribute('loading', 'lazy')
    node.setAttribute('class', 'img-fluid')
  }
})

export function renderMarkdown(md: string): string {
  if (!md.trim()) return ''
  const raw = marked.parse(md, { async: false, gfm: true })
  return DOMPurify.sanitize(raw, {
    ALLOWED_URI_REGEXP: ALLOWED_URI,
    FORBID_TAGS: ['style', 'form', 'input', 'button', 'iframe', 'script'],
    FORBID_ATTR: ['style'],
  })
}
