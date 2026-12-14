<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { storeToRefs } from 'pinia'
import { useEmblemsStore } from '@/stores/emblems'
import { EMBLEM_CREDIT, EMBLEM_SOURCE_URL, initialSelection, reasonLabel, scorePercent, selectedItems } from '@/utils/emblem'
import type { ReviewChoice } from '@/utils/emblem'
import Emblem from './Emblem.vue'

const props = defineProps<{ patchId: number }>()
const emit = defineEmits<{ close: [] }>()

const store = useEmblemsStore()
const { proposals, loading, error, importing, progress, results } = storeToRefs(store)
const selection = ref<Record<number, ReviewChoice>>({})
const finished = ref(false)

const reviewable = computed(() => proposals.value.filter((p) => p.candidates.length > 0))
const withoutCandidates = computed(() => proposals.value.length - reviewable.value.length)
const items = computed(() => selectedItems(proposals.value, selection.value))
const stored = computed(() => results.value.filter((r) => r.stored).length)
const failures = computed(() => results.value.filter((r) => !r.stored))
const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`

const teamName = (index: number) => proposals.value.find((p) => p.teamIndex === index)?.name ?? `#${index}`

async function load(): Promise<void> {
  finished.value = false
  if (await store.loadProposals(props.patchId)) selection.value = initialSelection(proposals.value)
}

async function confirm(): Promise<void> {
  await store.importItems(props.patchId, items.value)
  finished.value = true
}

function close(): void {
  store.reset()
  emit('close')
}

onMounted(load)
</script>

<template>
  <div>
    <div class="modal fade show d-block" role="dialog" aria-modal="true" tabindex="-1" data-test="emblem-modal" style="overflow-y: auto" @keydown.esc="close">
      <div class="modal-dialog modal-xl modal-dialog-scrollable">
        <div class="modal-content">
          <div class="modal-header">
            <h5 class="modal-title">Importar emblemas</h5>
            <button type="button" class="close" aria-label="Cerrar" :disabled="importing" data-test="close" @click="close"><span aria-hidden="true">&times;</span></button>
          </div>
          <div class="modal-body">
            <div class="alert alert-warning small" data-test="licence-note">
              Los logos pertenecen a sus clubes y se usan según la licencia de
              <a :href="EMBLEM_SOURCE_URL" target="_blank" rel="noopener noreferrer" data-test="source-link">football-logos.cc</a>:
              solo para uso informativo, editorial o de aficionados (no comercial) y siempre con crédito a la fuente.
              El crédito "{{ EMBLEM_CREDIT }}" se muestra en el pie de la web y no debe retirarse.
            </div>

            <p v-if="loading" class="text-muted" data-test="loading">Consultando el catálogo de football-logos.cc...</p>
            <div v-else-if="error && !finished && !importing" class="alert alert-danger" data-test="load-error">
              {{ error }}
              <button type="button" class="btn btn-sm btn-outline-danger ml-2" data-test="retry" @click="load">Reintentar</button>
            </div>

            <div v-else-if="importing" data-test="progress">
              <div class="progress mb-2"><div class="progress-bar" :style="{ width: `${progress.total ? (progress.done / progress.total) * 100 : 0}%` }" /></div>
              <p class="text-muted mb-0">Descargando {{ progress.done }} de {{ progress.total }}...</p>
            </div>

            <div v-else-if="finished" data-test="result">
              <p class="font-weight-bold">{{ plural(stored, 'guardado', 'guardados') }}, {{ plural(failures.length, 'con error', 'con error') }}</p>
              <div v-if="error" class="text-danger small mb-2">{{ error }}</div>
              <ul v-if="failures.length" class="small">
                <li v-for="r in failures" :key="r.teamIndex">{{ teamName(r.teamIndex) }}: {{ reasonLabel(r.reason) }}</li>
              </ul>
            </div>

            <template v-else>
              <p v-if="withoutCandidates" class="text-muted small" data-test="no-candidates">
                {{ plural(withoutCandidates, 'equipo sin candidatos', 'equipos sin candidatos') }}: no se listan; puedes renombrarlos y reintentar.
              </p>
              <p v-if="!reviewable.length" class="text-muted" data-test="nothing">No hay equipos pendientes con coincidencias.</p>
              <div v-else class="table-responsive">
                <table class="table table-sm align-middle">
                  <thead><tr><th>Usar</th><th>Equipo</th><th>Logo propuesto</th><th /><th>Coincidencia</th></tr></thead>
                  <tbody>
                    <tr v-for="p in reviewable" :key="p.teamIndex" data-test="review-row">
                      <td>
                        <input v-if="selection[p.teamIndex]" v-model="selection[p.teamIndex]!.include" type="checkbox" :aria-label="`Importar emblema de ${p.name}`" data-test="include" />
                      </td>
                      <td>{{ p.name }} <small class="text-muted">({{ p.abbr }}, {{ p.kind === 'club' ? 'club' : 'selección' }})</small></td>
                      <td v-if="selection[p.teamIndex]">
                        <select v-model.number="selection[p.teamIndex]!.candidate" class="form-control form-control-sm" :aria-label="`Candidato para ${p.name}`" data-test="candidate">
                          <option v-for="(c, i) in p.candidates" :key="c.sourcePageUrl" :value="i">{{ c.name }} ({{ scorePercent(c.score) }})</option>
                        </select>
                      </td>
                      <td><Emblem :src="p.candidates[selection[p.teamIndex]?.candidate ?? 0]?.previewUrl" :name="p.name" :size="40" /></td>
                      <td data-test="score">
                        <span class="badge" :class="(p.candidates[selection[p.teamIndex]?.candidate ?? 0]?.score ?? 0) >= 0.85 ? 'badge-success' : 'badge-warning'">{{ scorePercent(p.candidates[selection[p.teamIndex]?.candidate ?? 0]?.score ?? 0) }}</span>
                      </td>
                    </tr>
                  </tbody>
                </table>
              </div>
            </template>
          </div>
          <div class="modal-footer justify-content-between">
            <small class="text-muted" data-test="attribution">{{ EMBLEM_CREDIT }}</small>
            <div>
              <button type="button" class="btn btn-default mr-1" :disabled="importing" data-test="cancel" @click="close">{{ finished ? 'Cerrar' : 'Cancelar' }}</button>
              <button v-if="!finished" type="button" class="btn btn-primary" :disabled="importing || loading || !items.length" data-test="confirm" @click="confirm">
                Guardar {{ plural(items.length, 'emblema', 'emblemas') }}
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
    <div class="modal-backdrop fade show" />
  </div>
</template>
