<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useAuthStore } from '@/stores/auth'
import { usePushMenu } from '@/composables/usePushMenu'
import { usePolling } from '@/composables/usePolling'
import { useServerStatusStore } from '@/stores/serverStatus'
import OnlineBadge from '@/components/OnlineBadge.vue'
import AppBrand from '@/components/AppBrand.vue'
import AppFooter from '@/components/AppFooter.vue'

const route = useRoute()
const router = useRouter()
const auth = useAuthStore()
const { toggle, closeOverlay } = usePushMenu()

const serverStatus = useServerStatusStore()
// The layout owns the only poller; views just read the shared store.
const poller = usePolling(() => serverStatus.fetchStatus())
onMounted(poller.start)

const title = computed(() => route.meta.title ?? '')

async function onLogout(): Promise<void> {
  await auth.logout()
  await router.push('/login')
}
</script>

<template>
  <div class="wrapper">
    <nav class="main-header navbar navbar-expand navbar-white navbar-light">
      <ul class="navbar-nav">
        <li class="nav-item">
          <button type="button" class="nav-link btn btn-link" aria-label="Alternar menú" @click="toggle">
            <i class="fas fa-bars" />
          </button>
        </li>
      </ul>
      <ul class="navbar-nav ml-auto align-items-center">
        <li class="nav-item"><OnlineBadge /></li>
        <li class="nav-item dropdown">
          <details class="user-menu">
            <summary class="nav-link">
              <i class="far fa-user" /> {{ auth.user?.name }}
            </summary>
            <div class="dropdown-menu dropdown-menu-right show">
              <button type="button" class="dropdown-item" @click="onLogout">
                <i class="fas fa-sign-out-alt mr-2" /> Cerrar sesión
              </button>
            </div>
          </details>
        </li>
      </ul>
    </nav>

    <aside class="main-sidebar sidebar-dark-primary elevation-4">
      <RouterLink to="/" class="brand-link">
        <AppBrand />
      </RouterLink>
      <div class="sidebar">
        <nav class="mt-2">
          <ul class="nav nav-pills nav-sidebar flex-column" role="menu">
            <li class="nav-item">
              <RouterLink to="/" class="nav-link" exact-active-class="active" @click="closeOverlay">
                <i class="nav-icon fas fa-tachometer-alt" /><p>Panel</p>
              </RouterLink>
            </li>
            <li class="nav-item">
              <RouterLink to="/matches" class="nav-link" active-class="active" @click="closeOverlay">
                <i class="nav-icon fas fa-futbol" /><p>Mis partidos</p>
              </RouterLink>
            </li>
            <li class="nav-item">
              <RouterLink to="/tournaments" class="nav-link" active-class="active" @click="closeOverlay">
                <i class="nav-icon fas fa-trophy" /><p>Torneos</p>
              </RouterLink>
            </li>
            <li v-if="auth.user?.isAdmin" class="nav-item">
              <RouterLink to="/admin/tournaments" class="nav-link" active-class="active" @click="closeOverlay">
                <i class="nav-icon fas fa-cogs" /><p>Administración</p>
              </RouterLink>
            </li>
            <li v-if="auth.user?.isAdmin" class="nav-item">
              <RouterLink to="/admin/patches" class="nav-link" active-class="active" @click="closeOverlay">
                <i class="nav-icon fas fa-file-import" /><p>Parches</p>
              </RouterLink>
            </li>
            <li v-if="auth.user?.isAdmin" class="nav-item">
              <RouterLink to="/admin/lobbies" class="nav-link" active-class="active" @click="closeOverlay">
                <i class="nav-icon fas fa-door-open" /><p>Lobbies</p>
              </RouterLink>
            </li>
            <li v-if="auth.user?.isAdmin" class="nav-item">
              <RouterLink to="/admin/branding" class="nav-link" active-class="active" @click="closeOverlay">
                <i class="nav-icon fas fa-paint-brush" /><p>Marca</p>
              </RouterLink>
            </li>
          </ul>
        </nav>
      </div>
    </aside>

    <div class="content-wrapper">
      <section class="content-header">
        <div class="container-fluid">
          <div class="row mb-2">
            <div class="col-sm-6"><h1>{{ title }}</h1></div>
            <div class="col-sm-6">
              <ol class="breadcrumb float-sm-right">
                <li class="breadcrumb-item"><RouterLink to="/">Inicio</RouterLink></li>
                <li class="breadcrumb-item active">{{ title }}</li>
              </ol>
            </div>
          </div>
        </div>
      </section>
      <section class="content">
        <div class="container-fluid"><slot /></div>
      </section>
    </div>

    <AppFooter />
    <div id="sidebar-overlay" @click="closeOverlay" />
  </div>
</template>
