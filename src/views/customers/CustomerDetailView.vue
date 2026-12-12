<script setup lang="ts">
import { h, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import {
  NButton,
  NCard,
  NDataTable,
  NEmpty,
  NGrid,
  NGridItem,
  NSpace,
  NSpin,
  NTag,
  useDialog,
  useMessage,
} from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import CustomerFormModal from '@/components/customer/CustomerFormModal.vue'
import AdjustModal from '@/components/transaction/AdjustModal.vue'
import { getCustomer, setCustomerStatus } from '@/api/customers'
import { useAuthStore } from '@/stores/auth'
import type { CustomerDetail, TransactionPublic } from '@/types/models'
import {
  cardStatusLabels,
  customerStatusLabels,
  formatDateTime,
  genderLabels,
  transactionTypeLabels,
  transactionTypeTagTypes,
} from '@/utils/labels'
import { formatCents } from '@/utils/money'

const route = useRoute()
const router = useRouter()
const authStore = useAuthStore()
const message = useMessage()
const dialog = useDialog()

const detail = ref<CustomerDetail | null>(null)
const loading = ref(false)
const showEdit = ref(false)
const showAdjust = ref(false)

const customerId = Number(route.params.id)

const transactionColumns: DataTableColumns<TransactionPublic> = [
  {
    title: '时间',
    key: 'createdAt',
    width: 170,
    render: (row) => formatDateTime(row.createdAt),
  },
  {
    title: '类型',
    key: 'type',
    width: 90,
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
    width: 120,
    render: (row) => h('span', { class: 'money' }, formatCents(row.amountCents)),
  },
  {
    title: '赠送',
    key: 'gift',
    width: 100,
    render: (row) => (row.giftCents ? formatCents(row.giftCents) : '—'),
  },
  {
    title: '余额变动',
    key: 'delta',
    width: 120,
    render: (row) => {
      const value = row.balanceDeltaCents
      return h(
        'span',
        { class: value < 0 ? 'money money--negative' : 'money money--positive' },
        `${value > 0 ? '+' : ''}${formatCents(value)}`,
      )
    },
  },
  {
    title: '操作后余额',
    key: 'balanceAfter',
    width: 130,
    render: (row) => formatCents(row.balanceAfterCents),
  },
  { title: '操作员', key: 'operator', width: 100, render: (row) => row.operatorName },
  { title: '备注', key: 'note', render: (row) => row.note || '—' },
]

async function load() {
  loading.value = true
  try {
    detail.value = await getCustomer(customerId)
  } catch (error) {
    message.error(error instanceof Error ? error.message : '客户信息加载失败。')
  } finally {
    loading.value = false
  }
}

async function toggleStatus() {
  if (!detail.value) return
  const next = detail.value.customer.status === 'active' ? 'disabled' : 'active'
  const action = next === 'disabled' ? '停用' : '启用'
  dialog.warning({
    title: `${action}客户`,
    content: `确定要${action}客户「${detail.value.customer.name}」吗？停用不会删除任何数据。`,
    positiveText: action,
    negativeText: '取消',
    onPositiveClick: async () => {
      try {
        await setCustomerStatus(customerId, next)
        message.success(`客户已${action}。`)
        await load()
      } catch (error) {
        message.error(error instanceof Error ? error.message : '操作失败。')
      }
    },
  })
}

onMounted(load)
</script>

<template>
  <div class="app-page">
    <n-spin :show="loading">
      <template v-if="detail">
        <n-card :bordered="false" class="detail-head">
          <div class="detail-head__row">
            <div>
              <div class="detail-head__name-row">
                <h2>{{ detail.customer.name }}</h2>
                <n-tag :type="detail.customer.status === 'active' ? 'success' : 'default'" round>
                  {{ customerStatusLabels[detail.customer.status] }}
                </n-tag>
              </div>
              <p class="detail-head__meta">
                {{ detail.customer.phone }}
                <span v-if="detail.customer.gender"> · {{ genderLabels[detail.customer.gender] }}</span>
                <span> · 卡号 {{ detail.card.cardNo }}</span>
                <span> · 开卡 {{ formatDateTime(detail.customer.createdAt) }}</span>
              </p>
              <p v-if="detail.customer.note" class="detail-head__note">备注：{{ detail.customer.note }}</p>
            </div>
            <n-space>
              <n-button
                size="large"
                type="primary"
                @click="router.push({ path: '/cashier', query: { customerId } })"
              >
                去收银台
              </n-button>
              <n-button size="large" @click="showEdit = true">编辑资料</n-button>
              <n-button v-if="authStore.isAdmin" size="large" @click="showAdjust = true">调账</n-button>
              <n-button
                v-if="authStore.isAdmin"
                size="large"
                :type="detail.customer.status === 'active' ? 'warning' : 'success'"
                @click="toggleStatus"
              >
                {{ detail.customer.status === 'active' ? '停用客户' : '启用客户' }}
              </n-button>
            </n-space>
          </div>
        </n-card>

        <n-grid :cols="4" :x-gap="16" class="stats-grid">
          <n-grid-item>
            <n-card :bordered="false" class="stat-card">
              <div class="stat-card__label">当前余额</div>
              <div class="stat-card__value" :class="{ 'stat-card__value--negative': detail.card.balanceCents < 0 }">
                {{ formatCents(detail.card.balanceCents) }}
              </div>
            </n-card>
          </n-grid-item>
          <n-grid-item>
            <n-card :bordered="false" class="stat-card">
              <div class="stat-card__label">累计充值</div>
              <div class="stat-card__value stat-card__value--small">
                {{ formatCents(detail.card.totalRechargeCents) }}
              </div>
            </n-card>
          </n-grid-item>
          <n-grid-item>
            <n-card :bordered="false" class="stat-card">
              <div class="stat-card__label">累计消费</div>
              <div class="stat-card__value stat-card__value--small">
                {{ formatCents(detail.card.totalConsumeCents) }}
              </div>
            </n-card>
          </n-grid-item>
          <n-grid-item>
            <n-card :bordered="false" class="stat-card">
              <div class="stat-card__label">卡状态</div>
              <div class="stat-card__value stat-card__value--small">
                {{ cardStatusLabels[detail.card.status] }}
              </div>
              <div class="stat-card__hint">
                最近消费：{{ formatDateTime(detail.card.lastConsumeAt) }}
              </div>
            </n-card>
          </n-grid-item>
        </n-grid>

        <n-card :bordered="false" class="page-card" title="最近 20 条流水">
          <n-data-table
            v-if="detail.recentTransactions.length"
            :columns="transactionColumns"
            :data="detail.recentTransactions"
            :row-key="(row: TransactionPublic) => row.id"
            size="small"
          />
          <n-empty v-else description="暂无流水" />
        </n-card>
      </template>
    </n-spin>

    <CustomerFormModal
      v-if="detail"
      v-model:show="showEdit"
      :customer="detail.customer"
      @saved="load"
    />
    <AdjustModal
      v-if="detail"
      v-model:show="showAdjust"
      :customer-id="detail.customer.id"
      :customer-name="detail.customer.name"
      @saved="load"
    />
  </div>
</template>

<style scoped>
.detail-head,
.stat-card,
.page-card {
  border-radius: 12px;
}

.detail-head {
  margin-bottom: 16px;
}

.detail-head__row {
  display: flex;
  justify-content: space-between;
  gap: 24px;
}

.detail-head__name-row {
  display: flex;
  align-items: center;
  gap: 10px;
}

.detail-head__name-row h2 {
  margin: 0;
  font-size: 26px;
  color: #111827;
}

.detail-head__meta {
  margin: 10px 0 0;
  color: #6b7280;
}

.detail-head__note {
  margin: 8px 0 0;
  color: #6b7280;
}

.stats-grid {
  margin-bottom: 16px;
}

.stat-card__label {
  color: #6b7280;
  font-size: 13px;
}

.stat-card__value {
  margin-top: 8px;
  font-size: 30px;
  font-weight: 700;
  color: #111827;
  font-variant-numeric: tabular-nums;
}

.stat-card__value--small {
  font-size: 22px;
}

.stat-card__value--negative {
  color: #dc2626;
}

.stat-card__hint {
  margin-top: 4px;
  font-size: 12px;
  color: #9ca3af;
}

.money {
  font-variant-numeric: tabular-nums;
}

:deep(.money--negative) {
  color: #dc2626;
}

:deep(.money--positive) {
  color: #059669;
}
</style>
