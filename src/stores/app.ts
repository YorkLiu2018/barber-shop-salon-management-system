import { defineStore } from 'pinia'
import { getHealth } from '@/api/health'
import type { HealthInfo } from '@/types/health'

export const useAppStore = defineStore('app', {
  state: () => ({
    health: null as HealthInfo | null,
    loading: false,
    error: '',
  }),
  actions: {
    async loadHealth() {
      this.loading = true
      this.error = ''
      try {
        this.health = await getHealth()
      } catch (error) {
        this.health = null
        this.error = error instanceof Error ? error.message : '无法连接本地服务，请重试。'
      } finally {
        this.loading = false
      }
    },
  },
})
