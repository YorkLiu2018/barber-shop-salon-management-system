<script setup lang="ts">
import { onMounted } from 'vue'
import { useRouter } from 'vue-router'
import { NAlert, NButton, NLayout, NLayoutSider } from 'naive-ui'
import AppHeader from './AppHeader.vue'
import AppSidebar from './AppSidebar.vue'
import { useAppStore } from '@/stores/app'
import { useAuthStore } from '@/stores/auth'
import { formatDateTime } from '@/utils/labels'

const appStore = useAppStore()
const authStore = useAuthStore()
const router = useRouter()

onMounted(() => {
  void appStore.loadHealth()
  void authStore.refreshSetup()
})
</script>

<template>
  <n-layout has-sider class="app-layout">
    <n-layout-sider :width="220" bordered class="app-sider">
      <AppSidebar />
    </n-layout-sider>
    <div class="app-main">
      <AppHeader />
      <n-alert
        v-if="authStore.setupStatus && !authStore.setupStatus.integrityOk"
        type="error"
        class="backup-banner"
        :bordered="false"
      >
        数据安全模式已开启：{{ authStore.setupStatus.integrityMismatchCount }} 张会员卡的余额与流水不一致，资金操作已被阻断。
        请恢复通过校验的备份或联系维护人员处理。
        <n-button
          v-if="authStore.isAdmin"
          text
          type="error"
          class="backup-banner__action"
          @click="router.push('/settings')"
        >
          查看对账
        </n-button>
      </n-alert>
      <n-alert
        v-if="authStore.setupStatus?.backupDue"
        type="warning"
        class="backup-banner"
        :bordered="false"
      >
        <template v-if="authStore.setupStatus.lastBackupAt">
          已有超过 7 天没有备份数据（上次备份：{{ formatDateTime(authStore.setupStatus.lastBackupAt) }}），为保护会员余额和流水，请尽快备份数据库。
        </template>
        <template v-else>
          还没有备份过数据，为保护会员余额和流水，请尽快备份数据库。
        </template>
        <n-button
          v-if="authStore.isAdmin"
          text
          type="warning"
          class="backup-banner__action"
          @click="router.push('/settings')"
        >
          去备份
        </n-button>
      </n-alert>
      <main class="app-content">
        <router-view />
      </main>
    </div>
  </n-layout>
</template>

<style scoped>
.app-layout {
  height: 100vh;
}

.app-sider {
  background: #ffffff;
}

.app-main {
  min-width: 0;
  display: flex;
  flex: 1;
  flex-direction: column;
  background: #f5f7fa;
}

.app-content {
  flex: 1;
  overflow: auto;
}

.backup-banner {
  border-radius: 0;
}

.backup-banner__action {
  margin-left: 8px;
  font-weight: 600;
}
</style>
