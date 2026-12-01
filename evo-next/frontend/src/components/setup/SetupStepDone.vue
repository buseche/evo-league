<script setup lang="ts">
defineProps<{ pending: boolean; error: string }>()
defineEmits<{ enter: [] }>()
</script>

<template>
  <div class="text-center">
    <i class="fas fa-check-circle fa-4x text-success mb-3" />
    <p class="lead mb-1" data-test="done-message">La configuración ha terminado.</p>
    <p class="text-muted">El superadministrador ya está creado y tu sesión está iniciada.</p>
    <div v-if="error" class="alert alert-danger" role="alert" data-test="error">{{ error }}</div>
    <button type="button" class="btn btn-success btn-block" :disabled="pending" data-test="enter" @click="$emit('enter')">
      {{ pending ? 'Entrando...' : 'Entrar al panel' }}
    </button>
  </div>
</template>
