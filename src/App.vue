<script setup lang="ts">
import { onBeforeUnmount, onMounted } from 'vue'
import { useRouter } from 'vue-router'
import {
  NConfigProvider,
  NDialogProvider,
  NGlobalStyle,
  NMessageProvider,
  dateZhCN,
  zhCN,
} from 'naive-ui'
import type { GlobalThemeOverrides } from 'naive-ui'
import { getSession } from '@/api/auth'
import { useAuthStore } from '@/stores/auth'

const authStore = useAuthStore()
const router = useRouter()

async function handleUnauthorized() {
  if (!authStore.session) return
  // UNAUTHORIZED 也用于“密码错误”等凭证校验；只有后端会话确实失效时才退出登录。
  const session = await getSession().catch(() => null)
  if (session) return
  authStore.clearSession()
  void router.replace({ name: 'login', query: { redirect: router.currentRoute.value.fullPath } })
}

onMounted(() => {
  window.addEventListener('salon:unauthorized', handleUnauthorized)
})

onBeforeUnmount(() => {
  window.removeEventListener('salon:unauthorized', handleUnauthorized)
})

const themeOverrides: GlobalThemeOverrides = {
  common: {
    primaryColor: '#2563eb',
    primaryColorHover: '#3b82f6',
    primaryColorPressed: '#1d4ed8',
    primaryColorSuppl: '#2563eb',
    borderRadius: '8px',
    fontFamily: '"Microsoft YaHei UI", "Microsoft YaHei", "PingFang SC", sans-serif',
  },
}
</script>

<template>
  <n-config-provider :locale="zhCN" :date-locale="dateZhCN" :theme-overrides="themeOverrides">
    <n-global-style />
    <n-message-provider>
      <n-dialog-provider>
        <router-view />
      </n-dialog-provider>
    </n-message-provider>
  </n-config-provider>
</template>
