<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { useRouter } from 'vue-router'
import { open } from '@tauri-apps/plugin-dialog'
import {
  NAlert,
  NButton,
  NCard,
  NDataTable,
  NDescriptions,
  NDescriptionsItem,
  NForm,
  NFormItem,
  NInput,
  NModal,
  NSpace,
  NTag,
  useDialog,
  useMessage,
} from 'naive-ui'
import type { DataTableColumns } from 'naive-ui'
import { changePassword } from '@/api/auth'
import {
  checkIntegrity,
  createBackup,
  exportCustomersCsv,
  exportTransactionsCsv,
  restoreBackup,
  updateShopName,
} from '@/api/system'
import { useAppStore } from '@/stores/app'
import { useAuthStore } from '@/stores/auth'
import type { BalanceMismatch, IntegrityReport } from '@/types/models'
import { formatDateTime } from '@/utils/labels'
import { formatCents } from '@/utils/money'

const appStore = useAppStore()
const authStore = useAuthStore()
const router = useRouter()
const message = useMessage()
const dialog = useDialog()

const shopName = ref('')
const savingShop = ref(false)
const lastBackupPath = ref('')
const integrity = ref<IntegrityReport | null>(null)
const checking = ref(false)
const backupLoading = ref(false)
const exportLoading = ref('')
const showRestore = ref(false)
const restorePath = ref('')
const restorePassword = ref('')
const restoring = ref(false)

const passwordForm = reactive({ oldPassword: '', newPassword: '', confirmPassword: '' })
const changingPassword = ref(false)

const mismatchColumns: DataTableColumns<BalanceMismatch> = [
  { title: '卡号', key: 'cardNo', width: 110 },
  { title: '客户ID', key: 'customerId', width: 90 },
  { title: '卡余额', key: 'balanceCents', render: (row) => formatCents(row.balanceCents) },
  {
    title: '流水累计',
    key: 'ledgerBalanceCents',
    render: (row) => formatCents(row.ledgerBalanceCents),
  },
  {
    title: '差额',
    key: 'difference',
    render: (row) => formatCents(row.balanceCents - row.ledgerBalanceCents),
  },
]

async function saveShopName() {
  if (!shopName.value.trim()) {
    message.warning('请输入店名。')
    return
  }
  savingShop.value = true
  try {
    shopName.value = await updateShopName(shopName.value.trim())
    await authStore.refreshSetup()
    message.success('店名已更新。')
  } catch (error) {
    message.error(error instanceof Error ? error.message : '保存失败。')
  } finally {
    savingShop.value = false
  }
}

async function runIntegrityCheck() {
  checking.value = true
  try {
    integrity.value = await checkIntegrity()
    await authStore.refreshSetup()
    if (integrity.value.ok) {
      message.success('对账通过：所有会员卡余额与流水一致。')
    } else {
      message.error(`发现 ${integrity.value.mismatches.length} 张卡余额与流水不一致。`)
    }
  } catch (error) {
    message.error(error instanceof Error ? error.message : '对账检查失败。')
  } finally {
    checking.value = false
  }
}

async function chooseBackupDir() {
  const dir = await open({ directory: true, multiple: false, title: '选择备份保存目录' })
  if (!dir) return
  backupLoading.value = true
  try {
    const info = await createBackup(dir)
    lastBackupPath.value = info.path
    await authStore.refreshSetup()
    message.success(`备份完成：${info.path}（${(info.sizeBytes / 1024).toFixed(1)} KB）`)
  } catch (error) {
    message.error(error instanceof Error ? error.message : '备份失败，请重试。')
  } finally {
    backupLoading.value = false
  }
}

async function pickRestoreFile() {
  const file = await open({
    multiple: false,
    title: '选择备份文件',
    filters: [{ name: 'SQLite 数据库', extensions: ['db'] }],
  })
  if (!file) return
  restorePath.value = file
  restorePassword.value = ''
  showRestore.value = true
}

