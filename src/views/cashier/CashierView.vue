<script setup lang="ts">
import { computed, h, onBeforeUnmount, onMounted, reactive, ref } from 'vue'
import { useRoute } from 'vue-router'
import {
  NAlert,
  NButton,
  NCard,
  NDataTable,
  NEmpty,
  NForm,
  NFormItem,
  NGrid,
  NGridItem,
  NInput,
  NList,
  NListItem,
  NModal,
  NRadioButton,
  NRadioGroup,
  NSelect,
  NSpace,
  NSpin,
  NTag,
  NThing,
  useMessage,
} from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import type { EChartsOption } from 'echarts'
import EChart from '@/components/common/EChart.vue'
import { getCustomer, getCustomerConsumptionStats, searchCustomers } from '@/api/customers'
import { listServiceItems } from '@/api/serviceItems'
import { consume, recharge } from '@/api/transactions'
import { ApiClientError } from '@/api/client'
import { useAuthStore } from '@/stores/auth'
import type {
  CustomerConsumptionStats,
  CustomerDetail,
  CustomerSummary,
  ConsumptionGranularity,
  CustomerStatsQuery,
  PayMethod,
  ServiceItemPublic,
  TransactionPublic,
} from '@/types/models'
import {
  cardStatusLabels,
  customerStatusLabels,
  formatShortDateTime,
  transactionTypeLabels,
  transactionTypeTagTypes,
} from '@/utils/labels'
import {
  formatCents,
  parsePositiveYuanToCents,
  parseYuanToCents,
} from '@/utils/money'

const route = useRoute()
const authStore = useAuthStore()
const message = useMessage()

const searchText = ref('')
const searchResults = ref<CustomerSummary[]>([])
const searching = ref(false)
const loadingCustomer = ref(false)
const selected = ref<CustomerDetail | null>(null)
const serviceItems = ref<ServiceItemPublic[]>([])

const currentYear = new Date().getFullYear()
const statsGranularity = ref<ConsumptionGranularity>('year')
const statsYear = ref(currentYear)
const statsMonth = ref(new Date().getMonth() + 1)
const statsQuarter = ref(Math.floor(new Date().getMonth() / 3) + 1)
const stats = ref<CustomerConsumptionStats | null>(null)
const statsLoading = ref(false)
const yearOptions = Array.from({ length: currentYear - 2000 + 1 }, (_, index) => ({
  label: `${currentYear - index} 年`,
  value: currentYear - index,
}))
const monthOptions = Array.from({ length: 12 }, (_, index) => ({
  label: `${index + 1} 月`,
  value: index + 1,
}))
const quarterOptions = Array.from({ length: 4 }, (_, index) => ({
  label: `第 ${index + 1} 季度`,
  value: index + 1,
}))

const consumeMode = ref<'items' | 'manual' | 'recharge'>('items')
const cart = reactive<{ item: ServiceItemPublic; quantity: number }[]>([])
const manualAmount = ref('')
const note = ref('')

const showConsumeConfirm = ref(false)
const consumeSubmitting = ref(false)
const needOverdraft = ref(false)
const adminReason = ref('')
const authAdminUsername = ref('')
const authAdminPassword = ref('')
const authReason = ref('')
let consumeKey = ''

const rechargeAmount = ref('')
const rechargeGift = ref('0')
const rechargePayMethod = ref<PayMethod>('cash')
const rechargeNote = ref('')
const showRechargeConfirm = ref(false)
const rechargeSubmitting = ref(false)
let rechargeKey = ''

const payOptions = [
  { label: '现金', value: 'cash' },
  { label: '微信', value: 'wechat' },
  { label: '支付宝', value: 'alipay' },
  { label: '银行卡', value: 'bank_card' },
  { label: '其他', value: 'other' },
]

