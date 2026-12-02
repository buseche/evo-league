<script setup lang="ts">
import { computed, watch } from 'vue'
import { useRoute } from 'vue-router'
import { storeToRefs } from 'pinia'
import EmptyState from '@/components/EmptyState.vue'
import SixProfilesTable from '@/components/SixProfilesTable.vue'
import StatBox from '@/components/StatBox.vue'
import { useProfileStore } from '@/stores/profile'

const route = useRoute()
const store = useProfileStore()
const { publicProfile, notFound, loading, error } = storeToRefs(store)

// Validated on the raw param: Number() would accept "1e3", "0x10" or "1.0" as ids.
const rawId = computed(() => String(route.params.id))
const id = computed(() => Number(rawId.value))
const invalidId = computed(() => !/^\d+$/.test(rawId.value) || !Number.isSafeInteger(id.value) || id.value <= 0)
const record = computed(() => publicProfile.value?.tournamentRecord)

// Same component instance is reused when following a link to another player.
watch(id, () => {
  if (!invalidId.value) void store.loadPublic(id.value)
}, { immediate: true })
</script>

<template>
  <div>
    <div v-if="error" class="alert alert-danger" data-test="error">{{ error }}</div>
    <div v-if="loading" class="text-center py-3"><i class="fas fa-spinner fa-spin" /> Cargando...</div>
    <EmptyState v-if="invalidId || notFound" icon="fa-user-slash" message="Jugador no encontrado." data-test="not-found" />

    <template v-if="publicProfile && !invalidId">
      <h4 class="mb-3" data-test="player-name"><i class="far fa-user mr-2" />{{ publicProfile.name }}</h4>

      <div v-if="record" class="row" data-test="record">
        <StatBox label="Torneos" :value="record.entered" icon="fa-trophy" color="bg-info" />
        <StatBox label="Jugados" :value="record.played" icon="fa-futbol" color="bg-secondary" />
        <StatBox label="Ganados" :value="record.won" icon="fa-check" color="bg-success" />
        <StatBox label="Empatados" :value="record.drawn" icon="fa-equals" color="bg-warning" />
        <StatBox label="Perdidos" :value="record.lost" icon="fa-times" color="bg-danger" />
      </div>

      <div class="card">
        <div class="card-header"><h3 class="card-title">Perfiles de Sixserver</h3></div>
        <div class="card-body p-0"><SixProfilesTable :profiles="publicProfile.sixProfiles" /></div>
      </div>
    </template>
  </div>
</template>