async function submitRestore() {
  if (!restorePassword.value) {
    message.warning('请输入当前管理员密码。')
    return
  }
  restoring.value = true
  try {
    const result = await restoreBackup(restorePath.value, restorePassword.value)
    showRestore.value = false
    dialog.success({
      title: '恢复完成',
      content: `备份已恢复，对账${result.integrityOk ? '通过' : '未通过'}。恢复前数据已自动备份到：${result.safetyBackupPath}。为了安全，需要重新登录。`,
      positiveText: '重新登录',
    })
    // 恢复后立即清除会话并回到登录页；提示框挂在全局 provider 上，不会随路由消失。
    authStore.clearSession()
    await router.replace('/login')
  } catch (error) {
    message.error(error instanceof Error ? error.message : '恢复失败，请重试。')
  } finally {
    restoring.value = false
  }
}

async function exportCustomers() {
  const dir = await open({ directory: true, multiple: false, title: '选择 CSV 导出目录' })
  if (!dir) return
  exportLoading.value = 'customers'
  try {
    const result = await exportCustomersCsv(dir)
    message.success(`已导出 ${result.rows} 位客户：${result.path}`)
  } catch (error) {
    message.error(error instanceof Error ? error.message : '导出失败。')
  } finally {
    exportLoading.value = ''
  }
}

async function exportTransactions() {
  const dir = await open({ directory: true, multiple: false, title: '选择 CSV 导出目录' })
  if (!dir) return
  exportLoading.value = 'transactions'
  try {
    const result = await exportTransactionsCsv(dir, {
      customerId: null,
      transactionType: null,
      operatorId: null,
      from: null,
      to: null,
      limit: 100,
      offset: 0,
    })
    message.success(`已导出 ${result.rows} 条流水：${result.path}`)
  } catch (error) {
    message.error(error instanceof Error ? error.message : '导出失败。')
  } finally {
    exportLoading.value = ''
  }
}

async function submitPassword() {
  if (!passwordForm.oldPassword) {
    message.warning('请输入当前密码。')
    return
  }
  if (passwordForm.newPassword.length < 8) {
    message.warning('新密码至少 8 位。')
    return
  }
  if (passwordForm.newPassword !== passwordForm.confirmPassword) {
    message.warning('两次输入的新密码不一致。')
    return
  }
  changingPassword.value = true
  try {
    await changePassword(passwordForm.oldPassword, passwordForm.newPassword)
    passwordForm.oldPassword = ''
    passwordForm.newPassword = ''
    passwordForm.confirmPassword = ''
    message.success('密码已修改。')
  } catch (error) {
    message.error(error instanceof Error ? error.message : '修改密码失败。')
  } finally {
    changingPassword.value = false
  }
}

onMounted(async () => {
  shopName.value = authStore.setupStatus?.shopName ?? ''
  await appStore.loadHealth()
})
</script>

