<script setup lang="ts">
import { h, onMounted, reactive, ref } from 'vue'
import {
  NButton,
  NCard,
  NDataTable,
  NForm,
  NFormItem,
  NInput,
  NInputNumber,
  NModal,
  NSpace,
  NTag,
  useDialog,
  useMessage,
} from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import {
  createServiceItem,
  listServiceItems,
  setServiceItemStatus,
  updateServiceItem,
} from '@/api/serviceItems'
import type { ServiceItemPublic } from '@/types/models'
import { formatCents, formatCentsPlain, parseYuanToCents } from '@/utils/money'

const message = useMessage()
const dialog = useDialog()

const rows = ref<ServiceItemPublic[]>([])
const loading = ref(false)
const showForm = ref(false)
const editing = ref<ServiceItemPublic | null>(null)
const saving = ref(false)
const form = reactive({ name: '', price: '', sortOrder: 0 })

const columns: DataTableColumns<ServiceItemPublic> = [
  { title: '项目名称', key: 'name' },
  {
    title: '单价',
    key: 'price',
    width: 140,
    render: (row) => h('strong', null, formatCents(row.priceCents)),
  },
  { title: '排序', key: 'sortOrder', width: 90 },
  {
    title: '状态',
    key: 'status',
    width: 100,
    render: (row) =>
      h(
        NTag,
        { size: 'small', type: row.status === 'active' ? 'success' : 'default' },
        { default: () => (row.status === 'active' ? '启用' : '停用') },
      ),
  },
  {
    title: '操作',
    key: 'actions',
    width: 190,
    render: (row) =>
      h(NSpace, { size: 4 }, {
        default: () => [
          h(NButton, {
            size: 'small',
            quaternary: true,
            onClick: () => openEdit(row),
          }, { default: () => '编辑' }),
          h(NButton, {
            size: 'small',
            quaternary: true,
            type: row.status === 'active' ? 'warning' : 'success',
            onClick: () => toggleStatus(row),
          }, { default: () => (row.status === 'active' ? '停用' : '启用') }),
        ],
      }),
  },
]

async function load() {
  loading.value = true
  try {
    rows.value = await listServiceItems(true)
  } catch (error) {
    message.error(error instanceof Error ? error.message : '服务项目加载失败。')
  } finally {
    loading.value = false
  }
}

function openCreate() {
  editing.value = null
  form.name = ''
  form.price = ''
  form.sortOrder = 0
  showForm.value = true
}

function openEdit(row: ServiceItemPublic) {
  editing.value = row
  form.name = row.name
  form.price = formatCentsPlain(row.priceCents)
  form.sortOrder = row.sortOrder
  showForm.value = true
}

async function save() {
  if (!form.name.trim()) {
    message.warning('请输入项目名称。')
    return
  }
  const priceCents = parseYuanToCents(form.price)
  if (priceCents === null || priceCents < 0) {
    message.warning('请输入正确的单价，最多两位小数。')
    return
  }
  saving.value = true
  try {
    const input = {
      name: form.name.trim(),
      priceCents,
      sortOrder: form.sortOrder ?? 0,
    }
    if (editing.value) {
      await updateServiceItem(editing.value.id, input)
      message.success('服务项目已更新。已有消费记录的价格快照不会改变。')
    } else {
      await createServiceItem(input)
      message.success('服务项目已创建。')
    }
    showForm.value = false
    await load()
  } catch (error) {
    message.error(error instanceof Error ? error.message : '保存失败，请重试。')
  } finally {
    saving.value = false
  }
}

function toggleStatus(row: ServiceItemPublic) {
  const next = row.status === 'active' ? 'inactive' : 'active'
  const action = next === 'active' ? '启用' : '停用'
  dialog.warning({
    title: `${action}服务项目`,
    content:
      next === 'inactive'
        ? `停用「${row.name}」后收银台不再显示该项目，历史消费记录不受影响。`
        : `确定要启用「${row.name}」吗？`,
    positiveText: action,
    negativeText: '取消',
    onPositiveClick: async () => {
      try {
        await setServiceItemStatus(row.id, next)
        message.success(`服务项目已${action}。`)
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
    <n-card :bordered="false" class="page-card">
      <div class="page-head">
        <div>
          <h2 class="page-title">服务项目</h2>
          <p class="page-subtitle">收银台按排序显示启用的项目；修改价格不会影响历史消费明细。</p>
        </div>
        <n-button type="primary" size="large" @click="openCreate">新增项目</n-button>
      </div>

      <n-data-table
        :columns="columns"
        :data="rows"
        :loading="loading"
        :row-key="(row: ServiceItemPublic) => row.id"
        size="small"
      />
    </n-card>

    <n-modal
      v-model:show="showForm"
      preset="card"
      :title="editing ? '编辑服务项目' : '新增服务项目'"
      style="width: 460px"
    >
      <n-form label-placement="top">
        <n-form-item label="项目名称">
          <n-input v-model:value="form.name" placeholder="例如：剪发" autofocus />
        </n-form-item>
        <n-form-item label="单价（元）">
          <n-input v-model:value="form.price" placeholder="例如：30.00">
            <template #prefix>¥</template>
          </n-input>
        </n-form-item>
        <n-form-item label="排序（数字越小越靠前）">
          <n-input-number v-model:value="form.sortOrder" :min="0" :max="9999" style="width: 100%" />
        </n-form-item>
      </n-form>
      <template #footer>
        <n-space justify="end">
          <n-button @click="showForm = false">取消</n-button>
          <n-button type="primary" :loading="saving" @click="save">保存</n-button>
        </n-space>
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
  align-items: flex-start;
  gap: 16px;
  margin-bottom: 16px;
}

.page-title {
  margin: 0;
  font-size: 22px;
}

.page-subtitle {
  margin: 6px 0 0;
  color: #6b7280;
}
</style>
