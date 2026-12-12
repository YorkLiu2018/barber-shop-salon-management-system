import { invokeCommand } from './client'
import type {
  CreateStaffInput,
  StaffPublic,
  StaffStatus,
  UpdateStaffInput,
} from '@/types/models'

export function listStaff(): Promise<StaffPublic[]> {
  return invokeCommand<StaffPublic[]>('list_staff')
}

export function createStaff(input: CreateStaffInput): Promise<StaffPublic> {
  return invokeCommand<StaffPublic>('create_staff', { input })
}

export function updateStaff(staffId: number, input: UpdateStaffInput): Promise<StaffPublic> {
  return invokeCommand<StaffPublic>('update_staff', { staffId, input })
}

export function resetStaffPassword(staffId: number, newPassword: string): Promise<boolean> {
  return invokeCommand<boolean>('reset_staff_password', { staffId, newPassword })
}

export function setStaffStatus(staffId: number, status: StaffStatus): Promise<StaffPublic> {
  return invokeCommand<StaffPublic>('set_staff_status', { staffId, status })
}
