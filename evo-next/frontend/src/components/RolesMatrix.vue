<script setup lang="ts">
import type { RolesCatalog } from '@/api/adminTypes'

defineProps<{ catalog: RolesCatalog }>()
</script>

<template>
  <div class="table-responsive">
    <table class="table table-sm table-bordered mb-0" data-test="matrix">
      <thead>
        <tr>
          <th>Permiso</th>
          <th v-for="r in catalog.roles" :key="r.key" class="text-center" :data-test="`role-col-${r.key}`">{{ r.label }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="p in catalog.permissions" :key="p.key" :data-test="`perm-row-${p.key}`">
          <td>{{ p.label }}</td>
          <td v-for="r in catalog.roles" :key="r.key" class="text-center">
            <i v-if="r.permissions.includes(p.key)" class="fas fa-check text-success" :data-test="`has-${r.key}-${p.key}`" aria-label="Incluido" />
            <span v-else class="text-muted" aria-label="No incluido">-</span>
          </td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
