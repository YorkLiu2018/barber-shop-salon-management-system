import { invokeCommand } from './client'
import type {
  AuditFilter,
  AuditLogPublic,
  BackupInfo,
  ExportResult,
  IntegrityReport,
  Page,
  ReportOverview,
  RestoreResult,
  SetupStatus,
  TransactionFilter,
} from '@/types/models'

export function getSetupStatus(): Promise<SetupStatus> {
  return invokeCommand<SetupStatus>('get_setup_status')
}

export function updateShopName(shopName: string): Promise<string> {
  return invokeCommand<string>('update_shop_name', { input: { shopName } })
}

export function listAuditLogs(filter: AuditFilter): Promise<Page<AuditLogPublic>> {
  return invokeCommand<Page<AuditLogPublic>>('list_audit_logs', { filter })
}

export function getReportOverview(days: number): Promise<ReportOverview> {
  return invokeCommand<ReportOverview>('get_report_overview', { days })
}

export function checkIntegrity(): Promise<IntegrityReport> {
  return invokeCommand<IntegrityReport>('check_integrity')
}

export function createBackup(targetDir: string): Promise<BackupInfo> {
  return invokeCommand<BackupInfo>('create_backup', { targetDir })
}

export function restoreBackup(backupPath: string, adminPassword: string): Promise<RestoreResult> {
  return invokeCommand<RestoreResult>('restore_backup', {
    input: { backupPath, adminPassword },
  })
}

export function exportCustomersCsv(targetDir: string): Promise<ExportResult> {
  return invokeCommand<ExportResult>('export_customers_csv', { targetDir })
}

export function exportTransactionsCsv(
  targetDir: string,
  filter: TransactionFilter,
): Promise<ExportResult> {
  return invokeCommand<ExportResult>('export_transactions_csv', { targetDir, filter })
}
