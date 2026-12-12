<script setup lang="ts">
import { reactive, ref, watch } from 'vue'
import {
  NButton,
  NForm,
  NFormItem,
  NInput,
  NModal,
  NSelect,
  NSpace,
  useMessage,
} from 'naive-ui'
import { createCustomer, updateCustomer } from '@/api/customers'
import type { CustomerPublic, Gender } from '@/types/models'

const props = defineProps<{
  show: boolean
  customer: CustomerPublic | null
}>()
const emit = defineEmits<{
  'update:show': [value: boolean]
  saved: []
}>()
const message = useMessage()
const saving = ref(false)
const form = reactive({
  name: '',
  phone: '',
  gender: null as Gender | null,
  note: '',
})

const genderOptions = [
  { label: '男', value: 'male' },
  { label: '女', value: 'female' },
  { label: '其他', value: 'other' },
]

watch(
  () => props.show,
  (show) => {
    if (!show) return
    form.name = props.customer?.name ?? ''
    form.phone = props.customer?.phone ?? ''
    form.gender = props.customer?.gender ?? null
    form.note = props.customer?.note ?? ''
  },
)

async function handleSave() {
  if (!form.name.trim()) {
    message.warning('请输入客户姓名。')
    return
  }
  if (!/^1[3-9]\d{9}$/.test(form.phone.trim())) {
    message.warning('请输入 11 位中国大陆手机号。')
    return
  }
  saving.value = true
  try {
    const input = {
      name: form.name.trim(),
      phone: form.phone.trim(),
      gender: form.gender,
      note: form.note.trim() || null,
    }
    if (props.customer) {
      await updateCustomer(props.customer.id, input)
      message.success('客户资料已更新。')
    } else {
      await createCustomer(input)
      message.success('客户已创建，会员卡已自动开好。')
    }
    emit('update:show', false)
    emit('saved')
  } catch (error) {
    message.error(error instanceof Error ? error.message : '保存失败，请重试。')
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <n-modal
    :show="show"
    preset="card"
    :title="customer ? '编辑客户' : '新增客户'"
    style="width: 480px"
    @update:show="emit('update:show', $event)"
  >
    <n-form label-placement="top">
      <n-form-item label="姓名">
        <n-input v-model:value="form.name" placeholder="请输入客户姓名" autofocus />
      </n-form-item>
      <n-form-item label="手机号（唯一）">
        <n-input v-model:value="form.phone" placeholder="11 位手机号" maxlength="11" />
      </n-form-item>
      <n-form-item label="性别（可选）">
        <n-select
          v-model:value="form.gender"
          :options="genderOptions"
          clearable
          placeholder="可不填"
        />
      </n-form-item>
      <n-form-item label="备注（可选）">
        <n-input v-model:value="form.note" type="textarea" :rows="2" placeholder="例如：常剪短发" />
      </n-form-item>
    </n-form>
    <template #footer>
      <n-space justify="end">
        <n-button @click="emit('update:show', false)">取消</n-button>
        <n-button type="primary" :loading="saving" @click="handleSave">保存</n-button>
      </n-space>
    </template>
  </n-modal>
</template>
