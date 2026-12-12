import { defineStore } from 'pinia'
import {
  getSession,
  getSetupStatus,
  login as loginApi,
  logout as logoutApi,
  setupAdmin,
} from '@/api/auth'
import type { SetupAdminInput, SetupStatus, StaffPublic } from '@/types/models'

export const useAuthStore = defineStore('auth', {
  state: () => ({
    session: null as StaffPublic | null,
    setupStatus: null as SetupStatus | null,
    ready: false,
    initializing: false,
    error: '',
  }),
  getters: {
    isAdmin: (state) => state.session?.role === 'admin',
    shopName: (state) => state.setupStatus?.shopName ?? '理发店会员管理系统',
    backupDue: (state) => state.setupStatus?.backupDue ?? false,
  },
  actions: {
    async initialize(force = false) {
      if (this.ready && !force) return
      this.initializing = true
      this.error = ''
      try {
        this.setupStatus = await getSetupStatus()
      } catch (error) {
        this.error = error instanceof Error ? error.message : '无法读取初始化状态，请重启应用。'
      }
      try {
        this.session = await getSession()
      } catch (error) {
        this.session = null
        if (!this.error) {
          this.error = error instanceof Error ? error.message : '无法读取登录状态，请重新登录。'
        }
      } finally {
        this.ready = true
        this.initializing = false
      }
    },
    async login(username: string, password: string) {
      this.session = await loginApi(username, password)
      await this.refreshSetup()
      return this.session
    },
    async setup(input: SetupAdminInput) {
      this.session = await setupAdmin(input)
      await this.refreshSetup()
      return this.session
    },
    async logout() {
      try {
        await logoutApi()
      } catch {
        // 本地会话仍需清除；后端会话失效/网络异常不应把用户困在已登录界面。
      } finally {
        this.session = null
      }
    },
    async refreshSetup() {
      this.setupStatus = await getSetupStatus()
    },
    clearSession() {
      this.session = null
    },
  },
})
