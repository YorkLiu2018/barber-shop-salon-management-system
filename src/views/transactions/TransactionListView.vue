<script setup lang="ts">
import { h, onMounted, reactive, ref } from 'vue'
import { open } from '@tauri-apps/plugin-dialog'
import {
  NButton,
  NCard,
  NDataTable,
  NDatePicker,
  NDescriptions,
  NDescriptionsItem,
  NEmpty,
  NModal,
  NSelect,
  NSpace,
  NTag,
  useMessage,
} from 'naive-ui'
import type { DataTableColumns, SelectOption } from 'naive-ui'
import AdjustModal from '@/components/transaction/AdjustModal.vue'
import RefundModal from '@/components/transaction/RefundModal.vue'
import { searchCustomers } from '@/api/customers'
import { listStaff } from '@/api/staff'
import { exportTransactionsCsv } from '@/api/system'
import { getTransactionDetail, listTransactions } from '@/api/transactions'
import type {
  TransactionFilter,
  TransactionItemPublic,
  TransactionPublic,
  TransactionType,
} from '@/types/models'
import {
  formatDateTime,
  payMethodLabels,
  transactionStatusLabels,
  transactionTypeLabels,
  transactionTypeTagTypes,
} from '@/utils/labels'
import { formatCents } from '@/utils/money'

const message = useMessage()

const typeOptions = [
  { label: '充值', value: 'recharge' },
  { label: '消费', value: 'consume' },
  { label: '退款', value: 'refund' },
  { label: '调账', value: 'adjust' },
]
const customerOptions = ref<SelectOption[]>([])
const operatorOptions = ref<SelectOption[]>([])

const filters = reactive({
  transactionType: null as TransactionType | null,
  customerId: null as number | null,
  operatorId: null as number | null,
  range: null as [number, number] | null,
})
const rows = ref<TransactionPublic[]>([])
const loading = ref(false)
const page = ref(1)
const pageSize = ref(20)
const total = ref(0)

const detail = ref<TransactionPublic | null>(null)
const showDetail = ref(false)
const showRefund = ref(false)
const showAdjust = ref(false)
const detailTarget = ref<TransactionPublic | null>(null)

const columns: DataTableColumns<TransactionPublic> = [
  { title: '时间', key: 'createdAt', width: 165, render: (row) => formatDateTime(row.createdAt) },
  { title: '流水号', key: 'id', width: 80, render: (row) => `#${row.id}` },
  {
    title: '客户',
    key: 'customer',
    width: 150,
    render: (row) => `${row.customerName}（${row.customerPhone}）`,
  },
  {
    title: '类型',
    key: 'type',
    width: 80,
    render: (row) =>
      h(
        NTag,
        { size: 'small', type: transactionTypeTagTypes[row.type] },
        { default: () => transactionTypeLabels[row.type] },
      ),
  },
  {
    title: '金额',
    key: 'amount',
    width: 110,
    render: (row) => formatCents(row.amountCents),
  },
  {
    title: '赠送',
    key: 'gift',
    width: 90,
    render: (row) => (row.giftCents ? formatCents(row.giftCents) : '—'),
  },
  {
    title: '余额后',
    key: 'balanceAfter',
    width: 120,
    render: (row) => formatCents(row.balanceAfterCents),
  },
  { title: '支付', key: 'pay', width: 80, render: (row) => (row.payMethod ? payMethodLabels[row.payMethod] : '—') },
  { title: '操作员', key: 'operator', width: 90, render: (row) => row.operatorName },
  {
    title: '状态',
    key: 'status',
    width: 80,
    render: (row) => transactionStatusLabels[row.status],
  },
  {
    title: '可退',
    key: 'refundable',
    width: 100,
    render: (row) => (row.type === 'consume' ? formatCents(row.refundableCents) : '—'),
  },
  {
    title: '操作',
    key: 'actions',
    width: 90,
    render: (row) =>
      h(NButton, {
        size: 'small',
        quaternary: true,
        type: 'primary',
        onClick: () => openDetail(row),
      }, { default: () => '详情' }),
  },
]

