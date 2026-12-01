<script setup lang="ts">
import { ref } from 'vue'
import type { Member, MemberStatus } from '@/api/adminTypes'
import MemberHistory from '@/components/MemberHistory.vue'
import { formatDay, isHttpUrl } from '@/utils/format'

defineProps<{ members: Member[]; canApprove: boolean; canBan: boolean; busy: boolean }>()
const emit = defineEmits<{ approve: [m: Member]; reject: [m: Member]; ban: [m: Member]; unban: [m: Member]; warn: [m: Member] }>()

const STATUS: Record<MemberStatus, { label: string; cls: string }> = {
  pending: { label: 'Pendiente', cls: 'badge-warning' },
  active: { label: 'Activo', cls: 'badge-success' },
  banned: { label: 'Baneado', cls: 'badge-danger' },
  rejected: { label: 'Rechazado', cls: 'badge-secondary' },
}

const openHistory = ref<number | null>(null)
const toggleHistory = (id: number) => {
  openHistory.value = openHistory.value === id ? null : id
}
</script>

<template>
  <table class="table table-hover mb-0" data-test="members-table">
    <thead><tr><th>Nombre</th><th>Email</th><th>Alta</th><th>Estado</th><th class="text-right">Acciones</th></tr></thead>
    <tbody>
      <template v-for="m in members" :key="m.id">
        <tr data-test="member-row">
          <td>{{ m.name }}</td>
          <td data-test="mail">{{ m.mail ?? '' }}</td>
          <td>{{ m.joinDate ? formatDay(m.joinDate) : '-' }}</td>
          <td>
            <span class="badge" :class="STATUS[m.status].cls" data-test="status">{{ STATUS[m.status].label }}</span>
            <div v-if="m.activeBan" class="small text-muted" data-test="ban-info">
              {{ m.activeBan.reason }} -
              {{ m.activeBan.expiresAt ? `hasta ${formatDay(m.activeBan.expiresAt)}` : 'permanente' }}
              <a v-if="m.activeBan.forumLink && isHttpUrl(m.activeBan.forumLink)" :href="m.activeBan.forumLink" target="_blank" rel="noopener noreferrer">foro</a>
            </div>
            <div v-else-if="m.status === 'rejected' && m.rejectReason" class="small text-muted" data-test="reject-reason">{{ m.rejectReason }}</div>
          </td>
          <td class="text-right text-nowrap">
            <button v-if="canApprove && m.status === 'pending'" type="button" class="btn btn-xs btn-success" :disabled="busy" data-test="approve" @click="emit('approve', m)">Aprobar</button>
            <button v-if="canApprove && m.status === 'pending'" type="button" class="btn btn-xs btn-outline-danger ml-1" :disabled="busy" data-test="reject" @click="emit('reject', m)">Rechazar</button>
            <template v-if="canBan">
              <button v-if="m.status === 'active'" type="button" class="btn btn-xs btn-danger ml-1" :disabled="busy" data-test="ban" @click="emit('ban', m)">Banear</button>
              <button v-if="m.status === 'banned'" type="button" class="btn btn-xs btn-info ml-1" :disabled="busy" data-test="unban" @click="emit('unban', m)">Desbanear</button>
              <button v-if="m.status === 'active' || m.status === 'banned'" type="button" class="btn btn-xs btn-warning ml-1" :disabled="busy" data-test="warn" @click="emit('warn', m)">Advertir</button>
              <button type="button" class="btn btn-xs btn-default ml-1" :aria-expanded="openHistory === m.id" data-test="history-toggle" @click="toggleHistory(m.id)">Historial</button>
            </template>
          </td>
        </tr>
        <tr v-if="openHistory === m.id" data-test="history-row-wrap">
          <td colspan="5" class="bg-light"><MemberHistory :member-id="m.id" /></td>
        </tr>
      </template>
    </tbody>
  </table>
</template>
