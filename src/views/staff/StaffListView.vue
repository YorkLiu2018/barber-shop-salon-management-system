<script setup lang="ts">
import { h, onMounted, reactive, ref } from 'vue'
import {
  NButton,
  NCard,
  NDataTable,
  NForm,
  NFormItem,
  NInput,
  NModal,
  NSelect,
  NSpace,
  NTag,
  useDialog,
  useMessage,
} from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import {
  createStaff,
  listStaff,
  resetStaffPassword,
  setStaffStatus,
  updateStaff,
} from '@/api/staff'
import type { StaffPublic, StaffRole } from '@/types/models'
import { formatDateTime, staffRoleLabels, staffStatusLabels } from '@/utils/labels'

const message = useMessage()
const dialog = useDialog()

const rows = ref<StaffPublic[]>([])
const loading = ref(false)
const showForm = ref(false)
const formMode = ref<'create' | 'edit'>('create')
const editing = ref<StaffPublic | null>(null)
const saving = ref(false)
const showReset = ref(false)
const resetTarget = ref<StaffPublic | null>(null)
const newPassword = ref('')

const form = reactive({
  name: '',
  phone: '',
  username: '',
  password: '',
  role: 'staff' as StaffRole,
})

const roleOptions = [
  { label: '管理员', value: 'admin' },
  { label: '店员', value: 'staff' },
]

const columns: DataTableColumns<StaffPublic> = [
  { title: '姓名', key: 'name' },
  { title: '用户名', key: 'username', width: 130 },
  { title: '手机号', key: 'phone', width: 140, render: (row) => row.phone || '—' },
  {
    title: '角色',
    key: 'role',
    width: 100,
    render: (row) =>
      h(
        NTag,
        { size: 'small', type: row.role === 'admin' ? 'info' : 'default' },
        { default: () => staffRoleLabels[row.role] },
      ),
  },
  {
    title: '状态',
    key: 'status',
    width: 90,
    render: (row) =>
      h(
        NTag,
        { size: 'small', type: row.status === 'active' ? 'success' : 'default' },
        { default: () => staffStatusLabels[row.status] },
      ),
  },
  { title: '创建时间', key: 'createdAt', width: 170, render: (row) => formatDateTime(row.createdAt) },
  {
    title: '操作',
    key: 'actions',
    width: 260,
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
            onClick: () => openReset(row),
          }, { default: () => '重置密码' }),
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
    rows.value = await listStaff()
  } catch (error) {
    message.error(error instanceof Error ? error.message : '员工列表加载失败。')
  } finally {
    loading.value = false
  }
}

function openCreate() {
  formMode.value = 'create'
  editing.value = null
  form.name = ''
  form.phone = ''
  form.username = ''
  form.password = ''
  form.role = 'staff'
  showForm.value = true
}

function openEdit(row: StaffPublic) {
  formMode.value = 'edit'
  editing.value = row
  form.name = row.name
  form.phone = row.phone ?? ''
  form.username = row.username
  form.password = ''
  form.role = row.role
  showForm.value = true
}

async function save() {
  if (!form.name.trim()) {
    message.warning('请输入员工姓名。')
    return
  }
  if (formMode.value === 'create' && !form.username.trim()) {
    message.warning('请输入登录用户名。')
    return
  }
  if (formMode.value === 'create' && form.password.length < 8) {
    message.warning('密码至少 8 位。')
    return
  }
  saving.value = true
  try {
    if (formMode.value === 'create') {
      await createStaff({
        name: form.name.trim(),
        phone: form.phone.trim() || null,
        username: form.username.trim(),
        password: form.password,
        role: form.role,
      })
      message.success('员工已创建。')
    } else if (editing.value) {
      await updateStaff(editing.value.id, {
        name: form.name.trim(),
        phone: form.phone.trim() || null,
        role: form.role,
      })
      message.success('员工资料已更新。')
    }
    showForm.value = false
    await load()
  } catch (error) {
    message.error(error instanceof Error ? error.message : '保存失败，请重试。')
  } finally {
    saving.value = false
  }
}

function openReset(row: StaffPublic) {
  resetTarget.value = row
  newPassword.value = ''
  showReset.value = true
}

async function submitReset() {
  if (!resetTarget.value) return
  if (newPassword.value.length < 8) {
    message.warning('密码至少 8 位。')
    return
  }
  saving.value = true
  try {
    await resetStaffPassword(resetTarget.value.id, newPassword.value)
    message.success('密码已重置，请告知员工新密码。')
    showReset.value = false
  } catch (error) {
    message.error(error instanceof Error ? error.message : '重置失败。')
  } finally {
    saving.value = false
  }
}

function toggleStatus(row: StaffPublic) {
  const next = row.status === 'active' ? 'disabled' : 'active'
  const action = next === 'disabled' ? '停用' : '启用'
  dialog.warning({
    title: `${action}员工`,
    content: `确定要${action}员工「${row.name}」吗？停用后该账号立即无法登录。`,
    positiveText: action,
    negativeText: '取消',
    onPositiveClick: async () => {
      try {
        await setStaffStatus(row.id, next)
        message.success(`员工已${action}。`)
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
          <h2 class="page-title">员工管理</h2>
          <p class="page-subtitle">
            管理员可管理员工和查看全部报表；店员可开卡、充值、消费、查询客户，但不能退款或调账。
          </p>
        </div>
        <n-button type="primary" size="large" @click="openCreate">新增员工</n-button>
      </div>

      <n-data-table
        :columns="columns"
        :data="rows"
        :loading="loading"
        :row-key="(row: StaffPublic) => row.id"
        size="small"
      />
    </n-card>

    <n-modal
      v-model:show="showForm"
      preset="card"
      :title="formMode === 'create' ? '新增员工' : '编辑员工'"
      style="width: 480px"
    >
      <n-form label-placement="top">
        <n-form-item label="姓名">
          <n-input v-model:value="form.name" placeholder="员工姓名" autofocus />
        </n-form-item>
        <n-form-item label="手机号（可选）">
          <n-input v-model:value="form.phone" placeholder="11 位手机号" maxlength="11" />
        </n-form-item>
        <n-form-item v-if="formMode === 'create'" label="登录用户名（3–32 位字母/数字/下划线）">
          <n-input v-model:value="form.username" placeholder="例如：xiaowang" />
        </n-form-item>
        <n-form-item v-if="formMode === 'create'" label="初始密码（至少 8 位）">
          <n-input v-model:value="form.password" type="password" show-password-on="click" />
        </n-form-item>
        <n-form-item label="角色">
          <n-select v-model:value="form.role" :options="roleOptions" />
        </n-form-item>
      </n-form>
      <template #footer>
        <n-space justify="end">
          <n-button @click="showForm = false">取消</n-button>
          <n-button type="primary" :loading="saving" @click="save">保存</n-button>
        </n-space>
      </template>
    </n-modal>

    <n-modal v-model:show="showReset" preset="card" title="重置员工密码" style="width: 420px">
      <p v-if="resetTarget" class="reset-target">员工：{{ resetTarget.name }}（{{ resetTarget.username }}）</p>
      <n-form label-placement="top">
        <n-form-item label="新密码（至少 8 位）">
          <n-input
            v-model:value="newPassword"
            type="password"
            show-password-on="click"
            placeholder="请输入新密码"
          />
        </n-form-item>
      </n-form>
      <template #footer>
        <n-space justify="end">
          <n-button @click="showReset = false">取消</n-button>
          <n-button type="primary" :loading="saving" @click="submitReset">确认重置</n-button>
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

.reset-target {
  margin: 0 0 12px;
  font-weight: 600;
}
</style>
