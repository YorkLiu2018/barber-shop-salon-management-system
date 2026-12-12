<script setup lang="ts">
import { h, onMounted, reactive, ref } from 'vue'
import {
  NButton,
  NCard,
  NDataTable,
  NDatePicker,
  NInput,
  NModal,
  NSelect,
  NSpace,
  NTag,
  useMessage,
} from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import { listAuditLogs } from '@/api/system'
import type { AuditFilter, AuditLogPublic } from '@/types/models'
import { auditActionLabel, formatDateTime } from '@/utils/labels'

const message = useMessage()
const rows = ref<AuditLogPublic[]>([])
const loading = ref(false)
const page = ref(1)
const pageSize = ref(20)
const total = ref(0)
const detail = ref<AuditLogPublic | null>(null)
const showDetail = ref(false)

const filters = reactive({
  action: '',
  result: null as string | null,
  range: null as [number, number] | null,
})

const resultOptions = [
  { label: '成功', value: 'success' },
  { label: '失败', value: 'failure' },
]

const columns: DataTableColumns<AuditLogPublic> = [
  { title: '时间', key: 'createdAt', width: 165, render: (row) => formatDateTime(row.createdAt) },
  { title: '操作员', key: 'operator', width: 110, render: (row) => row.operatorName || '系统' },
  { title: '动作', key: 'action', render: (row) => auditActionLabel(row.action) },
  {
    title: '对象',
    key: 'target',
    width: 140,
    render: (row) =>
      row.targetType ? `${row.targetType}${row.targetId ? ` #${row.targetId}` : ''}` : '—',
  },
  {
    title: '结果',
    key: 'result',
    width: 90,
    render: (row) =>
      h(
        NTag,
        { size: 'small', type: row.result === 'success' ? 'success' : 'error' },
        { default: () => (row.result === 'success' ? '成功' : '失败') },
      ),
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
        onClick: () => {
          detail.value = row
          showDetail.value = true
        },
      }, { default: () => '详情' }),
  },
]

function buildFilter(): AuditFilter {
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
    action: filters.action.trim() || null,
    result: filters.result,
    operatorId: null,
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
    const result = await listAuditLogs(buildFilter())
    rows.value = result.items
    total.value = result.total
  } catch (error) {
    message.error(error instanceof Error ? error.message : '审计日志加载失败。')
  } finally {
    loading.value = false
  }
}

function prettyDetail(value: unknown): string {
  if (value === null || value === undefined) return '无详情'
  try {
    return JSON.stringify(value, null, 2)
  } catch {
    return String(value)
  }
}

onMounted(load)
</script>

<template>
  <div class="app-page">
    <n-card :bordered="false" class="page-card">
      <div class="page-head">
        <div>
          <h2 class="page-title">审计日志</h2>
          <p class="page-subtitle">
            登录、充值、消费、退款、调账、员工管理、备份恢复等关键操作都会记录，不能删除。
          </p>
        </div>
      </div>

      <div class="filters">
        <n-input
          v-model:value="filters.action"
          clearable
          placeholder="动作代码，例如 recharge"
          style="width: 220px"
          @keyup.enter="load(true)"
        />
        <n-select
          v-model:value="filters.result"
          :options="resultOptions"
          clearable
          placeholder="结果"
          style="width: 120px"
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
        <n-button @click="load(true)">查询</n-button>
      </div>

      <n-data-table
        :columns="columns"
        :data="rows"
        :loading="loading"
        :row-key="(row: AuditLogPublic) => row.id"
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
      />
    </n-card>

    <n-modal v-model:show="showDetail" preset="card" title="审计详情" style="width: 680px">
      <template v-if="detail">
        <n-space vertical :size="6">
          <div><strong>动作：</strong>{{ auditActionLabel(detail.action) }}（{{ detail.action }}）</div>
          <div><strong>操作员：</strong>{{ detail.operatorName || '系统' }}</div>
          <div><strong>时间：</strong>{{ formatDateTime(detail.createdAt) }}</div>
          <div>
            <strong>对象：</strong>{{ detail.targetType || '—' }}
            {{ detail.targetId ? `#${detail.targetId}` : '' }}
          </div>
          <div>
            <strong>结果：</strong>
            <n-tag size="small" :type="detail.result === 'success' ? 'success' : 'error'">
              {{ detail.result === 'success' ? '成功' : '失败' }}
            </n-tag>
          </div>
        </n-space>
        <pre class="detail-json">{{ prettyDetail(detail.detail) }}</pre>
      </template>
    </n-modal>
  </div>
</template>

<style scoped>
.page-card {
  border-radius: 12px;
}

.page-head {
  display: flex;
  justify-content: space-between;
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

.detail-json {
  margin: 16px 0 0;
  padding: 14px;
  max-height: 420px;
  overflow: auto;
  background: #0f172a;
  color: #e2e8f0;
  border-radius: 10px;
  font-size: 12px;
  line-height: 1.6;
}
</style>
