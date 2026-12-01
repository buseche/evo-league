import Swal from 'sweetalert2'

export interface ConfirmOptions {
  title: string
  text?: string
  confirmText?: string
  cancelText?: string
  danger?: boolean
}

const DANGER_COLOR = '#dc3545'
const TOAST_MS = 3000

// Único punto que importa sweetalert2. Todo texto de usuario entra por `title`/`text`,
// que SweetAlert2 inserta como texto; `html` queda prohibido para evitar XSS.
function toast() {
  return Swal.mixin({
    toast: true,
    position: 'top-end',
    timer: TOAST_MS,
    timerProgressBar: true,
    showConfirmButton: false,
    customClass: { container: 'evo-toast' },
    didOpen: (el) => {
      el.addEventListener('mouseenter', Swal.stopTimer)
      el.addEventListener('mouseleave', Swal.resumeTimer)
    },
  })
}

async function confirm({ title, text, confirmText = 'Confirmar', cancelText = 'Cancelar', danger = false }: ConfirmOptions): Promise<boolean> {
  const result = await Swal.fire({
    title,
    ...(text !== undefined ? { text } : {}),
    icon: danger ? 'warning' : 'question',
    showCancelButton: true,
    confirmButtonText: confirmText,
    cancelButtonText: cancelText,
    reverseButtons: true,
    ...(danger ? { confirmButtonColor: DANGER_COLOR, focusCancel: true } : {}),
  })
  return result.isConfirmed === true
}

const fireToast = (icon: 'success' | 'error' | 'info') => async (message: string): Promise<void> => {
  await toast().fire({ icon, title: message })
}

export function useNotify() {
  return { confirm, success: fireToast('success'), error: fireToast('error'), info: fireToast('info') }
}