const itemColumns: DataTableColumns<TransactionItemPublic> = [
  { title: '项目', key: 'itemName' },
  { title: '单价', key: 'unitPrice', width: 110, render: (row) => formatCents(row.unitPriceCents) },
  { title: '数量', key: 'quantity', width: 80 },
  { title: '小计', key: 'amount', width: 120, render: (row) => formatCents(row.amountCents) },
]

function buildFilter(): TransactionFilter {
  let from: string | null = null
  let to: string | null = null
  if (filters.range) {
    const [start, end] = filters.range
    from = new Date(start).toISOString()
    const endDate = new Date(end)
    endDate.setHours(23, 59, 59, 999)
    to = endDate.toISOString()
  }
  return {
    customerId: filters.customerId,
    transactionType: filters.transactionType,
    operatorId: filters.operatorId,
    from,
    to,
    limit: pageSize.value,
    offset: (page.value - 1) * pageSize.value,
  }
}

async function load(resetPage = false) {
  if (resetPage) page.value = 1
  loading.value = true
  try {
    const result = await listTransactions(buildFilter())
    rows.value = result.items
    total.value = result.total
  } catch (error) {
    message.error(error instanceof Error ? error.message : '流水加载失败。')
  } finally {
    loading.value = false
  }
}

async function searchCustomerOptions(query: string) {
  try {
    const result = await searchCustomers(query, 20, 0)
    customerOptions.value = result.map((row) => ({
      label: `${row.customer.name}（${row.customer.phone}）`,
      value: row.customer.id,
    }))
  } catch {
    customerOptions.value = []
  }
}

async function openDetail(row: TransactionPublic) {
  try {
    detail.value = await getTransactionDetail(row.id)
    showDetail.value = true
  } catch (error) {
    message.error(error instanceof Error ? error.message : '流水详情加载失败。')
  }
}

function openRefund() {
  if (!detail.value) return
  detailTarget.value = detail.value
  showRefund.value = true
}

function openAdjust() {
  if (!detail.value) return
  detailTarget.value = detail.value
  showAdjust.value = true
}

async function afterChange() {
  showDetail.value = false
  await load()
}

async function exportCsv() {
  const dir = await open({ directory: true, multiple: false, title: '选择导出目录' })
  if (!dir) return
  try {
    const result = await exportTransactionsCsv(dir, buildFilter())
    message.success(`已导出 ${result.rows} 条流水：${result.path}`)
  } catch (error) {
    message.error(error instanceof Error ? error.message : '导出失败。')
  }
}

onMounted(async () => {
  try {
    const staff = await listStaff()
    operatorOptions.value = staff.map((item) => ({
      label: `${item.name}（${item.username}）`,
      value: item.id,
    }))
  } catch {
    operatorOptions.value = []
  }
  await load()
})
</script>

