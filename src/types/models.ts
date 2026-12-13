export type StaffRole = 'admin' | 'staff'
export type StaffStatus = 'active' | 'disabled'
export type CustomerStatus = 'active' | 'disabled'
export type CardStatus = 'active' | 'frozen' | 'closed'
export type Gender = 'male' | 'female' | 'other'
export type TransactionType = 'recharge' | 'consume' | 'refund' | 'adjust'
export type PayMethod = 'cash' | 'wechat' | 'alipay' | 'bank_card' | 'other'
export type ServiceItemStatus = 'active' | 'inactive'
export type TransactionStatus = 'completed' | 'voided'

export interface StaffPublic {
  id: number
  name: string
  phone: string | null
  username: string
  role: StaffRole
  status: StaffStatus
  createdAt: string
  updatedAt: string
}

export interface SetupStatus {
  initialized: boolean
  shopName: string | null
  lastBackupAt: string | null
  backupDue: boolean
  integrityOk: boolean
  integrityMismatchCount: number
}

export interface CustomerPublic {
  id: number
  name: string
  phone: string
  gender: Gender | null
  note: string | null
  status: CustomerStatus
  createdAt: string
  updatedAt: string
}

export interface CardPublic {
  id: number
  customerId: number
  cardNo: string
  balanceCents: number
  totalRechargeCents: number
  totalConsumeCents: number
  lastConsumeAt: string | null
  status: CardStatus
  createdAt: string
  updatedAt: string
}

export interface CustomerSummary {
  customer: CustomerPublic
  card: CardPublic
}

export interface TransactionItemPublic {
  serviceItemId: number | null
  itemName: string
  unitPriceCents: number
  quantity: number
  amountCents: number
}

export interface TransactionPublic {
  id: number
  cardId: number
  customerId: number
  customerName: string
  customerPhone: string
  type: TransactionType
  amountCents: number
  giftCents: number
  balanceDeltaCents: number
  balanceAfterCents: number
  payMethod: PayMethod | null
  operatorId: number
  operatorName: string
  relatedTransactionId: number | null
  status: TransactionStatus
  note: string | null
  createdAt: string
  refundedCents: number
  refundableCents: number
  items: TransactionItemPublic[]
}

export interface CustomerDetail {
  customer: CustomerPublic
  card: CardPublic
  recentTransactions: TransactionPublic[]
}

export interface ServiceItemPublic {
  id: number
  name: string
  priceCents: number
  sortOrder: number
  status: ServiceItemStatus
  createdAt: string
  updatedAt: string
}

export interface Page<T> {
  items: T[]
  total: number
  limit: number
  offset: number
}

export interface CreateCustomerInput {
  name: string
  phone: string
  gender: Gender | null
  note: string | null
}

export type UpdateCustomerInput = CreateCustomerInput

export interface CreateStaffInput {
  name: string
  phone: string | null
  username: string
  password: string
  role: StaffRole
}

export interface UpdateStaffInput {
  name: string
  phone: string | null
  role: StaffRole
}

export interface ServiceItemInput {
  name: string
  priceCents: number
  sortOrder: number
}

export interface RechargeInput {
  customerId: number
  amountCents: number
  giftCents: number
  payMethod: PayMethod
  note: string | null
  idempotencyKey: string
}

export interface ConsumeItemInput {
  serviceItemId: number
  quantity: number
}

export interface OverdraftAuthorization {
  adminUsername: string
  adminPassword: string
  reason: string
}

export interface ConsumeInput {
  customerId: number
  items: ConsumeItemInput[]
  manualAmountCents: number | null
  note: string | null
  reason: string | null
  overdraft: OverdraftAuthorization | null
  idempotencyKey: string
}

export interface RefundInput {
  transactionId: number
  amountCents: number
  reason: string
  idempotencyKey: string
}

export interface AdjustInput {
  customerId: number
  deltaCents: number
  reason: string
  relatedTransactionId: number | null
  idempotencyKey: string
}

export interface TransactionFilter {
  customerId: number | null
  transactionType: TransactionType | null
  operatorId: number | null
  from: string | null
  to: string | null
  limit: number
  offset: number
}

export interface SetupAdminInput {
  name: string
  username: string
  password: string
  shopName: string
}

export interface AuditLogPublic {
  id: number
  operatorId: number | null
  operatorName: string | null
  action: string
  targetType: string | null
  targetId: number | null
  detail: unknown
  result: 'success' | 'failure'
  createdAt: string
}

export interface AuditFilter {
  action: string | null
  result: string | null
  operatorId: number | null
  from: string | null
  to: string | null
  limit: number
  offset: number
}

export interface ReportSummary {
  from: string
  to: string
  rechargeCents: number
  giftCents: number
  consumeCents: number
  refundCents: number
  adjustPositiveCents: number
  adjustNegativeCents: number
  transactionCount: number
  newCustomers: number
}

export interface TrendPoint {
  date: string
  rechargeCents: number
  consumeCents: number
  refundCents: number
}

export interface BalanceRankingItem {
  customerId: number
  name: string
  phone: string
  cardNo: string
  balanceCents: number
}

export interface StaffOpsItem {
  operatorId: number
  name: string
  rechargeCount: number
  consumeCount: number
  refundCount: number
  adjustCount: number
  rechargeCents: number
  consumeCents: number
}

export interface ServiceSalesItem {
  itemName: string
  quantity: number
  amountCents: number
}

export interface ReportOverview {
  days: number
  today: ReportSummary
  month: ReportSummary
  trend: TrendPoint[]
  balanceRanking: BalanceRankingItem[]
  staffOps: StaffOpsItem[]
  serviceSales: ServiceSalesItem[]
}

export interface BackupInfo {
  path: string
  createdAt: string
  sizeBytes: number
}

export interface RestoreResult {
  restoredFrom: string
  safetyBackupPath: string
  integrityOk: boolean
}

export interface ExportResult {
  path: string
  rows: number
}

export interface BalanceMismatch {
  cardId: number
  cardNo: string
  customerId: number
  balanceCents: number
  ledgerBalanceCents: number
}

export interface IntegrityReport {
  ok: boolean
  mismatches: BalanceMismatch[]
}

export interface HealthInfo {
  ok: boolean
  appVersion: string
  dbPath: string
  schemaVersion: number
  journalMode: string
  foreignKeys: boolean
}

export type ConsumptionGranularity = 'year' | 'month' | 'quarter'

export interface ConsumptionPoint {
  label: string
  from: string
  to: string
  consumeCents: number
  refundCents: number
  transactionCount: number
}

export interface CustomerConsumptionStats {
  customerId: number
  granularity: ConsumptionGranularity
  year: number
  month: number | null
  quarter: number | null
  totalConsumeCents: number
  totalRefundCents: number
  transactionCount: number
  averageCents: number
  points: ConsumptionPoint[]
}

export interface CustomerStatsQuery {
  customerId: number
  granularity: ConsumptionGranularity
  year: number
  month: number | null
  quarter: number | null
}