const moneyColumns: DataTableColumns<TransactionPublic> = [
  {
    title: '时间',
    key: 'createdAt',
    width: 104,
    render: (row) => formatShortDateTime(row.createdAt),
  },
  {
    title: '类型',
    key: 'type',
    width: 64,
    render: (row) =>
      h(
        NTag,
        { size: 'tiny', type: transactionTypeTagTypes[row.type] },
        { default: () => transactionTypeLabels[row.type] },
      ),
  },
  {
    title: '金额',
    key: 'amount',
    width: 88,
    render: (row) => h('span', { class: 'money' }, formatCents(row.amountCents)),
  },
  {
    title: '余额后',
    key: 'balanceAfter',
    width: 90,
    render: (row) => h('span', { class: 'money' }, formatCents(row.balanceAfterCents)),
  },
  { title: '操作员', key: 'operator', width: 64, render: (row) => row.operatorName },
]

const cartTotalCents = computed(() =>
  cart.reduce((sum, line) => sum + line.item.priceCents * line.quantity, 0),
)

const manualTotalCents = computed(() => parsePositiveYuanToCents(manualAmount.value) ?? 0)

const statsChartOption = computed<EChartsOption>(() => {
  const points = stats.value?.points ?? []
  return {
    tooltip: {
      trigger: 'axis',
      valueFormatter: (value) => formatCents(Number(value)),
    },
    grid: { left: 16, right: 24, top: 24, bottom: 16, containLabel: true },
    xAxis: {
      type: 'category',
      data: points.map((point) => point.label),
      axisTick: { show: false },
    },
    yAxis: {
      type: 'value',
      axisLabel: { formatter: (value: number) => `¥${Math.round(value / 100)}` },
      splitLine: { lineStyle: { color: '#eef2f7' } },
    },
    series: [
      {
        name: '消费金额',
        type: 'line',
        smooth: true,
        symbolSize: 6,
        data: points.map((point) => point.consumeCents),
        itemStyle: { color: '#2563eb' },
        lineStyle: { width: 3 },
        areaStyle: { color: 'rgba(37, 99, 235, 0.10)' },
      },
    ],
  }
})

const consumeTotalCents = computed(() =>
  consumeMode.value === 'items' ? cartTotalCents.value : manualTotalCents.value,
)

const balanceAfterConsume = computed(() =>
  selected.value ? selected.value.card.balanceCents - consumeTotalCents.value : 0,
)

const insufficient = computed(() => balanceAfterConsume.value < 0)

const canOperate = computed(() => {
  if (!selected.value) return false
  return (
    selected.value.customer.status === 'active' && selected.value.card.status === 'active'
  )
})

const consumeDisabledReason = computed(() => {
  if (!selected.value) return ''
  if (selected.value.customer.status !== 'active') return '客户已停用，不能进行消费。'
  if (selected.value.card.status !== 'active') return '会员卡不可用，不能进行消费。'
  return ''
})

const rechargeCents = computed(() => parsePositiveYuanToCents(rechargeAmount.value) ?? 0)
const giftCents = computed(() => {
  if (!rechargeGift.value.trim()) return 0
  const parsed = parseYuanToCents(rechargeGift.value)
  return parsed !== null && parsed >= 0 ? parsed : -1
})
const rechargeTotalCents = computed(() =>
  rechargeCents.value > 0 && giftCents.value >= 0 ? rechargeCents.value + giftCents.value : 0,
)

async function search() {
  searching.value = true
  try {
    searchResults.value = await searchCustomers(searchText.value.trim(), 20, 0)
    if (!searchResults.value.length) {
      message.info('没有找到客户，请检查姓名或手机号。')
    }
  } catch (error) {
    message.error(error instanceof Error ? error.message : '搜索失败，请重试。')
  } finally {
    searching.value = false
  }
}

async function selectCustomer(customerId: number) {
  loadingCustomer.value = true
  try {
    selected.value = await getCustomer(customerId)
    stats.value = null
    await loadStats()
    consumeMode.value = 'items'
    cart.splice(0, cart.length)
    manualAmount.value = ''
    note.value = ''
    rechargeAmount.value = ''
    rechargeGift.value = '0'
    rechargeNote.value = ''
    searchResults.value = []
  } catch (error) {
    message.error(error instanceof Error ? error.message : '客户加载失败，请重试。')
  } finally {
    loadingCustomer.value = false
  }
}

