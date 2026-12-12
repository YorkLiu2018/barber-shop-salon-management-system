<script setup lang="ts">
import { reactive, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { NButton, NCard, NForm, NFormItem, NInput, useMessage } from 'naive-ui'
import { useAuthStore } from '@/stores/auth'

const authStore = useAuthStore()
const router = useRouter()
const route = useRoute()
const message = useMessage()

const form = reactive({ username: '', password: '' })
const loading = ref(false)

async function handleLogin() {
  if (!form.username.trim() || !form.password) {
    message.warning('请输入用户名和密码。')
    return
  }
  loading.value = true
  try {
    await authStore.login(form.username.trim(), form.password)
    message.success('登录成功，欢迎回来。')
    const redirect = typeof route.query.redirect === 'string' ? route.query.redirect : '/cashier'
    await router.replace(redirect)
  } catch (error) {
    message.error(error instanceof Error ? error.message : '登录失败，请重试。')
  } finally {
    loading.value = false
  }
}
</script>

<template>
  <div class="auth-page">
    <n-card :bordered="false" class="auth-card login-card">
      <div class="login-brand">
        <div class="login-brand__mark">理</div>
        <div>
          <h1 class="auth-card__title">{{ authStore.setupStatus?.shopName ?? '理发店会员管理系统' }}</h1>
          <p class="auth-card__text">请输入员工账号登录。所有数据保存在本机，不依赖网络。</p>
        </div>
      </div>

      <n-form :show-label="false" @keyup.enter="handleLogin">
        <n-form-item label="用户名">
          <n-input
            v-model:value="form.username"
            size="large"
            placeholder="请输入用户名"
            autofocus
          />
        </n-form-item>
        <n-form-item label="密码">
          <n-input
            v-model:value="form.password"
            type="password"
            show-password-on="click"
            size="large"
            placeholder="请输入密码"
          />
        </n-form-item>
      </n-form>

      <n-button type="primary" size="large" block :loading="loading" @click="handleLogin">
        登录
      </n-button>
      <div class="auth-card__footer">本地单机版 · 数据仅保存在此电脑</div>
    </n-card>
  </div>
</template>

<style scoped>
.login-card {
  width: 460px;
}

.login-brand {
  display: flex;
  gap: 14px;
  align-items: flex-start;
  margin-bottom: 8px;
}

.login-brand__mark {
  flex: none;
  width: 46px;
  height: 46px;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: 14px;
  background: #2563eb;
  color: #fff;
  font-size: 22px;
  font-weight: 700;
}

.login-brand .auth-card__title {
  font-size: 22px;
}

.login-brand .auth-card__text {
  margin-bottom: 10px;
  font-size: 13px;
}

:deep(.n-form-item) {
  margin-bottom: 18px;
}
</style>
