<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { usePatchesStore } from '@/stores/patches'
import { normalizeForm, validateTournamentForm, type FormErrors, type TournamentFormInput } from '@/utils/tournamentForm'

defineProps<{ loading: boolean }>()
const emit = defineEmits<{ submit: [form: TournamentFormInput] }>()

const patches = usePatchesStore()
const hasGroupStage = computed(() => form.format !== 'knockout')
const errors = ref<FormErrors>({})
const form = reactive<TournamentFormInput>({
  name: '', format: 'groups', numGroups: 2, qualifiersPerGroup: 2, groupLegs: 1,
  finalFormat: 'knockout', knockoutLegs: 1, finalLegs: 1, finalLeagueLegs: 1, thirdPlace: false,
  startsAt: '', patchId: null,
})

watch(() => form.format, () => Object.assign(form, normalizeForm(form)))

function submit(): void {
  errors.value = validateTournamentForm(form)
  if (Object.keys(errors.value).length === 0) emit('submit', { ...form })
}
</script>

<template>
  <form class="card-body border-bottom" data-test="form" novalidate @submit.prevent="submit">
    <div class="form-group">
      <label for="t-name">Nombre</label>
      <input id="t-name" v-model="form.name" class="form-control" :class="{ 'is-invalid': errors.name }" data-test="name" />
      <div v-if="errors.name" class="invalid-feedback" data-test="err-name">{{ errors.name }}</div>
    </div>

    <div class="form-row">
      <div class="form-group col-md-4">
        <label for="t-format">Formato del torneo</label>
        <select id="t-format" v-model="form.format" class="form-control" data-test="format">
          <option value="league">Liga (un solo grupo)</option>
          <option value="groups">Grupos</option>
          <option value="knockout">Eliminatorias directas</option>
        </select>
      </div>
    </div>

    <h6 v-if="hasGroupStage" class="text-muted">Primera fase</h6>
    <div v-if="hasGroupStage" class="form-row">
      <div v-if="form.format === 'groups'" class="form-group col-md-3">
        <label for="t-groups">Grupos</label>
        <input id="t-groups" v-model.number="form.numGroups" type="number" class="form-control" :class="{ 'is-invalid': errors.numGroups }" data-test="num-groups" />
        <div v-if="errors.numGroups" class="invalid-feedback" data-test="err-groups">{{ errors.numGroups }}</div>
      </div>
      <div class="form-group col-md-3">
        <label for="t-legs">Partidos por rival</label>
        <select id="t-legs" v-model.number="form.groupLegs" class="form-control" data-test="legs">
          <option :value="1">Solo ida</option>
          <option :value="2">Ida y vuelta</option>
        </select>
      </div>
    </div>

    <h6 class="text-muted">{{ hasGroupStage ? 'Fase final' : 'Eliminatoria' }}</h6>
    <div class="form-row">
      <div v-if="hasGroupStage" class="form-group col-md-3">
        <label for="t-final">Formato</label>
        <select id="t-final" v-model="form.finalFormat" class="form-control" :class="{ 'is-invalid': errors.finalFormat }" data-test="final-format">
          <option v-if="form.format === 'league'" value="none">Sin fase final</option>
          <option value="knockout">Eliminatoria</option>
          <option value="league">Liguilla final</option>
        </select>
        <div v-if="errors.finalFormat" class="invalid-feedback" data-test="err-final-format">{{ errors.finalFormat }}</div>
      </div>
      <div v-if="hasGroupStage && form.finalFormat !== 'none'" class="form-group col-md-3">
        <label for="t-q">Clasificados por grupo</label>
        <input id="t-q" v-model.number="form.qualifiersPerGroup" type="number" class="form-control" :class="{ 'is-invalid': errors.qualifiersPerGroup }" data-test="qualifiers" />
        <div v-if="errors.qualifiersPerGroup" class="invalid-feedback" data-test="err-qualifiers">{{ errors.qualifiersPerGroup }}</div>
      </div>
      <template v-if="form.finalFormat === 'knockout'">
        <div class="form-group col-md-3">
          <label for="t-kl">Partidos por cruce</label>
          <select id="t-kl" v-model.number="form.knockoutLegs" class="form-control" data-test="knockout-legs">
            <option :value="1">Solo ida</option>
            <option :value="2">Ida y vuelta</option>
          </select>
        </div>
        <div class="form-group col-md-3">
          <label for="t-fl">Partidos de la final</label>
          <select id="t-fl" v-model.number="form.finalLegs" class="form-control" data-test="final-legs">
            <option :value="1">Solo ida</option>
            <option :value="2">Ida y vuelta</option>
          </select>
        </div>
      </template>
      <div v-if="form.finalFormat === 'league'" class="form-group col-md-3">
        <label for="t-fll">Partidos por rival</label>
        <select id="t-fll" v-model.number="form.finalLeagueLegs" class="form-control" data-test="final-league-legs">
          <option :value="1">Solo ida</option>
          <option :value="2">Ida y vuelta</option>
        </select>
      </div>
    </div>
    <div v-if="form.finalFormat === 'knockout'" class="form-group form-check">
      <input id="t-third" v-model="form.thirdPlace" type="checkbox" class="form-check-input" :class="{ 'is-invalid': errors.thirdPlace }" data-test="third-place" />
      <label class="form-check-label" for="t-third">{{ hasGroupStage ? 'Partido por el tercer puesto (mínimo 4 clasificados)' : 'Partido por el tercer puesto (al menos 4 jugadores; se comprueba al sortear)' }}</label>
      <div v-if="errors.thirdPlace" class="text-danger small" data-test="err-third-place">{{ errors.thirdPlace }}</div>
    </div>

    <div class="form-row">
      <div class="form-group col-md-6">
        <label for="t-start">Inicio (opcional)</label>
        <input id="t-start" v-model="form.startsAt" type="datetime-local" class="form-control" />
      </div>
      <div class="form-group col-md-6">
        <label for="t-patch">Parche (opcional)</label>
        <select id="t-patch" v-model="form.patchId" class="form-control" data-test="patch">
          <option :value="null">Sin parche</option>
          <option v-for="p in patches.list" :key="p.id" :value="p.id">{{ p.name }}</option>
        </select>
      </div>
    </div>
    <button type="submit" class="btn btn-success" data-test="submit" :disabled="loading">Crear</button>
  </form>
</template>
