import type {
  CardStatus,
  CustomerStatus,
  Gender,
  PayMethod,
  StaffRole,
  StaffStatus,
  TransactionStatus,
  TransactionType,
} from '@/types/models'

export const transactionTypeLabels: Record<TransactionType, string> = {
  recharge: '充值',
  consume: '消费',
  refund: '退款',
  adjust: '调账',
}

export const transactionTypeTagTypes: Record<
  TransactionType,
  'success' | 'info' | 'warning' | 'error'
> = {
  recharge: 'success',
  consume: 'info',
  refund: 'warning',
  adjust: 'error',
}

export const payMethodLabels: Record<PayMethod, string> = {
  cash: '现金',
  wechat: '微信',
  alipay: '支付宝',
  bank_card: '银行卡',
  other: '其他',
}

export const genderLabels: Record<Gender, string> = {
  male: '男',
  female: '女',
  other: '其他',
}

export const customerStatusLabels: Record<CustomerStatus, string> = {
  active: '正常',
  disabled: '停用',
}

export const cardStatusLabels: Record<CardStatus, string> = {
  active: '正常',
  frozen: '冻结',
  closed: '已关闭',
}

export const staffRoleLabels: Record<StaffRole, string> = {
  admin: '管理员',
  staff: '店员',
}

export const staffStatusLabels: Record<StaffStatus, string> = {
  active: '启用',
  disabled: '停用',
}

export const transactionStatusLabels: Record<TransactionStatus, string> = {
  completed: '已完成',
  voided: '已作废',
}

export const auditActionLabels: Record<string, string> = {
  setup: '首次初始化',
  login: '登录',
  logout: '退出登录',
  customer_create: '新增客户',
  card_open: '开卡',
  customer_update: '编辑客户',
  customer_status: '客户状态',
  staff_create: '新增员工',
  staff_update: '编辑员工',
  staff_status: '员工状态',
  reset_staff_password: '重置员工密码',
  change_password: '修改密码',
  service_item_create: '新增服务项目',
  service_item_update: '编辑服务项目',
  service_item_status: '服务项目状态',
  recharge: '充值',
  consume: '消费',
  refund: '退款',
  adjust: '调账',
  data_integrity_check: '数据对账',
  backup_create: '创建备份',
  backup_restore: '恢复备份',
  customers_export: '导出客户 CSV',
  transactions_export: '导出流水 CSV',
  shop_name_update: '修改店名',
  admin_password_reset_cli: 'CLI 重置管理员密码',
}

export function auditActionLabel(action: string): string {
  return auditActionLabels[action] ?? action
}

export function formatDateTime(value: string | null | undefined): string {
  if (!value) return '—'
  const date = new Date(value)
  if (Number.isNaN(date.getTime())) return value
  return date.toLocaleString('zh-CN', {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hour12: false,
  })
}

export function formatShortDateTime(value: string | null | undefined): string {
  if (!value) return '—'
  const date = new Date(value)
  if (Number.isNaN(date.getTime())) return value
  return date.toLocaleString('zh-CN', {
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
  })
}

export function formatDate(value: string | null | undefined): string {
  if (!value) return '—'
  const date = new Date(value)
  if (Number.isNaN(date.getTime())) return value
  return date.toLocaleDateString('zh-CN', {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
  })
}
