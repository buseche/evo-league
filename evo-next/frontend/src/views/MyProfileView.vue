<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from 'vue'
import { storeToRefs } from 'pinia'
import type { PatchTeam } from '@/api/types'
import AvatarPanel from '@/components/AvatarPanel.vue'
import SanctionBanner from '@/components/SanctionBanner.vue'
import SixProfilesTable from '@/components/SixProfilesTable.vue'
import TeamSelect from '@/components/TeamSelect.vue'
import TrophiesPanel from '@/components/TrophiesPanel.vue'
import { useNotify } from '@/composables/useNotify'
import { useAuthStore } from '@/stores/auth'
import { useProfileStore } from '@/stores/profile'
import { ALIAS_MAX, MESSAGE_MAX, toProfileUpdate, validateProfileForm, type ProfileErrors, type ProfileFormState } from '@/utils/profileForm'

const store = useProfileStore()
const auth = useAuthStore()
const notify = useNotify()
const { me, countries, teams, loading, saving, error, saveError } = storeToRefs(store)

const form = reactive<ProfileFormState>({ alias: '', message: '', nationality: '', country: '', favTeam1: null, favTeam2: null })
const errors = ref<ProfileErrors>({})

// Members without patches.manage cannot read the patch list, so they only see their current picks.
const teamOptions = computed<PatchTeam[]>(() => {
  if (teams.value.length) return teams.value
  return (me.value?.favTeams ?? []).flatMap((t) => (t ? [{ index: t.index, name: t.name, abbr: t.abbr, kind: 'club' as const, renamed: false }] : []))
})
const usedFor = (other: number | null) => (other === null ? [] : [other])

function fillForm(): void {
  if (!me.value) return
  const [first, second] = me.value.favTeams
  Object.assign(form, {
    alias: me.value.alias, message: me.value.message, nationality: me.value.nationality, country: me.value.country,
    favTeam1: first?.index ?? null, favTeam2: second?.index ?? null,
  })
}

async function submit(): Promise<void> {
  errors.value = validateProfileForm(form, countries.value)
  if (Object.keys(errors.value).length) return
  if (await store.save(toProfileUpdate(form))) {
    fillForm()
    void notify.success('Perfil guardado')
  }
}

watch(me, fillForm)
onMounted(async () => {
  if (await store.loadMe() && auth.can('patches.manage')) await store.loadTeams()
})
</script>

<template>
  <div>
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
                <input id="p-alias" v-model="form.alias" class="form-control" :class="{ 'is-invalid': errors.alias }" data-test="alias" />
                <div v-if="errors.alias" class="text-danger small" data-test="err-alias">{{ errors.alias }}</div>
              </div>
              <div class="form-group">
                <label for="p-message">Mensaje (máx. {{ MESSAGE_MAX }})</label>
                <input id="p-message" v-model="form.message" class="form-control" :class="{ 'is-invalid': errors.message }" data-test="message" />
                <div v-if="errors.message" class="text-danger small" data-test="err-message">{{ errors.message }}</div>
              </div>
              <div class="form-row">
                <div class="form-group col-md-6">
                  <label for="p-nat">Nacionalidad</label>
                  <select id="p-nat" v-model="form.nationality" class="form-control" :class="{ 'is-invalid': errors.nationality }" data-test="nationality">
                    <option value="">Sin especificar</option>
                    <option v-for="c in countries" :key="c" :value="c">{{ c }}</option>
                  </select>
                  <div v-if="errors.nationality" class="text-danger small" data-test="err-nationality">{{ errors.nationality }}</div>
                </div>
                <div class="form-group col-md-6">
                  <label for="p-country">País de residencia</label>
                  <select id="p-country" v-model="form.country" class="form-control" :class="{ 'is-invalid': errors.country }" data-test="country">
                    <option value="">Sin especificar</option>
                    <option v-for="c in countries" :key="c" :value="c">{{ c }}</option>
                  </select>
                  <div v-if="errors.country" class="text-danger small" data-test="err-country">{{ errors.country }}</div>
                </div>
              </div>
              <div class="form-group">
                <span class="d-block mb-1">Equipos favoritos</span>
                <TeamSelect v-model="form.favTeam1" :teams="teamOptions" :used-indexes="usedFor(form.favTeam2)" class="mr-2" />
                <TeamSelect v-model="form.favTeam2" :teams="teamOptions" :used-indexes="usedFor(form.favTeam1)" />
                <div v-if="errors.favTeams" class="text-danger small" data-test="err-teams">{{ errors.favTeams }}</div>
              </div>
              <div v-if="saveError" class="alert alert-danger mb-0" data-test="save-error">{{ saveError }}</div>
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
          <TrophiesPanel :trophies="me.trophies" />
        </div>
      </div>
    </template>
  </div>
</template>
