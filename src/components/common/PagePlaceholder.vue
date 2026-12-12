<script setup lang="ts">
import { NCard, NEmpty, NTag } from 'naive-ui'

defineProps<{
  title: string
  description: string
  phase: string
}>()
</script>

<template>
  <div class="app-page">
    <n-card :bordered="false" class="placeholder-card">
      <template #header>
        <div class="placeholder-header">
          <span class="placeholder-title">{{ title }}</span>
          <n-tag type="info" size="small">{{ phase }}</n-tag>
        </div>
      </template>
      <p class="placeholder-description">{{ description }}</p>
      <n-empty description="此页面将在后续阶段实现" />
    </n-card>
  </div>
</template>

<style scoped>
.placeholder-card {
  max-width: 1100px;
  border-radius: 12px;
}

.placeholder-header {
  display: flex;
  align-items: center;
  gap: 12px;
}

.placeholder-title {
  font-size: 20px;
  font-weight: 600;
  color: #111827;
}

.placeholder-description {
  margin: 0 0 24px;
  color: #6b7280;
  line-height: 1.8;
}
</style>