<template>
  <div class="app-page">
    <n-card :bordered="false" class="page-card" title="店铺信息">
      <n-form label-placement="left" label-width="90">
        <n-form-item label="店名">
          <n-input v-model:value="shopName" placeholder="店名" style="max-width: 360px" />
        </n-form-item>
      </n-form>
      <n-button type="primary" :loading="savingShop" @click="saveShopName">保存店名</n-button>
    </n-card>

    <n-card :bordered="false" class="page-card" title="数据安全与对账">
      <n-alert v-if="appStore.health" :type="appStore.health.ok ? 'success' : 'warning'" :bordered="false">
        数据库已连接 · Schema {{ appStore.health.schemaVersion }} · Journal
        {{ appStore.health.journalMode }} · 外键
        {{ appStore.health.foreignKeys ? '已启用' : '未启用' }}
      </n-alert>
      <n-descriptions :column="1" label-placement="left" bordered size="small" class="path-info">
        <n-descriptions-item label="数据库路径">
          {{ appStore.health?.dbPath ?? '—' }}
        </n-descriptions-item>
        <n-descriptions-item label="恢复前自动备份目录">
          数据库所在目录下的 backups 文件夹
        </n-descriptions-item>
      </n-descriptions>
      <n-space align="center">
        <n-button :loading="checking" @click="runIntegrityCheck">立即对账检查</n-button>
        <n-tag v-if="integrity" :type="integrity.ok ? 'success' : 'error'">
          {{ integrity.ok ? '余额与流水一致' : `发现 ${integrity.mismatches.length} 处不一致` }}
        </n-tag>
      </n-space>
      <n-alert v-if="integrity && !integrity.ok" type="error" :bordered="false" class="integrity-alert">
        安全模式下资金操作会被阻断。按设计，不能通过应用内调账修复，需要恢复通过校验的备份或由维护人员处理，再重新对账。
      </n-alert>
      <n-data-table
        v-if="integrity && !integrity.ok"
        :columns="mismatchColumns"
        :data="integrity.mismatches"
        :row-key="(row: BalanceMismatch) => row.cardId"
        size="small"
        style="margin-top: 12px"
      />
    </n-card>

    <n-card :bordered="false" class="page-card" title="备份与恢复">
      <n-alert :type="authStore.backupDue ? 'warning' : 'success'" :bordered="false">
        <template v-if="authStore.setupStatus?.lastBackupAt">
          最近备份：{{ formatDateTime(authStore.setupStatus.lastBackupAt) }}
          <span v-if="authStore.backupDue">（已超过 7 天，建议立即备份）</span>
        </template>
        <template v-else>还没有备份过数据。建议在开始使用后立即备份一次。</template>
      </n-alert>
      <n-space class="backup-actions">
        <n-button type="primary" size="large" :loading="backupLoading" @click="chooseBackupDir">
          一键备份到文件夹
        </n-button>
        <n-button size="large" @click="pickRestoreFile">从备份恢复</n-button>
      </n-space>
      <p v-if="lastBackupPath" class="backup-path">本次备份文件：{{ lastBackupPath }}</p>
      <n-alert type="info" :bordered="false">
        恢复备份需要管理员密码；恢复前会自动备份当前数据库。恢复会替换当前全部业务数据，请确认备份文件来源。
      </n-alert>
    </n-card>

    <n-card :bordered="false" class="page-card" title="导出 CSV">
      <n-space>
        <n-button :loading="exportLoading === 'customers'" @click="exportCustomers">
          导出客户列表
        </n-button>
        <n-button :loading="exportLoading === 'transactions'" @click="exportTransactions">
          导出全部流水
        </n-button>
      </n-space>
      <p class="export-hint">CSV 使用 UTF-8 BOM，可直接用 Excel 打开；导出操作会写入审计日志。</p>
    </n-card>

    <n-card :bordered="false" class="page-card" title="修改我的密码">
      <n-form label-placement="left" label-width="110" style="max-width: 520px">
        <n-form-item label="当前密码">
          <n-input v-model:value="passwordForm.oldPassword" type="password" show-password-on="click" />
        </n-form-item>
        <n-form-item label="新密码（至少 8 位）">
          <n-input v-model:value="passwordForm.newPassword" type="password" show-password-on="click" />
        </n-form-item>
        <n-form-item label="确认新密码">
          <n-input
            v-model:value="passwordForm.confirmPassword"
            type="password"
            show-password-on="click"
          />
        </n-form-item>
      </n-form>
      <n-button type="primary" :loading="changingPassword" @click="submitPassword">
        修改密码
      </n-button>
    </n-card>

    <n-modal v-model:show="showRestore" preset="card" title="确认恢复备份" style="width: 520px">
      <n-alert type="error" :bordered="false">
        恢复会替换当前所有客户、卡、流水、员工和审计数据。恢复前会自动备份当前数据库。
      </n-alert>
      <p class="restore-path">备份文件：{{ restorePath }}</p>
      <n-form label-placement="top">
        <n-form-item label="当前管理员密码（确认身份）">
          <n-input
            v-model:value="restorePassword"
            type="password"
            show-password-on="click"
            placeholder="请输入当前登录管理员的密码"
          />
        </n-form-item>
      </n-form>
      <template #footer>
        <n-space justify="end">
          <n-button @click="showRestore = false">取消</n-button>
          <n-button type="error" :loading="restoring" @click="submitRestore">确认恢复</n-button>
        </n-space>
      </template>
    </n-modal>
  </div>
</template>

<style scoped>
.page-card {
  border-radius: 12px;
  margin-bottom: 16px;
}

.path-info {
  margin: 14px 0;
}

.integrity-alert {
  margin-top: 12px;
}

.backup-actions {
  margin: 16px 0;
}

.backup-path,
.restore-path {
  word-break: break-all;
  color: #6b7280;
  font-size: 13px;
}

.export-hint {
  margin: 12px 0 0;
  color: #9ca3af;
  font-size: 13px;
}
</style>