function clearSelection() {
  selected.value = null
  stats.value = null
  searchResults.value = []
  searchText.value = ''
}

function addItem(item: ServiceItemPublic) {
  if (!canOperate.value) return
  consumeMode.value = 'items'
  const line = cart.find((value) => value.item.id === item.id)
  if (line) {
    line.quantity += 1
  } else {
    cart.push({ item, quantity: 1 })
  }
}

function changeQuantity(itemId: number, delta: number) {
  const index = cart.findIndex((value) => value.item.id === itemId)
  if (index < 0) return
  const line = cart[index]
  const next = line.quantity + delta
  if (next <= 0) {
    cart.splice(index, 1)
  } else {
    line.quantity = next
  }
}

function prepareConsume() {
  if (!selected.value || !canOperate.value) return
  if (consumeTotalCents.value <= 0) {
    message.warning(
      consumeMode.value === 'items' ? '请先选择消费项目。' : '请输入消费金额。',
    )
    return
  }
  needOverdraft.value = insufficient.value
  adminReason.value = ''
  authAdminUsername.value = ''
  authAdminPassword.value = ''
  authReason.value = ''
  consumeKey = crypto.randomUUID()
  showConsumeConfirm.value = true
}

async function submitConsume() {
  if (!selected.value) return
  if (needOverdraft.value) {
    if (authStore.isAdmin && !adminReason.value.trim()) {
      message.warning('管理员授权透支必须填写原因。')
      return
    }
    if (!authStore.isAdmin) {
      if (!authAdminUsername.value.trim() || !authAdminPassword.value) {
        message.warning('余额不足，请输入管理员用户名和密码授权。')
        return
      }
      if (!authReason.value.trim()) {
        message.warning('请填写透支原因。')
        return
      }
    }
  }
  consumeSubmitting.value = true
  try {
    await consume({
      customerId: selected.value.customer.id,
      items:
        consumeMode.value === 'items'
          ? cart.map((line) => ({
              serviceItemId: line.item.id,
              quantity: line.quantity,
            }))
          : [],
      manualAmountCents:
        consumeMode.value === 'manual' ? manualTotalCents.value : null,
      note: note.value.trim() || null,
      reason:
        needOverdraft.value && authStore.isAdmin ? adminReason.value.trim() : null,
      overdraft:
        needOverdraft.value && !authStore.isAdmin
          ? {
              adminUsername: authAdminUsername.value.trim(),
              adminPassword: authAdminPassword.value,
              reason: authReason.value.trim(),
            }
          : null,
      idempotencyKey: consumeKey,
    })
    message.success(`消费成功，扣款 ${formatCents(consumeTotalCents.value)}。`)
    showConsumeConfirm.value = false
    cart.splice(0, cart.length)
    manualAmount.value = ''
    note.value = ''
    await refreshSelected()
  } catch (error) {
    if (error instanceof ApiClientError && error.code === 'INSUFFICIENT_BALANCE') {
      needOverdraft.value = true
    }
    message.error(error instanceof Error ? error.message : '消费失败，请重试。')
  } finally {
    consumeSubmitting.value = false
  }
}

function prepareRecharge() {
  if (!selected.value || !canOperate.value) return
  if (rechargeCents.value <= 0) {
    message.warning('请输入实收金额。')
    return
  }
  if (giftCents.value < 0) {
    message.warning('赠送金额格式不正确。')
    return
  }
  rechargeKey = crypto.randomUUID()
  showRechargeConfirm.value = true
}

async function submitRecharge() {
  if (!selected.value) return
  rechargeSubmitting.value = true
  try {
    await recharge({
      customerId: selected.value.customer.id,
      amountCents: rechargeCents.value,
      giftCents: giftCents.value,
      payMethod: rechargePayMethod.value,
      note: rechargeNote.value.trim() || null,
      idempotencyKey: rechargeKey,
    })
    message.success(
      `充值成功，到账 ${formatCents(rechargeCents.value + giftCents.value)}。`,
    )
    showRechargeConfirm.value = false
    rechargeAmount.value = ''
    rechargeGift.value = '0'
    rechargeNote.value = ''
    await refreshSelected()
  } catch (error) {
    message.error(error instanceof Error ? error.message : '充值失败，请重试。')
  } finally {
    rechargeSubmitting.value = false
  }
}

