<script setup lang="ts">
import { onBeforeUnmount, ref } from 'vue'
import { searchPlayers } from '@/api/tournaments'
import type { AdminPlayer } from '@/api/types'

const props = defineProps<{ selected: AdminPlayer[] }>()
const emit = defineEmits<{ 'update:selected': [players: AdminPlayer[]] }>()

const query = ref('')
const results = ref<AdminPlayer[]>([])
let timer: ReturnType<typeof setTimeout> | undefined

function onInput(): void {
  clearTimeout(timer)
  timer = setTimeout(async () => {
    try {
      results.value = await searchPlayers(query.value.trim())
    } catch {
      results.value = []
    }
  }, 300)
}
onBeforeUnmount(() => clearTimeout(timer))

const isSelected = (p: AdminPlayer) => props.selected.some((s) => s.id === p.id)
const add = (p: AdminPlayer) => !isSelected(p) && emit('update:selected', [...props.selected, p])
const remove = (p: AdminPlayer) => emit('update:selected', props.selected.filter((s) => s.id !== p.id))

function move(index: number, delta: number): void {
  const next = [...props.selected]
  const target = index + delta
  if (target < 0 || target >= next.length) return
  const [item] = next.splice(index, 1)
  next.splice(target, 0, item as AdminPlayer)
  emit('update:selected', next)
}
</script>

<template>
  <div class="row">
    <div class="col-md-6">
      <input v-model="query" class="form-control mb-2" placeholder="Buscar jugador..." data-test="search" @input="onInput" />
      <ul class="list-group">
        <li v-for="p in results" :key="p.id" class="list-group-item d-flex justify-content-between py-1" data-test="result">
          {{ p.name }}
          <button type="button" class="btn btn-xs btn-outline-success" :disabled="isSelected(p)" data-test="add" @click="add(p)">Agregar</button>
        </li>
      </ul>
    </div>
    <div class="col-md-6">
      <p class="mb-1"><strong data-test="counter">{{ selected.length }}</strong> jugadores seleccionados</p>
      <ol class="pl-3">
        <li v-for="(p, i) in selected" :key="p.id" data-test="selected">
          {{ p.name }}
          <slot name="row" :player="p" :index="i" />
          <button type="button" class="btn btn-xs btn-link" data-test="up" :disabled="i === 0" @click="move(i, -1)"><i class="fas fa-arrow-up" /></button>
          <button type="button" class="btn btn-xs btn-link" data-test="down" :disabled="i === selected.length - 1" @click="move(i, 1)"><i class="fas fa-arrow-down" /></button>
          <button type="button" class="btn btn-xs btn-link text-danger" data-test="remove" @click="remove(p)"><i class="fas fa-times" /></button>
        </li>
      </ol>
    </div>
  </div>
</template>
