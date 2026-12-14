export const PERMISSIONS = [
  'tournaments.manage',
  'patches.manage',
  'lobbies.manage',
  'server.restart',
  'branding.manage',
  'guide.manage',
  'players.approve',
  'players.ban',
  'roles.manage',
] as const

export type Permission = (typeof PERMISSIONS)[number]

export const ROLE_LABEL: Record<string, string> = {
  admin: 'Administrador',
  moderator: 'Moderador',
  organizer: 'Organizador de torneos',
}

export const AUDIT_ACTION_LABEL: Record<string, string> = {
  'role.assign': 'Asignación de roles',
  'member.approve': 'Miembro aprobado',
  'member.reject': 'Miembro rechazado',
  'member.ban': 'Miembro baneado',
  'member.unban': 'Miembro desbaneado',
  'member.warn': 'Advertencia a miembro',
  'member.ban_expired': 'Baneo vencido (automático)',
  'server.restart': 'Reinicio del servidor',
  'tournament.delete': 'Torneo eliminado',
  'tournament.reset': 'Torneo devuelto a borrador',
  'patch.emblems_import': 'Emblemas de parche importados',
  'patch.emblem_delete': 'Emblema de parche quitado',
  'setup.complete': 'Configuración inicial completada',
  'setup.default_admin_disabled': 'Cuenta Admin por defecto desactivada (asistente)',
  'security.default_admin_disabled': 'Cuenta Admin por defecto desactivada (panel de seguridad)',
}

export const auditActionLabel = (action: string): string => AUDIT_ACTION_LABEL[action] ?? action
