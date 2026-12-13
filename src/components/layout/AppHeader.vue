<script setup lang="ts">
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'
import { NButton, NSpace, NTag } from 'naive-ui'
import ChangePasswordModal from '@/components/auth/ChangePasswordModal.vue'
import { useAppStore } from '@/stores/app'
import { useAuthStore } from '@/stores/auth'
import { staffRoleLabels } from '@/utils/labels'

const appStore = useAppStore()
const authStore = useAuthStore()
const router = useRouter()
const showChangePassword = ref(false)
const appVersion = computed(() => appStore.health?.appVersion ?? '1.1.0')

const statusType = computed<'default' | 'success' | 'error'>(() => {
  if (appStore.loading) return 'default'
  if (appStore.health?.ok) return 'success'
  return 'error'
})

const statusText = computed(() => {
  if (appStore.loading) return '正在检查数据库…'
  if (appStore.health?.ok) return '数据库已连接'
  return '数据库未连接'
})

async function handleLogout() {
  await authStore.logout()
  await router.replace('/login')
}
</script>

<template>
  <header class="app-header">
    <div class="app-header__left">
      <span class="app-header__title">{{ authStore.shopName }}</span>
      <n-tag type="info" size="small" round>v{{ appVersion }}</n-tag>
    </div>

    <n-space align="center" :size="12">
      <n-tag v-if="authStore.session" size="small" round>
        {{ authStore.session.name }} · {{ staffRoleLabels[authStore.session.role] }}
      </n-tag>
      <n-tag :type="statusType" size="small" round :title="appStore.error">
        {{ statusText }}
      </n-tag>
      <n-button v-if="!appStore.loading && !appStore.health?.ok" size="small" @click="appStore.loadHealth">
        重试
      </n-button>
      <n-button
        v-if="authStore.session"
        size="small"
        quaternary
        @click="showChangePassword = true"
      >
        修改密码
      </n-button>
      <n-button v-if="authStore.session" size="small" quaternary @click="handleLogout">
        退出登录
      </n-button>
    </n-space>
    <ChangePasswordModal v-model:show="showChangePassword" />
  </header>
</template>

<style scoped>
.app-header {
  height: 64px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 24px;
  background: #ffffff;
  border-bottom: 1px solid #e5e7eb;
}

.app-header__left {
  display: flex;
  align-items: center;
  gap: 12px;
}

.app-header__title {
  font-size: 18px;
  font-weight: 600;
  color: #111827;
}
</style>
