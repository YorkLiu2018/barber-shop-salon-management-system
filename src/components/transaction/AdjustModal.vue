<script setup lang="ts">
import { reactive, ref, watch } from 'vue'
import {
  NAlert,
  NButton,
  NForm,
  NFormItem,
  NInput,
  NModal,
  NRadioButton,
  NRadioGroup,
  NSpace,
  useMessage,
} from 'naive-ui'
import { adjust } from '@/api/transactions'
import { parsePositiveYuanToCents } from '@/utils/money'
import { OperationKey } from '@/utils/operationKey'

const props = defineProps<{
  show: boolean
  customerId: number
  customerName: string
  relatedTransactionId?: number | null
}>()
const emit = defineEmits<{
  'update:show': [value: boolean]
  saved: []
}>()
const message = useMessage()
const saving = ref(false)
const operationKey = new OperationKey()
const form = reactive({
  direction: 'increase' as 'increase' | 'decrease',
  amount: '',
  reason: '',
})

watch(
  () => props.show,
  (show) => {
    if (!show) return
    operationKey.start()
    form.direction = 'increase'
    form.amount = ''
    form.reason = ''
  },
)

async function handleSave() {
  if (!form.amount.trim()) {
    message.warning('请输入大于 0 的调账金额。')
    return
  }
  if (!form.reason.trim()) {
    message.warning('调账必须填写原因。')
    return
  }
  const cents = parsePositiveYuanToCents(form.amount)
  if (cents === null) {
    message.warning('金额格式不正确，最多两位小数，单笔不超过 ¥1,000,000.00。')
    return
  }
  saving.value = true
  try {
    await adjust({
      customerId: props.customerId,
      deltaCents: form.direction === 'increase' ? cents : -cents,
      reason: form.reason.trim(),
      relatedTransactionId: props.relatedTransactionId ?? null,
      idempotencyKey: operationKey.start(),
    })
    message.success('调账成功，余额已更新。')
    operationKey.reset()
    emit('update:show', false)
    emit('saved')
  } catch (error) {
    message.error(error instanceof Error ? error.message : '调账失败，请重试。')
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <n-modal
    :show="show"
    preset="card"
    title="管理员调账"
    style="width: 480px"
    @update:show="emit('update:show', $event)"
  >
    <n-alert type="warning" :bordered="false" style="margin-bottom: 16px">
      调账会直接改变客户余额，但不会改变累计充值/消费。请填写真实原因，操作会写入审计日志。
    </n-alert>
    <p class="adjust-customer">客户：{{ customerName }}</p>
    <n-form label-placement="top">
      <n-form-item label="调整方向">
        <n-radio-group v-model:value="form.direction">
          <n-radio-button value="increase">增加余额</n-radio-button>
          <n-radio-button value="decrease">减少余额</n-radio-button>
        </n-radio-group>
      </n-form-item>
      <n-form-item label="金额（元）">
        <n-input v-model:value="form.amount" placeholder="例如：50.00">
          <template #prefix>¥</template>
        </n-input>
      </n-form-item>
      <n-form-item label="原因（必填）">
        <n-input
          v-model:value="form.reason"
          type="textarea"
          :rows="3"
          maxlength="200"
          show-count
          placeholder="例如：补录上次未入账的充值"
        />
      </n-form-item>
    </n-form>
    <template #footer>
      <n-space justify="end">
        <n-button @click="emit('update:show', false)">取消</n-button>
        <n-button type="primary" :loading="saving" @click="handleSave">确认调账</n-button>
      </n-space>
    </template>
  </n-modal>
</template>

<style scoped>
.adjust-customer {
  margin: 0 0 12px;
  font-size: 16px;
  font-weight: 600;
}
</style>