async function refreshSelected() {
  if (!selected.value) return
  selected.value = await getCustomer(selected.value.customer.id)
  await loadStats()
}

async function loadStats() {
  if (!selected.value) return
  const query: CustomerStatsQuery = {
    customerId: selected.value.customer.id,
    granularity: statsGranularity.value,
    year: statsYear.value,
    month: statsGranularity.value === 'month' ? statsMonth.value : null,
    quarter: statsGranularity.value === 'quarter' ? statsQuarter.value : null,
  }
  statsLoading.value = true
  try {
    stats.value = await getCustomerConsumptionStats(query)
  } catch (error) {
    message.error(error instanceof Error ? error.message : '消费统计加载失败。')
  } finally {
    statsLoading.value = false
  }
}

function handleShortcut(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    showConsumeConfirm.value = false
    showRechargeConfirm.value = false
    return
  }
  if (!event.altKey) return
  if (event.key === '1') {
    consumeMode.value = 'items'
  } else if (event.key === '2') {
    consumeMode.value = 'manual'
  } else if (event.key === '3') {
    consumeMode.value = 'recharge'
  }
}

onMounted(async () => {
  window.addEventListener('keydown', handleShortcut)
  try {
    serviceItems.value = await listServiceItems(false)
  } catch (error) {
    message.error(error instanceof Error ? error.message : '服务项目加载失败。')
  }
  const initialId = Number(route.query.customerId)
  if (initialId) {
    await selectCustomer(initialId)
  } else {
    await search()
  }
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', handleShortcut)
})
</script>

