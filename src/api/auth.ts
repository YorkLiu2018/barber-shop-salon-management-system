import { invokeCommand } from './client'
import type { SetupAdminInput, SetupStatus, StaffPublic } from '@/types/models'

export function getSetupStatus(): Promise<SetupStatus> {
  return invokeCommand<SetupStatus>('get_setup_status')
}

export function setupAdmin(input: SetupAdminInput): Promise<StaffPublic> {
  return invokeCommand<StaffPublic>('setup_admin', { input })
}

export function login(username: string, password: string): Promise<StaffPublic> {
  return invokeCommand<StaffPublic>('login', { username, password })
}

export function logout(): Promise<boolean> {
  return invokeCommand<boolean>('logout')
}

export function getSession(): Promise<StaffPublic | null> {
  return invokeCommand<StaffPublic | null>('get_session')
}

export function changePassword(oldPassword: string, newPassword: string): Promise<boolean> {
  return invokeCommand<boolean>('change_password', { oldPassword, newPassword })
}
