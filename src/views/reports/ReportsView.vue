<script setup lang="ts">
import { computed, h, onMounted, ref } from 'vue'
import {
  NButton,
  NCard,
  NDataTable,
  NEmpty,
  NGrid,
  NGridItem,
  NSpace,
  NSpin,
  useMessage,
} from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import type { EChartsOption } from 'echarts'
import EChart from '@/components/common/EChart.vue'
import { getReportOverview } from '@/api/system'
import type {
  BalanceRankingItem,
  ReportOverview,
  ServiceSalesItem,
  StaffOpsItem,
  TrendPoint,
} from '@/types/models'
import { formatCents } from '@/utils/money'

const message = useMessage()
const overview = ref<ReportOverview | null>(null)
const loading = ref(false)
const days = ref(7)

const chartOption = computed<EChartsOption>(() => {
  const trend = overview.value?.trend ?? []
  return {
    tooltip: {
      trigger: 'axis',
      valueFormatter: (value) => formatCents(Number(value)),
    },
    legend: { data: ['充值', '消费', '退款'], top: 0 },
    grid: { left: 16, right: 24, top: 44, bottom: 16, containLabel: true },
    xAxis: {
      type: 'category',
      data: trend.map((point: TrendPoint) => point.date.slice(5)),
      axisTick: { show: false },
    },
    yAxis: {
      type: 'value',
      axisLabel: {
        formatter: (value: number) => `¥${Math.round(value / 100)}`,
      },
      splitLine: { lineStyle: { color: '#eef2f7' } },
    },
    series: [
      {
        name: '充值',
        type: 'bar',
        data: trend.map((point) => point.rechargeCents),
        itemStyle: { color: '#2563eb', borderRadius: [4, 4, 0, 0] },
        barMaxWidth: 24,
      },
      {
        name: '消费',
        type: 'bar',
        data: trend.map((point) => point.consumeCents),
        itemStyle: { color: '#10b981', borderRadius: [4, 4, 0, 0] },
        barMaxWidth: 24,
      },
      {
        name: '退款',
        type: 'line',
        data: trend.map((point) => point.refundCents),
        smooth: true,
        itemStyle: { color: '#f59e0b' },
        lineStyle: { width: 2 },
      },
    ],
  }
})

const balanceColumns: DataTableColumns<BalanceRankingItem> = [
  { title: '客户', key: 'name', render: (row) => `${row.name}（${row.phone}）` },
  { title: '卡号', key: 'cardNo', width: 110 },
  {
    title: '余额',
    key: 'balance',
    width: 130,
    render: (row) => h('strong', null, formatCents(row.balanceCents)),
  },
]

const staffColumns: DataTableColumns<StaffOpsItem> = [
  { title: '员工', key: 'name' },
  { title: '充值笔数', key: 'rechargeCount', width: 100 },
  { title: '充值时', key: 'rechargeCents', width: 120, render: (row) => formatCents(row.rechargeCents) },
  { title: '消费笔数', key: 'consumeCount', width: 100 },
  { title: '消费时', key: 'consumeCents', width: 120, render: (row) => formatCents(row.consumeCents) },
  { title: '退款笔数', key: 'refundCount', width: 100 },
  { title: '调账笔数', key: 'adjustCount', width: 100 },
]

const salesColumns: DataTableColumns<ServiceSalesItem> = [
  { title: '项目', key: 'itemName' },
  { title: '数量', key: 'quantity', width: 100 },
  { title: '金额', key: 'amountCents', width: 140, render: (row) => formatCents(row.amountCents) },
]

async function load() {
  loading.value = true
  try {
    overview.value = await getReportOverview(days.value)
  } catch (error) {
    message.error(error instanceof Error ? error.message : '报表加载失败。')
  } finally {
    loading.value = false
  }
}

function switchDays(value: number) {
  days.value = value
  void load()
}

onMounted(load)
</script>

