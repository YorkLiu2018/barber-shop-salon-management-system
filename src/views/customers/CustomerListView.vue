<script setup lang="ts">
import { computed, h, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import {
  NButton,
  NCard,
  NDataTable,
  NInput,
  NSpace,
  NTag,
  useDialog,
  useMessage,
} from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import CustomerFormModal from '@/components/customer/CustomerFormModal.vue'
import { searchCustomers, setCustomerStatus } from '@/api/customers'
import { useAuthStore } from '@/stores/auth'
import type { CustomerSummary } from '@/types/models'
import { formatDateTime } from '@/utils/labels'
import { formatCents } from '@/utils/money'

const router = useRouter()
const authStore = useAuthStore()
const message = useMessage()
const dialog = useDialog()

const query = ref('')
const rows = ref<CustomerSummary[]>([])
const loading = ref(false)
const showForm = ref(false)
const editing = ref<CustomerSummary['customer'] | null>(null)
const page = ref(1)
const pageSize = ref(10)

const pagedRows = computed(() =>
  rows.value.slice((page.value - 1) * pageSize.value, page.value * pageSize.value),
)

const columns: DataTableColumns<CustomerSummary> = [
  {
    title: '客户',
    key: 'name',
    render: (row) =>
      h('div', { class: 'customer-name' }, [
        h('span', { class: 'customer-name__text' }, row.customer.name),
        row.customer.status === 'disabled'
          ? h(NTag, { size: 'small', type: 'default', round: true }, { default: () => '停用' })
          : null,
      ]),
  },
  { title: '手机号', key: 'phone', width: 140, render: (row) => row.customer.phone },
  {
    title: '卡号',
    key: 'cardNo',
    width: 110,
    render: (row) => h('span', { class: 'mono' }, row.card.cardNo),
  },
  {
    title: '余额',
    key: 'balance',
    width: 130,
    render: (row) =>
      h(
        'span',
        { class: row.card.balanceCents < 0 ? 'money money--negative' : 'money' },
        formatCents(row.card.balanceCents),
      ),
  },
  {
    title: '累计充值 / 消费',
    key: 'totals',
    width: 180,
    render: (row) =>
      `${formatCents(row.card.totalRechargeCents)} / ${formatCents(row.card.totalConsumeCents)}`,
  },
  {
    title: '创建时间',
    key: 'createdAt',
    width: 170,
    render: (row) => formatDateTime(row.customer.createdAt),
  },
  {
    title: '操作',
    key: 'actions',
    width: 210,
    render: (row) =>
      h(NSpace, { size: 4 }, {
        default: () => [
          h(NButton, {
            size: 'small',
            quaternary: true,
            type: 'primary',
            onClick: () => router.push(`/customers/${row.customer.id}`),
          }, { default: () => '详情' }),
          h(NButton, {
            size: 'small',
            quaternary: true,
            onClick: () => openEdit(row),
          }, { default: () => '编辑' }),
          authStore.isAdmin
            ? h(NButton, {
                size: 'small',
                quaternary: true,
                type: row.customer.status === 'active' ? 'warning' : 'success',
                onClick: () => toggleStatus(row),
              }, { default: () => (row.customer.status === 'active' ? '停用' : '启用') })
            : null,
        ],
      }),
  },
]

async function load() {
  loading.value = true
  try {
    rows.value = await searchCustomers(query.value.trim(), 50, 0)
    page.value = 1
  } catch (error) {
    message.error(error instanceof Error ? error.message : '客户加载失败，请重试。')
  } finally {
    loading.value = false
  }
}

function openCreate() {
  editing.value = null
  showForm.value = true
}

function openEdit(row: CustomerSummary) {
  editing.value = row.customer
  showForm.value = true
}

function toggleStatus(row: CustomerSummary) {
  const next = row.customer.status === 'active' ? 'disabled' : 'active'
  const action = next === 'disabled' ? '停用' : '启用'
  dialog.warning({
    title: `${action}客户`,
    content: `确定要${action}客户「${row.customer.name}」吗？${
      next === 'disabled' ? '停用后不能发生充值、消费等资金操作，数据不会删除。' : ''
    }`,
    positiveText: action,
    negativeText: '取消',
    onPositiveClick: async () => {
      try {
        await setCustomerStatus(row.customer.id, next)
        message.success(`客户已${action}。`)
        await load()
      } catch (error) {
        message.error(error instanceof Error ? error.message : '操作失败，请重试。')
      }
    },
  })
}

onMounted(load)
</script>

<template>
  <div class="app-page">
    <n-card :bordered="false" class="page-card">
      <div class="page-head">
        <div>
          <h2 class="page-title">客户管理</h2>
          <p class="page-subtitle">手机号唯一，开客户时自动创建会员卡。</p>
        </div>
        <n-button type="primary" size="large" @click="openCreate">新增客户</n-button>
      </div>

      <n-space class="search-row" align="center">
        <n-input
          v-model:value="query"
          size="large"
          clearable
          placeholder="输入姓名或手机号搜索，回车查询"
          style="max-width: 420px"
          @keyup.enter="load"
        />
        <n-button size="large" type="primary" secondary :loading="loading" @click="load">
          搜索
        </n-button>
        <span class="search-hint">共 {{ rows.length }} 位客户（最多显示 50 位）</span>
      </n-space>

      <n-data-table
        :columns="columns"
        :data="pagedRows"
        :loading="loading"
        :row-key="(row: CustomerSummary) => row.customer.id"
        :pagination="{
          page,
          pageSize,
          itemCount: rows.length,
          showSizePicker: true,
          pageSizes: [10, 20, 50],
          onChange: (value: number) => (page = value),
          onUpdatePageSize: (value: number) => {
            pageSize = value
            page = 1
          },
        }"
        remote
      />
    </n-card>

    <CustomerFormModal v-model:show="showForm" :customer="editing" @saved="load" />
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
  color: #111827;
}

.page-subtitle {
  margin: 6px 0 0;
  color: #6b7280;
}

.search-row {
  margin: 18px 0 12px;
}

.search-hint {
  color: #9ca3af;
  font-size: 13px;
}

:deep(.customer-name) {
  display: flex;
  align-items: center;
  gap: 8px;
}

:deep(.customer-name__text) {
  font-weight: 600;
}

:deep(.mono) {
  font-family: Consolas, "Courier New", monospace;
}

:deep(.money) {
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}

:deep(.money--negative) {
  color: #dc2626;
}
</style>
