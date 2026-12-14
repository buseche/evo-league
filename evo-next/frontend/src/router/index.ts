import { createRouter, createWebHistory, type RouterHistory } from 'vue-router'
import { useAuthStore } from '@/stores/auth'
import { useSetupStore } from '@/stores/setup'
import type { Permission } from '@/utils/permissions'

declare module 'vue-router' {
  interface RouteMeta {
    layout?: 'admin' | 'guest'
    title?: string
    guestOnly?: boolean
    isSetup?: boolean
    requiresAuth?: boolean
    requiresPermission?: Permission | Permission[]
  }
}

export function createAppRouter(history: RouterHistory = createWebHistory()) {
  const router = createRouter({
    history,
    routes: [
      { path: '/login', name: 'login', component: () => import('@/views/LoginView.vue'), meta: { layout: 'guest', guestOnly: true, title: 'Iniciar sesión' } },
      { path: '/setup', name: 'setup', component: () => import('@/views/SetupWizardView.vue'), meta: { layout: 'guest', isSetup: true, title: 'Configuración inicial' } },
      { path: '/register', name: 'register', component: () => import('@/views/RegisterView.vue'), meta: { layout: 'guest', guestOnly: true, title: 'Registro' } },
      { path: '/', name: 'dashboard', component: () => import('@/views/DashboardView.vue'), meta: { layout: 'admin', requiresAuth: true, title: 'Panel' } },
      { path: '/matches', name: 'matches', component: () => import('@/views/MatchHistoryView.vue'), meta: { layout: 'admin', requiresAuth: true, title: 'Mis partidos' } },
      { path: '/tournaments', name: 'tournaments', component: () => import('@/views/TournamentListView.vue'), meta: { layout: 'admin', requiresAuth: true, title: 'Torneos' } },
      { path: '/tournaments/:id', name: 'tournament', component: () => import('@/views/TournamentDetailView.vue'), meta: { layout: 'admin', requiresAuth: true, title: 'Torneo' } },
      { path: '/me/profile', name: 'my-profile', component: () => import('@/views/MyProfileView.vue'), meta: { layout: 'admin', requiresAuth: true, title: 'Mi perfil' } },
      { path: '/guide', name: 'guide', component: () => import('@/views/GuideView.vue'), meta: { layout: 'admin', requiresAuth: true, title: 'Cómo jugar' } },
      { path: '/players/:id', name: 'player-profile', component: () => import('@/views/PlayerProfileView.vue'), meta: { layout: 'admin', requiresAuth: true, title: 'Jugador' } },
      { path: '/admin/tournaments', name: 'admin-tournaments', component: () => import('@/views/AdminTournamentsView.vue'), meta: { layout: 'admin', requiresAuth: true, requiresPermission: 'tournaments.manage', title: 'Administrar torneos' } },
      { path: '/admin/tournaments/:id', name: 'admin-tournament', component: () => import('@/views/AdminTournamentManageView.vue'), meta: { layout: 'admin', requiresAuth: true, requiresPermission: 'tournaments.manage', title: 'Gestionar torneo' } },
      { path: '/admin/patches', name: 'admin-patches', component: () => import('@/views/AdminPatchesView.vue'), meta: { layout: 'admin', requiresAuth: true, requiresPermission: 'patches.manage', title: 'Parches' } },
      { path: '/admin/lobbies', name: 'admin-lobbies', component: () => import('@/views/AdminLobbiesView.vue'), meta: { layout: 'admin', requiresAuth: true, requiresPermission: 'lobbies.manage', title: 'Lobbies' } },
      { path: '/admin/branding', name: 'admin-branding', component: () => import('@/views/AdminBrandingView.vue'), meta: { layout: 'admin', requiresAuth: true, requiresPermission: 'branding.manage', title: 'Marca' } },
      { path: '/admin/guide', name: 'admin-guide', component: () => import('@/views/AdminGuideView.vue'), meta: { layout: 'admin', requiresAuth: true, requiresPermission: 'guide.manage', title: 'Editar guía' } },
      { path: '/admin/members', name: 'admin-members', component: () => import('@/views/AdminMembersView.vue'), meta: { layout: 'admin', requiresAuth: true, requiresPermission: ['players.approve', 'players.ban'], title: 'Miembros' } },
      { path: '/admin/roles', name: 'admin-roles', component: () => import('@/views/AdminRolesView.vue'), meta: { layout: 'admin', requiresAuth: true, requiresPermission: 'roles.manage', title: 'Roles' } },
      { path: '/admin/audit', name: 'admin-audit', component: () => import('@/views/AdminAuditView.vue'), meta: { layout: 'admin', requiresAuth: true, requiresPermission: 'roles.manage', title: 'Auditoría' } },
      { path: '/:pathMatch(.*)*', name: 'not-found', component: () => import('@/views/NotFoundView.vue'), meta: { layout: 'admin', title: 'No encontrado' } },
    ],
  })

  router.beforeEach(async (to) => {
    const auth = useAuthStore()
    const setup = useSetupStore()
    if (!setup.loaded) await setup.loadStatus()
    // A fresh install has no accounts, so every other route is pointless until the wizard finishes.
    if (setup.required) return to.meta.isSetup ? true : { path: '/setup' }
    if (!auth.loaded) await auth.fetchMe()
    if (to.meta.isSetup) return { path: auth.user ? '/' : '/login' }
    if (to.meta.guestOnly && auth.user) return { path: '/' }
    if (to.meta.requiresAuth && !auth.user) {
      return { path: '/login', query: { redirect: to.fullPath } }
    }
    if (to.meta.requiresPermission && !auth.canAny(to.meta.requiresPermission)) return { path: '/' }
    return true
  })

  return router
}