<template>
  <div class="app-page cashier-page">
    <n-card :bordered="false" class="search-card">
      <div class="search-card__row">
        <n-input
          v-model:value="searchText"
          size="large"
          clearable
          placeholder="输入姓名、手机号或手机后四位，按回车搜索"
          class="search-input"
          autofocus
          @keyup.enter="search"
        />
        <n-button type="primary" size="large" :loading="searching" @click="search">
          搜索客户
        </n-button>
        <n-button v-if="selected" size="large" @click="clearSelection">重新选择</n-button>
      </div>
    </n-card>

    <n-grid :cols="24" :x-gap="16">
      <n-grid-item :span="9">
        <n-spin :show="loadingCustomer">
          <n-card v-if="selected" :bordered="false" class="customer-card">
            <div class="customer-card__head">
              <div>
                <h2>{{ selected.customer.name }}</h2>
                <p>{{ selected.customer.phone }} · {{ selected.card.cardNo }}</p>
              </div>
              <n-space vertical align="end" :size="4">
                <n-tag :type="selected.customer.status === 'active' ? 'success' : 'default'">
                  客户：{{ customerStatusLabels[selected.customer.status] }}
                </n-tag>
                <n-tag :type="selected.card.status === 'active' ? 'info' : 'warning'">
                  卡：{{ cardStatusLabels[selected.card.status] }}
                </n-tag>
              </n-space>
            </div>
            <div class="balance-label">当前余额</div>
            <div
              class="balance-value"
              :class="{ 'balance-value--negative': selected.card.balanceCents < 0 }"
            >
              {{ formatCents(selected.card.balanceCents) }}
            </div>
            <div class="balance-meta">
              累计充值 {{ formatCents(selected.card.totalRechargeCents) }}
              · 累计消费 {{ formatCents(selected.card.totalConsumeCents) }}
            </div>
            <n-alert
              v-if="consumeDisabledReason"
              type="warning"
              :bordered="false"
              class="disabled-alert"
            >
              {{ consumeDisabledReason }}
            </n-alert>
            <n-divider title-placement="left">最近流水</n-divider>
            <n-data-table
              v-if="selected.recentTransactions.length"
              :columns="moneyColumns"
              :data="selected.recentTransactions.slice(0, 5)"
              :row-key="(row: TransactionPublic) => row.id"
              size="small"
              :bordered="false"
            />
            <n-empty v-else description="暂无流水" size="small" />
          </n-card>

          <n-card v-else :bordered="false" class="customer-card" title="选择客户">
            <n-list v-if="searchResults.length" hoverable clickable>
              <n-list-item
                v-for="row in searchResults"
                :key="row.customer.id"
                @click="selectCustomer(row.customer.id)"
              >
                <n-thing :title="row.customer.name" :description="row.customer.phone">
                  <template #header-extra>
                    <span class="result-balance">{{ formatCents(row.card.balanceCents) }}</span>
                  </template>
                </n-thing>
              </n-list-item>
            </n-list>
            <n-empty v-else description="输入姓名或手机号搜索客户" />
          </n-card>
        </n-spin>
      </n-grid-item>

      <n-grid-item :span="15">
        <n-card v-if="selected" :bordered="false" class="operation-card">
          <div class="operation-tabs-row">
            <n-radio-group v-model:value="consumeMode" class="operation-tabs">
              <n-radio-button value="items">消费（按项目）</n-radio-button>
              <n-radio-button value="manual">消费（手动金额）</n-radio-button>
              <n-radio-button value="recharge">充值</n-radio-button>
            </n-radio-group>
            <span class="keyboard-hint">Alt+1 / Alt+2 / Alt+3 切换</span>
          </div>

          <template v-if="consumeMode !== 'recharge'">
            <template v-if="consumeMode === 'items'">
              <div class="section-title">选择服务项目</div>
              <div v-if="serviceItems.length" class="item-grid">
                <button
                  v-for="item in serviceItems"
                  :key="item.id"
                  class="item-button"
                  type="button"
                  :disabled="!canOperate"
                  @click="addItem(item)"
                >
                  <span class="item-button__name">{{ item.name }}</span>
                  <span class="item-button__price">{{ formatCents(item.priceCents) }}</span>
                </button>
              </div>
              <n-empty v-else description="还没有启用的服务项目，请联系管理员在“服务项目”中添加。" />
              <div class="section-title">已选项目</div>
              <div v-if="cart.length" class="cart">
                <div v-for="line in cart" :key="line.item.id" class="cart-line">
                  <span class="cart-line__name">{{ line.item.name }}</span>
                  <span class="cart-line__price">{{ formatCents(line.item.priceCents) }}</span>
                  <n-space :size="4" align="center">
                    <n-button size="small" secondary @click="changeQuantity(line.item.id, -1)">
                      −
                    </n-button>
                    <span class="cart-line__qty">{{ line.quantity }}</span>
                    <n-button size="small" secondary @click="changeQuantity(line.item.id, 1)">
                      +
                    </n-button>
                  </n-space>
                  <span class="cart-line__amount">
                    {{ formatCents(line.item.priceCents * line.quantity) }}
                  </span>
                </div>
              </div>
              <n-empty v-else description="点击上方项目加入本次消费" size="small" />
            </template>

            <template v-else>
              <div class="section-title">手动消费金额</div>
              <n-input
                v-model:value="manualAmount"
                size="large"
                placeholder="输入金额，例如 30.00"
                :disabled="!canOperate"
              >
                <template #prefix>¥</template>
              </n-input>
            </template>

            <n-form label-placement="left" label-width="70" class="note-form">
              <n-form-item label="备注">
                <n-input
                  v-model:value="note"
                  placeholder="可选，例如：会员日"
                  :disabled="!canOperate"
                />
              </n-form-item>
            </n-form>

            <div class="summary-bar">
              <div>
                <div class="summary-bar__label">本次消费</div>
                <div class="summary-bar__value">{{ formatCents(consumeTotalCents) }}</div>
                <div class="summary-bar__hint">
                  消费后余额 {{ formatCents(balanceAfterConsume) }}
                  <span v-if="insufficient" class="text-danger">（余额不足）</span>
                </div>
              </div>
              <n-button
                type="primary"
                size="large"
                class="confirm-button"
                :disabled="!canOperate || consumeTotalCents <= 0"
                @click="prepareConsume"
              >
                确认消费
              </n-button>
            </div>
          </template>

          <template v-else>
            <div class="section-title">充值金额</div>
            <n-grid :cols="2" :x-gap="16">
              <n-grid-item>
                <n-form-item label="实收金额（元）" label-placement="top">
                  <n-input v-model:value="rechargeAmount" size="large" placeholder="例如 100.00">
                    <template #prefix>¥</template>
                  </n-input>
                </n-form-item>
              </n-grid-item>
              <n-grid-item>
                <n-form-item label="赠送金额（元）" label-placement="top">
                  <n-input v-model:value="rechargeGift" size="large" placeholder="0.00">
                    <template #prefix>¥</template>
                  </n-input>
                </n-form-item>
              </n-grid-item>
            </n-grid>
            <n-form-item label="支付方式" label-placement="top">
              <n-select v-model:value="rechargePayMethod" :options="payOptions" size="large" />
            </n-form-item>
            <n-form-item label="备注" label-placement="top">
              <n-input v-model:value="rechargeNote" placeholder="可选" />
            </n-form-item>
            <div class="summary-bar">
              <div>
                <div class="summary-bar__label">到账金额</div>
                <div class="summary-bar__value">{{ formatCents(rechargeTotalCents) }}</div>
                <div class="summary-bar__hint">
                  实收 {{ formatCents(rechargeCents) }} + 赠送 {{ formatCents(Math.max(0, giftCents)) }}
                </div>
              </div>
              <n-button
                type="primary"
                size="large"
                class="confirm-button"
                :disabled="!canOperate || rechargeTotalCents <= 0"
                @click="prepareRecharge"
              >
                确认充值
              </n-button>
            </div>
          </template>
        </n-card>

        <n-card v-else :bordered="false" class="operation-card">
          <n-empty description="请先在左侧搜索并选择客户" size="large" />
        </n-card>
      </n-grid-item>
    </n-grid>

    <n-card v-if="selected" :bordered="false" class="statistics-card" title="客户消费统计">
      <div class="statistics-head">
        <div>
          <div class="statistics-title">{{ selected.customer.name }} 的累计消费</div>
          <div class="statistics-subtitle">
            按消费流水统计，退款单列；切换年度 / 月度 / 季度查看消费曲线。
          </div>
        </div>
        <n-space align="center" :size="10" wrap>
          <n-radio-group v-model:value="statsGranularity" size="small" @update:value="loadStats">
            <n-radio-button value="year">年度</n-radio-button>
            <n-radio-button value="month">月度</n-radio-button>
            <n-radio-button value="quarter">季度</n-radio-button>
          </n-radio-group>
          <n-select
            v-model:value="statsYear"
            :options="yearOptions"
            size="small"
            style="width: 100px"
            @update:value="loadStats"
          />
          <n-select
            v-if="statsGranularity === 'month'"
            v-model:value="statsMonth"
            :options="monthOptions"
            size="small"
            style="width: 90px"
            @update:value="loadStats"
          />
          <n-select
            v-if="statsGranularity === 'quarter'"
            v-model:value="statsQuarter"
            :options="quarterOptions"
            size="small"
            style="width: 110px"
            @update:value="loadStats"
          />
        </n-space>
      </div>

      <n-spin :show="statsLoading">
        <div class="statistics-metrics">
          <div>
            <div class="metric-label">消费总额</div>
            <div class="metric-value">{{ formatCents(stats?.totalConsumeCents ?? 0) }}</div>
          </div>
          <div>
            <div class="metric-label">消费笔数</div>
            <div class="metric-value metric-value--small">{{ stats?.transactionCount ?? 0 }} 笔</div>
          </div>
          <div>
            <div class="metric-label">平均每笔</div>
            <div class="metric-value metric-value--small">{{ formatCents(stats?.averageCents ?? 0) }}</div>
          </div>
          <div>
            <div class="metric-label">退款金额</div>
            <div class="metric-value metric-value--small">{{ formatCents(stats?.totalRefundCents ?? 0) }}</div>
          </div>
        </div>
        <e-chart v-if="stats && stats.transactionCount > 0" :option="statsChartOption" :height="280" />
        <n-empty v-else description="该时间段暂无消费记录" />
      </n-spin>
    </n-card>

    <n-modal
      v-model:show="showConsumeConfirm"
      preset="card"
      title="确认消费"
      style="width: 520px"
    >
      <div v-if="selected" class="confirm-summary">
        <p><strong>客户：</strong>{{ selected.customer.name }}（{{ selected.customer.phone }}）</p>
        <p v-if="consumeMode === 'items'">
          <strong>项目：</strong>
          {{ cart.map((line) => `${line.item.name}×${line.quantity}`).join('、') }}
        </p>
        <p><strong>本次扣款：</strong><span class="confirm-amount">{{ formatCents(consumeTotalCents) }}</span></p>
        <p><strong>消费后余额：</strong>{{ formatCents(balanceAfterConsume) }}</p>
      </div>
      <n-alert v-if="insufficient" type="warning" :bordered="false" style="margin: 12px 0">
        余额不足，需要管理员授权透支。本次将产生负余额，授权信息会写入审计日志。
      </n-alert>
      <n-form v-if="insufficient" label-placement="top">
        <template v-if="authStore.isAdmin">
          <n-form-item label="管理员授权原因（必填）">
            <n-input v-model:value="adminReason" type="textarea" :rows="2" placeholder="例如：老客户临时赊账" />
          </n-form-item>
        </template>
        <template v-else>
          <n-form-item label="管理员用户名">
            <n-input v-model:value="authAdminUsername" placeholder="请输入管理员用户名" />
          </n-form-item>
          <n-form-item label="管理员密码">
            <n-input v-model:value="authAdminPassword" type="password" show-password-on="click" />
          </n-form-item>
          <n-form-item label="透支原因（必填）">
            <n-input v-model:value="authReason" type="textarea" :rows="2" placeholder="例如：客户忘带钱" />
          </n-form-item>
        </template>
      </n-form>
      <template #footer>
        <n-space justify="end">
          <n-button @click="showConsumeConfirm = false">再检查一下</n-button>
          <n-button type="primary" :loading="consumeSubmitting" @click="submitConsume">
            确认扣款
          </n-button>
        </n-space>
      </template>
    </n-modal>

    <n-modal
      v-model:show="showRechargeConfirm"
      preset="card"
      title="确认充值"
      style="width: 460px"
    >
      <div v-if="selected" class="confirm-summary">
        <p><strong>客户：</strong>{{ selected.customer.name }}（{{ selected.customer.phone }}）</p>
        <p><strong>实收：</strong>{{ formatCents(rechargeCents) }}</p>
        <p><strong>赠送：</strong>{{ formatCents(Math.max(0, giftCents)) }}</p>
        <p><strong>到账金额：</strong><span class="confirm-amount">{{ formatCents(rechargeTotalCents) }}</span></p>
        <p><strong>充值后余额：</strong>{{ formatCents(selected.card.balanceCents + rechargeTotalCents) }}</p>
      </div>
      <template #footer>
        <n-space justify="end">
          <n-button @click="showRechargeConfirm = false">再检查一下</n-button>
          <n-button type="primary" :loading="rechargeSubmitting" @click="submitRecharge">
            确认充值
          </n-button>
        </n-space>
      </template>
    </n-modal>
  </div>
