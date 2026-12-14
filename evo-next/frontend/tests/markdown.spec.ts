import { describe, expect, it } from 'vitest'
import { renderMarkdown } from '@/utils/markdown'

describe('renderMarkdown', () => {
  it('renders basic markdown', () => {
    const html = renderMarkdown('# Hola\n\n**negrita** y *cursiva*\n\n- uno\n- dos')
    expect(html).toContain('<h1')
    expect(html).toContain('<strong>negrita</strong>')
    expect(html).toContain('<em>cursiva</em>')
    expect(html).toContain('<li>uno</li>')
  })

  it('returns an empty string for empty input', () => {
    expect(renderMarkdown('')).toBe('')
    expect(renderMarkdown('   \n')).toBe('')
  })

  it('strips script tags and inline handlers', () => {
    const html = renderMarkdown('<script>alert(1)</script>\n\n<img src="/api/guide/images/1" onerror="alert(1)">\n\n<p onclick="x()">hi</p>')
    expect(html).not.toContain('<script')
    expect(html).not.toContain('onerror')
    expect(html).not.toContain('onclick')
  })

  it('strips iframes and javascript: links', () => {
    const html = renderMarkdown('<iframe src="https://evil.test"></iframe>\n\n[x](javascript:alert(1))\n\n<a href="JaVaScRiPt:alert(1)">y</a>')
    expect(html).not.toContain('<iframe')
    expect(html.toLowerCase()).not.toContain('javascript:')
  })

  it('opens links safely in a new tab', () => {
    const html = renderMarkdown('[web](https://example.com)')
    expect(html).toContain('href="https://example.com"')
    expect(html).toContain('target="_blank"')
    expect(html).toContain('rel="noopener noreferrer"')
  })

  it('lazy-loads responsive images from allowed sources', () => {
    const html = renderMarkdown('![mapa](/api/guide/images/7)\n\n![ext](https://example.com/a.png)')
    expect(html).toContain('src="/api/guide/images/7"')
    expect(html).toContain('src="https://example.com/a.png"')
    expect(html).toContain('loading="lazy"')
    expect(html).toContain('img-fluid')
  })

  it('drops images from other sources', () => {
    const html = renderMarkdown('![a](/other/x.png)\n\n![b](data:image/png;base64,AAAA)\n\n![c](javascript:alert(1))')
    expect(html).not.toContain('<img')
  })
})