<template>
  <div class="app-page">
    <n-spin :show="loading">
      <div v-if="overview">
        <n-card :bordered="false" class="page-card">
          <div class="page-head">
            <div>
              <h2 class="page-title">经营报表</h2>
              <p class="page-subtitle">按本机本地时区统计，金额为已完成流水。</p>
            </div>
            <n-space>
              <n-button :type="days === 7 ? 'primary' : 'default'" @click="switchDays(7)">
                近 7 天
              </n-button>
              <n-button :type="days === 30 ? 'primary' : 'default'" @click="switchDays(30)">
                近 30 天
              </n-button>
            </n-space>
          </div>

          <h3 class="section-title">今日</h3>
          <n-grid :cols="4" :x-gap="14">
            <n-grid-item>
              <div class="metric metric--blue">
                <div class="metric__label">充值实收</div>
                <div class="metric__value">{{ formatCents(overview.today.rechargeCents) }}</div>
                <div class="metric__hint">赠送 {{ formatCents(overview.today.giftCents) }}</div>
              </div>
            </n-grid-item>
            <n-grid-item>
              <div class="metric metric--green">
                <div class="metric__label">消费</div>
                <div class="metric__value">{{ formatCents(overview.today.consumeCents) }}</div>
                <div class="metric__hint">{{ overview.today.transactionCount }} 笔流水</div>
              </div>
            </n-grid-item>
            <n-grid-item>
              <div class="metric metric--orange">
                <div class="metric__label">退款</div>
                <div class="metric__value">{{ formatCents(overview.today.refundCents) }}</div>
                <div class="metric__hint">调账 +{{ formatCents(overview.today.adjustPositiveCents) }}</div>
              </div>
            </n-grid-item>
            <n-grid-item>
              <div class="metric metric--purple">
                <div class="metric__label">新增客户</div>
                <div class="metric__value">{{ overview.today.newCustomers }}</div>
                <div class="metric__hint">本月 {{ overview.month.newCustomers }} 位</div>
              </div>
            </n-grid-item>
          </n-grid>

          <h3 class="section-title">本月</h3>
          <n-grid :cols="4" :x-gap="14">
            <n-grid-item>
              <div class="metric">
                <div class="metric__label">充值实收</div>
                <div class="metric__value metric__value--small">
                  {{ formatCents(overview.month.rechargeCents) }}
                </div>
                <div class="metric__hint">赠送 {{ formatCents(overview.month.giftCents) }}</div>
              </div>
            </n-grid-item>
            <n-grid-item>
              <div class="metric">
                <div class="metric__label">消费</div>
                <div class="metric__value metric__value--small">
                  {{ formatCents(overview.month.consumeCents) }}
                </div>
                <div class="metric__hint">{{ overview.month.transactionCount }} 笔流水</div>
              </div>
            </n-grid-item>
            <n-grid-item>
              <div class="metric">
                <div class="metric__label">退款</div>
                <div class="metric__value metric__value--small">
                  {{ formatCents(overview.month.refundCents) }}
                </div>
                <div class="metric__hint">调账 -{{ formatCents(overview.month.adjustNegativeCents) }}</div>
              </div>
            </n-grid-item>
            <n-grid-item>
              <div class="metric">
                <div class="metric__label">交易笔数</div>
                <div class="metric__value metric__value--small">
                  {{ overview.month.transactionCount }}
                </div>
                <div class="metric__hint">含充值、消费、退款、调账</div>
              </div>
            </n-grid-item>
          </n-grid>
        </n-card>

        <n-card :bordered="false" class="page-card" title="营收趋势">
          <e-chart :option="chartOption" :height="340" />
        </n-card>

        <n-grid :cols="2" :x-gap="16" class="lower-grid">
          <n-grid-item>
            <n-card :bordered="false" class="page-card" title="客户余额排行（前 20）">
              <n-data-table
                v-if="overview.balanceRanking.length"
                :columns="balanceColumns"
                :data="overview.balanceRanking"
                :row-key="(row: BalanceRankingItem) => row.customerId"
                size="small"
              />
              <n-empty v-else description="暂无客户" />
            </n-card>
          </n-grid-item>
          <n-grid-item>
            <n-card :bordered="false" class="page-card" title="本月员工操作">
              <n-data-table
                v-if="overview.staffOps.length"
                :columns="staffColumns"
                :data="overview.staffOps"
                :row-key="(row: StaffOpsItem) => row.operatorId"
                size="small"
              />
              <n-empty v-else description="本月暂无操作" />
            </n-card>
          </n-grid-item>
        </n-grid>

        <n-card :bordered="false" class="page-card" title="本月项目销量">
          <n-data-table
            v-if="overview.serviceSales.length"
            :columns="salesColumns"
            :data="overview.serviceSales"
            :row-key="(row: ServiceSalesItem) => row.itemName"
            size="small"
          />
          <n-empty v-else description="本月暂无项目消费" />
        </n-card>
      </div>
    </n-spin>
  </div>
</template>

<style scoped>
.page-card {
  border-radius: 12px;
  margin-bottom: 16px;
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

.section-title {
  margin: 22px 0 10px;
  font-size: 15px;
  color: #374151;
}

.metric {
  border-radius: 12px;
  background: #f8fafc;
  padding: 16px;
  border-left: 4px solid #cbd5e1;
}

.metric--blue {
  border-left-color: #2563eb;
}

.metric--green {
  border-left-color: #10b981;
}

.metric--orange {
  border-left-color: #f59e0b;
}

.metric--purple {
  border-left-color: #8b5cf6;
}

.metric__label {
  color: #6b7280;
  font-size: 13px;
}

.metric__value {
  margin-top: 6px;
  font-size: 26px;
  font-weight: 700;
  color: #111827;
  font-variant-numeric: tabular-nums;
}

.metric__value--small {
  font-size: 22px;
}

.metric__hint {
  margin-top: 4px;
  font-size: 12px;
  color: #9ca3af;
}

.lower-grid {
  margin-bottom: 0;
}
</style>