</template>

<style scoped>
.cashier-page {
  padding-bottom: 40px;
}

.search-card,
.customer-card,
.operation-card {
  border-radius: 12px;
}

.search-card {
  margin-bottom: 16px;
}

.search-card__row {
  display: flex;
  gap: 12px;
  align-items: center;
}

.search-input {
  flex: 1;
}

.search-input :deep(input) {
  font-size: 20px;
  height: 44px;
}

.customer-card {
  min-height: 380px;
}

.customer-card__head {
  display: flex;
  justify-content: space-between;
  gap: 12px;
}

.customer-card__head h2 {
  margin: 0;
  font-size: 26px;
}

.customer-card__head p {
  margin: 6px 0 0;
  color: #6b7280;
}

.balance-label {
  margin-top: 20px;
  color: #6b7280;
  font-size: 13px;
}

.balance-value {
  margin-top: 4px;
  font-size: 44px;
  line-height: 1.15;
  font-weight: 700;
  color: #111827;
  font-variant-numeric: tabular-nums;
}

.balance-value--negative {
  color: #dc2626;
}

.balance-meta {
  margin-top: 8px;
  color: #6b7280;
  font-size: 13px;
}

.disabled-alert {
  margin-top: 12px;
}

.result-balance {
  font-weight: 600;
  color: #111827;
  font-variant-numeric: tabular-nums;
}

