<script setup lang="ts">
import { reactive, ref, watch } from 'vue'
import {
  NButton,
  NForm,
  NFormItem,
  NInput,
  NModal,
  NSpace,
  useMessage,
} from 'naive-ui'
import { changePassword } from '@/api/auth'

const props = defineProps<{ show: boolean }>()
const emit = defineEmits<{ 'update:show': [value: boolean] }>()
const message = useMessage()
const saving = ref(false)
const form = reactive({ oldPassword: '', newPassword: '', confirmPassword: '' })

watch(
  () => props.show,
  (show) => {
    if (!show) return
    form.oldPassword = ''
    form.newPassword = ''
    form.confirmPassword = ''
  },
)

async function submit() {
  if (!form.oldPassword) {
    message.warning('请输入当前密码。')
    return
  }
  if (form.newPassword.length < 8) {
    message.warning('新密码至少 8 位。')
    return
  }
  if (form.newPassword !== form.confirmPassword) {
    message.warning('两次输入的新密码不一致。')
    return
  }
  saving.value = true
  try {
    await changePassword(form.oldPassword, form.newPassword)
    message.success('密码已修改，请记住新密码。')
    emit('update:show', false)
  } catch (error) {
    message.error(error instanceof Error ? error.message : '修改密码失败。')
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <n-modal
    :show="show"
    preset="card"
    title="修改我的密码"
    style="width: 460px"
    @update:show="emit('update:show', $event)"
  >
    <n-form label-placement="top">
      <n-form-item label="当前密码">
        <n-input v-model:value="form.oldPassword" type="password" show-password-on="click" />
      </n-form-item>
      <n-form-item label="新密码（至少 8 位）">
        <n-input v-model:value="form.newPassword" type="password" show-password-on="click" />
      </n-form-item>
      <n-form-item label="确认新密码">
        <n-input v-model:value="form.confirmPassword" type="password" show-password-on="click" />
      </n-form-item>
    </n-form>
    <template #footer>
      <n-space justify="end">
        <n-button @click="emit('update:show', false)">取消</n-button>
        <n-button type="primary" :loading="saving" @click="submit">确认修改</n-button>
      </n-space>
    </template>
  </n-modal>
</template>
