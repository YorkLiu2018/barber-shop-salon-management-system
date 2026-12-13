<script setup lang="ts">
import { computed, h } from 'vue'
import type { Component } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { NIcon, NMenu } from 'naive-ui'
import type { MenuOption } from 'naive-ui'
import {
  CashOutline,
  CutOutline,
  PeopleOutline,
  PersonOutline,
  ReceiptOutline,
  SettingsOutline,
  ShieldCheckmarkOutline,
  BookOutline,
  CallOutline,
  StatsChartOutline,
} from '@vicons/ionicons5'
import { useAppStore } from '@/stores/app'
import { useAuthStore } from '@/stores/auth'

const route = useRoute()
const router = useRouter()
const authStore = useAuthStore()
const appStore = useAppStore()

function renderIcon(icon: Component) {
  return () => h(NIcon, null, { default: () => h(icon) })
}

const menuOptions = computed<MenuOption[]>(() => {
  const options: MenuOption[] = [
    { label: '收银台', key: '/cashier', icon: renderIcon(CashOutline) },
    { label: '客户管理', key: '/customers', icon: renderIcon(PeopleOutline) },
  ]
  if (authStore.isAdmin) {
    options.push(
      { label: '流水查询', key: '/transactions', icon: renderIcon(ReceiptOutline) },
      { label: '报表', key: '/reports', icon: renderIcon(StatsChartOutline) },
      { label: '服务项目', key: '/service-items', icon: renderIcon(CutOutline) },
      { label: '员工管理', key: '/staff', icon: renderIcon(PersonOutline) },
      { label: '审计日志', key: '/audit-logs', icon: renderIcon(ShieldCheckmarkOutline) },
      { label: '系统设置', key: '/settings', icon: renderIcon(SettingsOutline) },
    )
  }
  options.push(
    { label: '使用说明', key: '/help', icon: renderIcon(BookOutline) },
    { label: '联系我们', key: '/contact', icon: renderIcon(CallOutline) },
  )
  return options
})

const activeKey = computed(() => {
  if (route.path.startsWith('/customers')) return '/customers'
  return route.path
})

function handleUpdateValue(key: string) {
  void router.push(key)
}
</script>

<template>
  <div class="sidebar">
    <div class="sidebar__brand">
      <div class="sidebar__mark">理</div>
      <div>
        <div class="sidebar__title">{{ authStore.setupStatus?.shopName ?? '理发店' }}</div>
        <div class="sidebar__subtitle">会员管理系统</div>
      </div>
    </div>

    <div class="sidebar__menu">
      <n-menu :value="activeKey" :options="menuOptions" @update:value="handleUpdateValue" />
    </div>

    <div class="sidebar__footer">v{{ appStore.health?.appVersion ?? '1.1.0' }} · 本地单机版</div>
  </div>
</template>

<style scoped>
.sidebar {
  height: 100%;
  display: flex;
  flex-direction: column;
  padding: 18px 12px 12px;
}

.sidebar__brand {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 0 10px 18px;
}

.sidebar__mark {
  width: 38px;
  height: 38px;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: 50%;
  background: #2563eb;
  color: #ffffff;
  font-size: 18px;
  font-weight: 700;
}

.sidebar__title {
  max-width: 130px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 16px;
  font-weight: 600;
  color: #111827;
}

.sidebar__subtitle {
  margin-top: 2px;
  font-size: 12px;
  color: #9ca3af;
}

.sidebar__menu {
  flex: 1;
}

.sidebar__footer {
  padding: 12px 10px 4px;
  border-top: 1px solid #eef2f7;
  color: #9ca3af;
  font-size: 12px;
}
</style>
