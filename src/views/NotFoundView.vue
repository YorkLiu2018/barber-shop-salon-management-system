<script setup lang="ts">
import { NButton, NResult } from 'naive-ui'
import { useRouter } from 'vue-router'

const router = useRouter()
</script>

<template>
  <div class="not-found-page">
    <n-result
      status="404"
      title="页面不存在"
      description="你访问的页面可能已被移动，或地址输入有误。"
    >
      <template #footer>
        <n-button type="primary" @click="router.push('/cashier')">返回收银台</n-button>
      </template>
    </n-result>
  </div>
</template>
