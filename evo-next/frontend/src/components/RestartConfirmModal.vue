<script setup lang="ts">
defineProps<{ onlineUsers: number | null }>()
const emit = defineEmits<{ confirm: []; cancel: [] }>()
</script>

<template>
  <div>
    <div class="modal fade show d-block" role="dialog" aria-modal="true" tabindex="-1" data-test="restart-modal">
      <div class="modal-dialog">
        <div class="modal-content">
          <div class="modal-header">
            <h5 class="modal-title">Reiniciar el servidor de juego</h5>
          </div>
          <div class="modal-body">
            <p v-if="onlineUsers !== null" class="font-weight-bold" data-test="online-users">{{ onlineUsers }} jugadores conectados serán desconectados</p>
            <p v-else class="font-weight-bold" data-test="online-users">No se pudo consultar los jugadores conectados; todos serán desconectados</p>
            <p class="mb-0">Los números de lobby pueden cambiar si has reordenado, añadido o eliminado lobbies. El reinicio tarda unos segundos.</p>
          </div>
          <div class="modal-footer">
            <button type="button" class="btn btn-default" data-test="modal-cancel" @click="emit('cancel')">Cancelar</button>
            <button type="button" class="btn btn-danger" data-test="modal-confirm" @click="emit('confirm')">Reiniciar ahora</button>
          </div>
        </div>
      </div>
    </div>
    <div class="modal-backdrop fade show" />
  </div>
</template>
