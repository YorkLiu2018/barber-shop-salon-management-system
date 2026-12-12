export interface HealthInfo {
  ok: boolean
  appVersion: string
  dbPath: string
  schemaVersion: number
  journalMode: string
  foreignKeys: boolean
}
