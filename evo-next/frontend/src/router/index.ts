import { createRouter, createWebHistory, type RouterHistory } from 'vue-router'
import { useAuthStore } from '@/stores/auth'

declare module 'vue-router' {
  interface RouteMeta {
    layout?: 'admin' | 'guest'
    title?: string
    guestOnly?: boolean
    requiresAuth?: boolean
    requiresAdmin?: boolean
  }
}

export function createAppRouter(history: RouterHistory = createWebHistory()) {
  const router = createRouter({
    history,
    routes: [
      { path: '/login', name: 'login', component: () => import('@/views/LoginView.vue'), meta: { layout: 'guest', guestOnly: true, title: 'Iniciar sesión' } },
      { path: '/register', name: 'register', component: () => import('@/views/RegisterView.vue'), meta: { layout: 'guest', guestOnly: true, title: 'Registro' } },
      { path: '/', name: 'dashboard', component: () => import('@/views/DashboardView.vue'), meta: { layout: 'admin', requiresAuth: true, title: 'Panel' } },
      { path: '/matches', name: 'matches', component: () => import('@/views/MatchHistoryView.vue'), meta: { layout: 'admin', requiresAuth: true, title: 'Mis partidos' } },
      { path: '/tournaments', name: 'tournaments', component: () => import('@/views/TournamentListView.vue'), meta: { layout: 'admin', requiresAuth: true, title: 'Torneos' } },
      { path: '/tournaments/:id', name: 'tournament', component: () => import('@/views/TournamentDetailView.vue'), meta: { layout: 'admin', requiresAuth: true, title: 'Torneo' } },
      { path: '/admin/tournaments', name: 'admin-tournaments', component: () => import('@/views/AdminTournamentsView.vue'), meta: { layout: 'admin', requiresAuth: true, requiresAdmin: true, title: 'Administrar torneos' } },
      { path: '/admin/tournaments/:id', name: 'admin-tournament', component: () => import('@/views/AdminTournamentManageView.vue'), meta: { layout: 'admin', requiresAuth: true, requiresAdmin: true, title: 'Gestionar torneo' } },
      { path: '/admin/patches', name: 'admin-patches', component: () => import('@/views/AdminPatchesView.vue'), meta: { layout: 'admin', requiresAuth: true, requiresAdmin: true, title: 'Parches' } },
      { path: '/admin/lobbies', name: 'admin-lobbies', component: () => import('@/views/AdminLobbiesView.vue'), meta: { layout: 'admin', requiresAuth: true, requiresAdmin: true, title: 'Lobbies' } },
      { path: '/admin/branding', name: 'admin-branding', component: () => import('@/views/AdminBrandingView.vue'), meta: { layout: 'admin', requiresAuth: true, requiresAdmin: true, title: 'Marca' } },
      { path: '/:pathMatch(.*)*', name: 'not-found', component: () => import('@/views/NotFoundView.vue'), meta: { layout: 'admin', title: 'No encontrado' } },
    ],
  })

  router.beforeEach(async (to) => {
    const auth = useAuthStore()
    if (!auth.loaded) await auth.fetchMe()
    if (to.meta.guestOnly && auth.user) return { path: '/' }
    if (to.meta.requiresAuth && !auth.user) {
      return { path: '/login', query: { redirect: to.fullPath } }
    }
    if (to.meta.requiresAdmin && !auth.user?.isAdmin) return { path: '/' }
    return true
  })

  return router
}