<template>
  <div class="app-page">
    <n-card :bordered="false" class="page-card">
      <div class="page-head">
        <div>
          <h2 class="page-title">流水查询</h2>
          <p class="page-subtitle">仅管理员可查看全量流水；退款与调账会生成新流水并写入审计日志。</p>
        </div>
        <n-button @click="exportCsv">导出当前筛选 CSV</n-button>
      </div>

      <div class="filters">
        <n-select
          v-model:value="filters.transactionType"
          :options="typeOptions"
          clearable
          placeholder="流水类型"
          style="width: 130px"
          @update:value="load(true)"
        />
        <n-select
          v-model:value="filters.customerId"
          :options="customerOptions"
          filterable
          remote
          clearable
          placeholder="搜索客户"
          style="width: 220px"
          :on-search="searchCustomerOptions"
          @update:value="load(true)"
        />
        <n-select
          v-model:value="filters.operatorId"
          :options="operatorOptions"
          clearable
          placeholder="操作员"
          style="width: 170px"
          @update:value="load(true)"
        />
        <n-date-picker
          v-model:value="filters.range"
          type="daterange"
          clearable
          start-placeholder="开始日期"
          end-placeholder="结束日期"
          style="width: 280px"
          @update:value="load(true)"
        />
        <n-button @click="load(true)">刷新</n-button>
      </div>

      <n-data-table
        :columns="columns"
        :data="rows"
        :loading="loading"
        :row-key="(row: TransactionPublic) => row.id"
        :pagination="{
          page,
          pageSize,
          itemCount: total,
          showSizePicker: true,
          pageSizes: [20, 50, 100],
          onChange: (value: number) => {
            page = value
            load()
          },
          onUpdatePageSize: (value: number) => {
            pageSize = value
            page = 1
            load()
          },
        }"
        remote
        size="small"
        :scroll-x="1500"
      />
    </n-card>

    <n-modal v-model:show="showDetail" preset="card" title="流水详情" style="width: 720px">
      <template v-if="detail">
        <n-descriptions :column="2" label-placement="left" bordered size="small">
          <n-descriptions-item label="流水号">#{{ detail.id }}</n-descriptions-item>
          <n-descriptions-item label="类型">
            <n-tag size="small" :type="transactionTypeTagTypes[detail.type]">
              {{ transactionTypeLabels[detail.type] }}
            </n-tag>
          </n-descriptions-item>
          <n-descriptions-item label="客户">
            {{ detail.customerName }}（{{ detail.customerPhone }}）
          </n-descriptions-item>
          <n-descriptions-item label="操作员">{{ detail.operatorName }}</n-descriptions-item>
          <n-descriptions-item label="金额">{{ formatCents(detail.amountCents) }}</n-descriptions-item>
          <n-descriptions-item label="赠送">
            {{ detail.giftCents ? formatCents(detail.giftCents) : '—' }}
          </n-descriptions-item>
          <n-descriptions-item label="余额变动">
            {{ detail.balanceDeltaCents > 0 ? '+' : '' }}{{ formatCents(detail.balanceDeltaCents) }}
          </n-descriptions-item>
          <n-descriptions-item label="操作后余额">
            {{ formatCents(detail.balanceAfterCents) }}
          </n-descriptions-item>
          <n-descriptions-item label="支付方式">
            {{ detail.payMethod ? payMethodLabels[detail.payMethod] : '—' }}
          </n-descriptions-item>
          <n-descriptions-item label="关联流水">
            {{ detail.relatedTransactionId ? `#${detail.relatedTransactionId}` : '—' }}
          </n-descriptions-item>
          <n-descriptions-item label="已退 / 可退">
            {{ formatCents(detail.refundedCents) }} / {{ formatCents(detail.refundableCents) }}
          </n-descriptions-item>
          <n-descriptions-item label="时间">{{ formatDateTime(detail.createdAt) }}</n-descriptions-item>
          <n-descriptions-item label="备注" :span="2">{{ detail.note || '—' }}</n-descriptions-item>
        </n-descriptions>

        <template v-if="detail.items.length">
          <h4 class="detail-subtitle">消费项目</h4>
          <n-data-table
            :columns="itemColumns"
            :data="detail.items"
            :row-key="(row: TransactionItemPublic) => `${row.serviceItemId}-${row.itemName}`"
            size="small"
          />
        </template>

        <n-space justify="end" style="margin-top: 16px">
          <n-button
            v-if="detail.type === 'consume' && detail.refundableCents > 0"
            type="warning"
            @click="openRefund"
          >
            退款
          </n-button>
          <n-button type="primary" ghost @click="openAdjust">调账</n-button>
        </n-space>
      </template>
      <n-empty v-else description="流水不存在" />
    </n-modal>

    <RefundModal v-model:show="showRefund" :transaction="detailTarget" @saved="afterChange" />
    <AdjustModal
      v-if="detailTarget"
      v-model:show="showAdjust"
      :customer-id="detailTarget.customerId"
      :customer-name="detailTarget.customerName"
      :related-transaction-id="detailTarget.id"
      @saved="afterChange"
    />
  </div>
</template>

<style scoped>
.page-card {
  border-radius: 12px;
}

.page-head {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: 16px;
}

.page-title {
  margin: 0;
  font-size: 22px;
}

.page-subtitle {
  margin: 6px 0 0;
  color: #6b7280;
}

.filters {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
  align-items: center;
  margin: 18px 0 12px;
}

.detail-subtitle {
  margin: 18px 0 10px;
}
</style>
