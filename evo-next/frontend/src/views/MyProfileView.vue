<script setup lang="ts">
import { nextTick, onMounted, reactive, ref } from 'vue'
import { storeToRefs } from 'pinia'
import AvatarPanel from '@/components/AvatarPanel.vue'
import SanctionBanner from '@/components/SanctionBanner.vue'
import SerialPanel from '@/components/SerialPanel.vue'
import SixProfilesTable from '@/components/SixProfilesTable.vue'
import TeamSelect from '@/components/TeamSelect.vue'
import TrophiesPanel from '@/components/TrophiesPanel.vue'
import { useNotify } from '@/composables/useNotify'
import { useProfileStore } from '@/stores/profile'
import { ALIAS_MAX, MESSAGE_MAX, toProfileUpdate, validateProfileForm, type ProfileErrors, type ProfileFormState } from '@/utils/profileForm'

const store = useProfileStore()
const notify = useNotify()
const { me, countries, teams, loading, saving, error, saveError } = storeToRefs(store)

const form = reactive<ProfileFormState>({ alias: '', message: '', nationality: '', country: '', favTeam1: null, favTeam2: null })
const errors = ref<ProfileErrors>({})
const root = ref<HTMLElement | null>(null)
const saveAlert = ref<HTMLElement | null>(null)

const usedFor = (other: number | null) => (other === null ? [] : [other])

function fillForm(): void {
  if (!me.value) return
  const [first, second] = me.value.favTeams
  Object.assign(form, {
    alias: me.value.alias, message: me.value.message, nationality: me.value.nationality, country: me.value.country,
    favTeam1: first?.index ?? null, favTeam2: second?.index ?? null,
  })
}

// Keyboard and screen-reader users must land on the problem, not stay on the submit button.
async function focusFirst(selector: string): Promise<void> {
  await nextTick()
  root.value?.querySelector<HTMLElement>(selector)?.focus()
}

async function submit(): Promise<void> {
  errors.value = validateProfileForm(form, countries.value)
  if (Object.keys(errors.value).length) return focusFirst('[aria-invalid="true"]')
  if (await store.save(toProfileUpdate(form))) {
    fillForm()
    void notify.success('Perfil guardado')
    return
  }
  await nextTick()
  saveAlert.value?.focus()
}

onMounted(async () => {
  const [loaded] = await Promise.all([store.loadMe(), store.loadTeams()])
  if (loaded) fillForm()
})
</script>

<template>
  <div ref="root">
    <div v-if="error" class="alert alert-danger" data-test="error">{{ error }}</div>
    <div v-if="loading && !me" class="text-center py-3"><i class="fas fa-spinner fa-spin" /> Cargando...</div>

    <template v-if="me">
      <SanctionBanner v-if="me.sanction" :sanction="me.sanction" />
      <div class="d-flex align-items-center mb-3">
        <h4 class="mb-0 mr-3" data-test="player-name">{{ me.name }}</h4>
        <RouterLink :to="`/players/${me.id}`" data-test="public-link">Ver mi perfil público</RouterLink>
      </div>

      <div class="row">
        <div class="col-lg-8">
          <form class="card" novalidate data-test="profile-form" @submit.prevent="submit">
            <div class="card-header"><h3 class="card-title">Datos personales</h3></div>
            <div class="card-body">
              <div class="form-group">
                <label for="p-alias">Alias (máx. {{ ALIAS_MAX }})</label>
                <input id="p-alias" v-model="form.alias" class="form-control" :class="{ 'is-invalid': errors.alias }" :aria-invalid="errors.alias ? 'true' : undefined" :aria-describedby="errors.alias ? 'err-alias' : undefined" data-test="alias" />
                <div v-if="errors.alias" id="err-alias" class="text-danger small" data-test="err-alias">{{ errors.alias }}</div>
              </div>
              <div class="form-group">
                <label for="p-message">Mensaje (máx. {{ MESSAGE_MAX }})</label>
                <input id="p-message" v-model="form.message" class="form-control" :class="{ 'is-invalid': errors.message }" :aria-invalid="errors.message ? 'true' : undefined" :aria-describedby="errors.message ? 'err-message' : undefined" data-test="message" />
                <div v-if="errors.message" id="err-message" class="text-danger small" data-test="err-message">{{ errors.message }}</div>
              </div>
              <div class="form-row">
                <div class="form-group col-md-6">
                  <label for="p-nat">Nacionalidad</label>
                  <select id="p-nat" v-model="form.nationality" class="form-control" :class="{ 'is-invalid': errors.nationality }" :aria-invalid="errors.nationality ? 'true' : undefined" :aria-describedby="errors.nationality ? 'err-nationality' : undefined" data-test="nationality">
                    <option value="">Sin especificar</option>
                    <option v-for="c in countries" :key="c" :value="c">{{ c }}</option>
                  </select>
                  <div v-if="errors.nationality" id="err-nationality" class="text-danger small" data-test="err-nationality">{{ errors.nationality }}</div>
                </div>
                <div class="form-group col-md-6">
                  <label for="p-country">País de residencia</label>
                  <select id="p-country" v-model="form.country" class="form-control" :class="{ 'is-invalid': errors.country }" :aria-invalid="errors.country ? 'true' : undefined" :aria-describedby="errors.country ? 'err-country' : undefined" data-test="country">
                    <option value="">Sin especificar</option>
                    <option v-for="c in countries" :key="c" :value="c">{{ c }}</option>
                  </select>
                  <div v-if="errors.country" id="err-country" class="text-danger small" data-test="err-country">{{ errors.country }}</div>
                </div>
              </div>
              <div class="form-group">
                <span id="p-teams" class="d-block mb-1">Equipos favoritos</span>
                <TeamSelect v-model="form.favTeam1" :teams="teams" :used-indexes="usedFor(form.favTeam2)" label="Equipo favorito 1" :invalid="!!errors.favTeams" describedby="err-teams" class="mr-2" />
                <TeamSelect v-model="form.favTeam2" :teams="teams" :used-indexes="usedFor(form.favTeam1)" label="Equipo favorito 2" :invalid="!!errors.favTeams" describedby="err-teams" />
                <div v-if="errors.favTeams" id="err-teams" class="text-danger small" data-test="err-teams">{{ errors.favTeams }}</div>
              </div>
              <div v-if="saveError" ref="saveAlert" tabindex="-1" role="alert" class="alert alert-danger mb-0" data-test="save-error">{{ saveError }}</div>
            </div>
            <div class="card-footer">
              <button type="submit" class="btn btn-primary" :disabled="saving" data-test="save">Guardar</button>
            </div>
          </form>
          <div class="card">
            <div class="card-header"><h3 class="card-title">Perfiles de Sixserver</h3></div>
            <div class="card-body p-0"><SixProfilesTable :profiles="me.sixProfiles" /></div>
          </div>
        </div>
        <div class="col-lg-4">
          <AvatarPanel />
          <SerialPanel />
          <TrophiesPanel :trophies="me.trophies" />
        </div>
      </div>
    </template>
  </div>
</template>
