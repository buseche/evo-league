<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { storeToRefs } from 'pinia'
import EmptyState from '@/components/EmptyState.vue'
import RoleAssignmentRow from '@/components/RoleAssignmentRow.vue'
import RolesMatrix from '@/components/RolesMatrix.vue'
import { useNotify } from '@/composables/useNotify'
import { useAuthStore } from '@/stores/auth'
import { useRolesStore } from '@/stores/roles'

const auth = useAuthStore()
const store = useRolesStore()
const notify = useNotify()
const { catalog, assignments, nextCursor, loading, error, savingId, rowErrors } = storeToRefs(store)

const search = ref('')
let timer: ReturnType<typeof setTimeout> | undefined

function onSearch(): void {
  clearTimeout(timer)
  timer = setTimeout(() => void store.search(search.value), 300)
}

async function onSave(playerId: number, roles: string[]): Promise<void> {
  if (await store.save(playerId, roles)) void notify.success('Roles guardados')
}

onMounted(() => {
  void store.loadCatalog()
  void store.load()
})
onBeforeUnmount(() => clearTimeout(timer))
</script>

<template>
  <div>
    <div v-if="error" class="alert alert-danger" data-test="error">{{ error }}</div>

    <div class="card">
      <div class="card-header"><h3 class="card-title">Permisos por rol</h3></div>
      <div class="card-body p-0"><RolesMatrix v-if="catalog" :catalog="catalog" /></div>
    </div>

    <div class="card">
      <div class="card-header">
        <h3 class="card-title">Asignación de roles</h3>
        <div class="card-tools">
          <input v-model="search" type="search" class="form-control form-control-sm" placeholder="Buscar jugador..." aria-label="Buscar jugador" data-test="search" @input="onSearch" />
        </div>
      </div>
      <div class="card-body p-0">
        <div v-if="catalog && assignments.length" class="table-responsive">
          <table class="table table-sm mb-0" data-test="assignments">
            <thead><tr><th>Jugador</th><th>Roles</th><th>Heredado</th><th /></tr></thead>
            <tbody>
              <RoleAssignmentRow
                v-for="a in assignments" :key="a.playerId" :assignment="a" :roles="catalog.roles"
                :is-self="a.playerId === auth.user?.id" :saving="savingId === a.playerId" :error="rowErrors[a.playerId] ?? null"
                @save="(roles) => onSave(a.playerId, roles)"
              />
            </tbody>
          </table>
        </div>
        <EmptyState v-else-if="!loading" icon="fa-user-shield" message="Nadie coincide. Busca un jugador para asignarle un rol." />
      </div>
      <div v-if="nextCursor !== null" class="card-footer text-center">
        <button type="button" class="btn btn-default" :disabled="loading" data-test="load-more" @click="store.loadMore()">Cargar más</button>
      </div>
    </div>
  </div>
</template>
