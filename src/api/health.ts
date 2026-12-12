import { invokeCommand } from './client'
import type { HealthInfo } from '@/types/health'

export function getHealth(): Promise<HealthInfo> {
  return invokeCommand<HealthInfo>('health_check')
}