.operation-tabs-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 18px;
}

.operation-tabs {
  margin-bottom: 0;
}

.keyboard-hint {
  color: #9ca3af;
  font-size: 12px;
  white-space: nowrap;
}

.section-title {
  margin: 14px 0 10px;
  font-weight: 600;
  color: #374151;
}

.item-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 10px;
}

.item-button {
  border: 1px solid #dbe3ef;
  background: #f8fafc;
  border-radius: 10px;
  padding: 14px 12px;
  text-align: left;
  cursor: pointer;
  transition: border-color 0.15s, background 0.15s;
}

.item-button:hover:not(:disabled) {
  border-color: #2563eb;
  background: #eff6ff;
}

.item-button:disabled {
  cursor: not-allowed;
  opacity: 0.5;
}

.item-button__name {
  display: block;
  font-size: 16px;
  font-weight: 600;
  color: #111827;
}

.item-button__price {
  display: block;
  margin-top: 6px;
  color: #2563eb;
  font-weight: 600;
}

.cart {
  border: 1px solid #e5e7eb;
  border-radius: 10px;
  overflow: hidden;
}

.cart-line {
  display: grid;
  grid-template-columns: 1fr 90px auto 100px;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border-bottom: 1px solid #f1f5f9;
}

.cart-line:last-child {
  border-bottom: none;
}

