<script setup lang="ts">
import { reactive, ref } from 'vue'
import { useRouter } from 'vue-router'
import {
  NButton,
  NCard,
  NForm,
  NFormItem,
  NFormItemGi,
  NGrid,
  NInput,
  useMessage,
} from 'naive-ui'
import { useAuthStore } from '@/stores/auth'

const authStore = useAuthStore()
const router = useRouter()
const message = useMessage()

const form = reactive({
  shopName: '',
  name: '',
  username: '',
  password: '',
  confirmPassword: '',
})
const loading = ref(false)

async function handleSetup() {
  if (!form.shopName.trim()) {
    message.warning('请输入店名。')
    return
  }
  if (!form.name.trim()) {
    message.warning('请输入管理员姓名。')
    return
  }
  if (!form.username.trim()) {
    message.warning('请输入管理员用户名。')
    return
  }
  if (form.password.length < 8) {
    message.warning('密码至少 8 位。')
    return
  }
  if (form.password !== form.confirmPassword) {
    message.warning('两次输入的密码不一致。')
    return
  }
  loading.value = true
  try {
    await authStore.setup({
      shopName: form.shopName.trim(),
      name: form.name.trim(),
      username: form.username.trim(),
      password: form.password,
    })
    message.success('初始化完成，已自动登录。')
    await router.replace('/cashier')
  } catch (error) {
    message.error(error instanceof Error ? error.message : '初始化失败，请重试。')
  } finally {
    loading.value = false
  }
}
</script>

<template>
  <div class="auth-page">
    <n-card :bordered="false" class="auth-card setup-card">
      <h1 class="auth-card__title">首次初始化</h1>
      <p class="auth-card__text">
        创建店名和管理员账号。管理员可以管理员工、退款、调账、查看报表和备份数据。
      </p>

      <n-form label-placement="top">
        <n-form-item label="店名">
          <n-input v-model:value="form.shopName" size="large" placeholder="例如：小王理发店" autofocus />
        </n-form-item>
        <n-grid :cols="2" :x-gap="16">
          <n-form-item-gi label="管理员姓名">
            <n-input v-model:value="form.name" size="large" placeholder="例如：王师傅" />
          </n-form-item-gi>
          <n-form-item-gi label="登录用户名">
            <n-input v-model:value="form.username" size="large" placeholder="例如：admin" />
          </n-form-item-gi>
        </n-grid>
        <n-grid :cols="2" :x-gap="16">
          <n-form-item-gi label="密码（至少 8 位）">
            <n-input v-model:value="form.password" type="password" show-password-on="click" size="large" />
          </n-form-item-gi>
          <n-form-item-gi label="确认密码">
            <n-input
              v-model:value="form.confirmPassword"
              type="password"
              show-password-on="click"
              size="large"
              @keyup.enter="handleSetup"
            />
          </n-form-item-gi>
        </n-grid>
      </n-form>

      <n-button type="primary" size="large" block :loading="loading" @click="handleSetup">
        创建管理员并开始使用
      </n-button>
      <div class="auth-card__footer">初始化完成后请妥善保管管理员密码</div>
    </n-card>
  </div>
</template>

<style scoped>
.setup-card {
  width: 560px;
}

:deep(.n-form-item) {
  margin-bottom: 16px;
}
</style>
