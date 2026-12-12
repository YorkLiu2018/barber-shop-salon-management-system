<script setup lang="ts">
import { reactive, ref, watch } from 'vue'
import {
  NAlert,
  NButton,
  NDescriptions,
  NDescriptionsItem,
  NForm,
  NFormItem,
  NInput,
  NModal,
  NSpace,
  useMessage,
} from 'naive-ui'
import { refund } from '@/api/transactions'
import type { TransactionPublic } from '@/types/models'
import { formatCents, formatCentsPlain, parsePositiveYuanToCents } from '@/utils/money'
import { OperationKey } from '@/utils/operationKey'

const props = defineProps<{
  show: boolean
  transaction: TransactionPublic | null
}>()
const emit = defineEmits<{
  'update:show': [value: boolean]
  saved: []
}>()
const message = useMessage()
const saving = ref(false)
const operationKey = new OperationKey()
const form = reactive({
  amount: '',
  reason: '',
})

watch(
  () => props.show,
  (show) => {
    if (!show || !props.transaction) return
    operationKey.start()
    form.amount = formatCentsPlain(props.transaction.refundableCents)
    form.reason = ''
  },
)

async function handleSave() {
  if (!props.transaction) return
  if (!form.amount.trim()) {
    message.warning('请输入退款金额。')
    return
  }
  if (!form.reason.trim()) {
    message.warning('请填写退款原因。')
    return
  }
  const cents = parsePositiveYuanToCents(form.amount)
  if (cents === null) {
    message.warning('退款金额格式不正确。')
    return
  }
  if (cents > props.transaction.refundableCents) {
    message.warning(`最多还能退 ${formatCents(props.transaction.refundableCents)}。`)
    return
  }
  saving.value = true
  try {
    await refund({
      transactionId: props.transaction.id,
      amountCents: cents,
      reason: form.reason.trim(),
      idempotencyKey: operationKey.start(),
    })
    message.success('退款成功，金额已退回会员卡余额。')
    operationKey.reset()
    emit('update:show', false)
    emit('saved')
  } catch (error) {
    message.error(error instanceof Error ? error.message : '退款失败，请重试。')
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <n-modal
    :show="show"
    preset="card"
    title="退款到会员卡余额"
    style="width: 500px"
    @update:show="emit('update:show', $event)"
  >
    <n-alert type="warning" :bordered="false" style="margin-bottom: 16px">
      退款会生成一条反向流水，原消费记录不会被修改。累计退款不能超过原消费金额。
    </n-alert>
    <n-descriptions v-if="transaction" :column="2" label-placement="left" bordered size="small">
      <n-descriptions-item label="原消费流水">#{{ transaction.id }}</n-descriptions-item>
      <n-descriptions-item label="消费金额">
        {{ formatCents(transaction.amountCents) }}
      </n-descriptions-item>
      <n-descriptions-item label="已退金额">
        {{ formatCents(transaction.refundedCents) }}
      </n-descriptions-item>
      <n-descriptions-item label="最多可退">
        {{ formatCents(transaction.refundableCents) }}
      </n-descriptions-item>
    </n-descriptions>
    <n-form label-placement="top" style="margin-top: 16px">
      <n-form-item label="退款金额（元）">
        <n-input v-model:value="form.amount" placeholder="例如：20.00">
          <template #prefix>¥</template>
        </n-input>
      </n-form-item>
      <n-form-item label="退款原因（必填）">
        <n-input
          v-model:value="form.reason"
          type="textarea"
          :rows="3"
          maxlength="200"
          show-count
          placeholder="例如：客户对服务不满意"
        />
      </n-form-item>
    </n-form>
    <template #footer>
      <n-space justify="end">
        <n-button @click="emit('update:show', false)">取消</n-button>
        <n-button type="primary" :loading="saving" @click="handleSave">确认退款</n-button>
      </n-space>
    </template>
  </n-modal>
</template>