.cart-line__name {
  font-weight: 600;
}

.cart-line__price,
.cart-line__qty {
  color: #6b7280;
}

.cart-line__amount {
  text-align: right;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}

.note-form {
  margin-top: 16px;
}

.summary-bar {
  margin-top: 18px;
  padding: 16px 18px;
  border-radius: 12px;
  background: #f8fafc;
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 16px;
}

.summary-bar__label {
  color: #6b7280;
  font-size: 13px;
}

.summary-bar__value {
  font-size: 32px;
  font-weight: 700;
  color: #111827;
  font-variant-numeric: tabular-nums;
}

.summary-bar__hint {
  color: #6b7280;
  font-size: 13px;
}

.confirm-button {
  min-width: 160px;
  height: 52px;
  font-size: 18px;
}

.confirm-summary p {
  margin: 6px 0;
  font-size: 15px;
}

.confirm-amount {
  font-size: 22px;
  font-weight: 700;
  color: #2563eb;
}

.text-danger {
  color: #dc2626;
}

.money {
  font-variant-numeric: tabular-nums;
}

.statistics-card {
  margin-top: 16px;
  border-radius: 12px;
}

.statistics-head {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: 16px;
  flex-wrap: wrap;
}

.statistics-title {
  font-size: 18px;
  font-weight: 600;
  color: #111827;
}

.statistics-subtitle {
  margin-top: 4px;
  color: #9ca3af;
  font-size: 12px;
}

.statistics-metrics {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 12px;
  margin: 16px 0 8px;
}

.statistics-metrics > div {
  background: #f8fafc;
  border-radius: 10px;
  padding: 12px 14px;
}

.metric-label {
  color: #6b7280;
  font-size: 12px;
}

.metric-value {
  margin-top: 6px;
  font-size: 24px;
  font-weight: 700;
  color: #111827;
  font-variant-numeric: tabular-nums;
}

.metric-value--small {
  font-size: 19px;
}
</style>
