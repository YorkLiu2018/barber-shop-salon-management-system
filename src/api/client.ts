import { invoke } from '@tauri-apps/api/core'
import type { ApiResponse } from '@/types/api'

export class ApiClientError extends Error {
  constructor(
    public readonly code: string,
    message: string,
    public readonly details?: unknown,
  ) {
    super(message)
    this.name = 'ApiClientError'
  }
}

export function unwrapResponse<T>(response: ApiResponse<T>): T {
  if (response.success) return response.data
  if (response.error) {
    throw new ApiClientError(response.error.code, response.error.message, response.error.details)
  }
  throw new ApiClientError('INTERNAL', '本地服务返回了无效结果，请重试。')
}

export async function invokeCommand<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  try {
    const response = await invoke<ApiResponse<T>>(command, args)
    return unwrapResponse(response)
  } catch (error) {
    if (error instanceof ApiClientError) {
      if (error.code === 'UNAUTHORIZED' && typeof window !== 'undefined') {
        window.dispatchEvent(new CustomEvent('salon:unauthorized'))
      }
      throw error
    }
    throw new ApiClientError('IPC_ERROR', '无法连接本地服务，请重启应用后重试。', error)
  }
}
