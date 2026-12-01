import { onBeforeUnmount, onMounted, ref } from 'vue'

const STORAGE_KEY = 'evo.sidebar.collapsed'
const COLLAPSE_CLASS = 'sidebar-collapse'
const OPEN_CLASS = 'sidebar-open'
const MOBILE_QUERY = '(max-width: 991.98px)'

function readPref(): boolean {
  try {
    return localStorage.getItem(STORAGE_KEY) === '1'
  } catch {
    return false
  }
}

function writePref(collapsed: boolean): void {
  try {
    localStorage.setItem(STORAGE_KEY, collapsed ? '1' : '0')
  } catch {
    // Storage may be blocked; the toggle still works for this page view.
  }
}

function isMobile(): boolean {
  return typeof window.matchMedia === 'function' && window.matchMedia(MOBILE_QUERY).matches
}

// AdminLTE's pushmenu is jQuery-only; this reproduces its body-class contract.
// On desktop the sidebar starts expanded unless the user collapsed it; on small
// screens it is an overlay toggled with sidebar-open and never persisted.
export function usePushMenu() {
  const collapsed = ref(false)
  let media: MediaQueryList | null = null

  function apply(): void {
    const body = document.body
    body.classList.toggle(COLLAPSE_CLASS, collapsed.value)
  }

  function toggle(): void {
    const body = document.body
    if (isMobile()) {
      body.classList.toggle(OPEN_CLASS)
      return
    }
    collapsed.value = !collapsed.value
    writePref(collapsed.value)
    apply()
  }

  function closeOverlay(): void {
    document.body.classList.remove(OPEN_CLASS)
  }

  // AdminLTE inverts the meaning of sidebar-collapse below 992px, so it is
  // only applied on desktop.
  function onViewportChange(): void {
    closeOverlay()
    document.body.classList.toggle(COLLAPSE_CLASS, !isMobile() && collapsed.value)
  }

  onMounted(() => {
    collapsed.value = readPref()
    if (!isMobile()) apply()
    if (typeof window.matchMedia === 'function') {
      media = window.matchMedia(MOBILE_QUERY)
      media.addEventListener('change', onViewportChange)
    }
  })

  onBeforeUnmount(() => {
    media?.removeEventListener('change', onViewportChange)
    document.body.classList.remove(COLLAPSE_CLASS, OPEN_CLASS)
  })

  return { collapsed, toggle, closeOverlay }
}
