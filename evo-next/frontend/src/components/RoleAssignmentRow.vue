<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import type { RoleAssignment, RoleDef } from '@/api/adminTypes'

const props = defineProps<{ assignment: RoleAssignment; roles: RoleDef[]; isSelf: boolean; saving: boolean; error: string | null }>()
const emit = defineEmits<{ save: [roles: string[]] }>()

const LEGACY_HINT = 'Heredado del sistema anterior (solo lectura)'

const selected = ref<string[]>([...props.assignment.roles])
watch(() => props.assignment.roles, (r) => (selected.value = [...r]))

const labelOf = (key: string) => props.roles.find((r) => r.key === key)?.label ?? key
const dirty = computed(() => {
  const a = [...selected.value].sort().join(',')
  return a !== [...props.assignment.roles].sort().join(',')
})

function toggle(key: string, checked: boolean): void {
  selected.value = checked ? [...selected.value, key] : selected.value.filter((k) => k !== key)
}
</script>

<template>
  <tr data-test="assignment-row">
    <td>
      {{ assignment.name }}
      <div v-if="isSelf" class="small text-muted" data-test="self-note">No puedes cambiar tus propios roles.</div>
    </td>
    <td>
      <label v-for="r in roles" :key="r.key" class="mr-3 mb-0 font-weight-normal">
        <input type="checkbox" :checked="selected.includes(r.key)" :disabled="isSelf || saving" :data-test="`role-${r.key}`" @change="toggle(r.key, ($event.target as HTMLInputElement).checked)" />
        {{ r.label }}
      </label>
      <div v-if="error" class="text-danger small mt-1" data-test="row-error">{{ error }}</div>
    </td>
    <td>
      <span v-for="k in assignment.implicitRoles" :key="`r-${k}`" class="badge badge-secondary mr-1" :title="LEGACY_HINT" data-test="implicit-role">{{ labelOf(k) }}</span>
      <span v-for="k in assignment.implicitPermissions" :key="`p-${k}`" class="badge badge-light border mr-1" :title="LEGACY_HINT" data-test="implicit-permission">{{ k }}</span>
    </td>
    <td class="text-right">
      <button type="button" class="btn btn-xs btn-primary" :disabled="isSelf || saving || !dirty" data-test="save" @click="emit('save', selected)">Guardar</button>
    </td>
  </tr>
</template>
