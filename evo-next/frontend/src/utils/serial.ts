const SERIAL_LENGTH = 20

// Dashes and spaces are cosmetic in the PES6 CD key; the backend hashes the bare form.
export function normalizeSerial(raw: string): string {
  return raw.replace(/[-\s]/g, '').toUpperCase()
}

export function isValidSerial(raw: string): boolean {
  return new RegExp(`^[A-Z0-9]{${SERIAL_LENGTH}}$`).test(normalizeSerial(raw))
}
