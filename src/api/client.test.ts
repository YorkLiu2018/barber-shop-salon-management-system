import { beforeEach, describe, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { ApiClientError, invokeCommand, unwrapResponse } from './client'
import type { ApiResponse } from '@/types/api'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
const mockedInvoke = vi.mocked(invoke)

describe('unwrapResponse', () => {
  it('returns data on success', () => {
    const response: ApiResponse<{ id: number }> = {
      success: true,
      data: { id: 1 },
      error: null,
    }
    expect(unwrapResponse(response)).toEqual({ id: 1 })
  })

  it('throws ApiClientError with code and message on failure', () => {
    const response: ApiResponse<never> = {
      success: false,
      data: null,
      error: { code: 'DB_ERROR', message: '数据库不可用' },
    }
    expect(() => unwrapResponse(response)).toThrowError(ApiClientError)
    try {
      unwrapResponse(response)
    } catch (error) {
      expect((error as ApiClientError).code).toBe('DB_ERROR')
      expect((error as ApiClientError).message).toBe('数据库不可用')
    }
  })

  it('returns null for commands whose successful result is null', () => {
    const response: ApiResponse<null> = {
      success: true,
      data: null,
      error: null,
    }
    expect(unwrapResponse(response)).toBeNull()
  })
})

describe('invokeCommand', () => {
  beforeEach(() => {
    mockedInvoke.mockReset()
  })

  it('returns unwrapped data', async () => {
    mockedInvoke.mockResolvedValue({
      success: true,
      data: { ok: true },
      error: null,
    })
    await expect(invokeCommand('health_check')).resolves.toEqual({ ok: true })
  })

  it('wraps IPC failures in ApiClientError', async () => {
    mockedInvoke.mockRejectedValue(new Error('state not managed'))
    await expect(invokeCommand('health_check')).rejects.toMatchObject({
      code: 'IPC_ERROR',
      message: '无法连接本地服务，请重启应用后重试。',
    })
  })

  it('dispatches an unauthorized event for session checks', async () => {
    const dispatchEvent = vi.fn()
    vi.stubGlobal('window', { dispatchEvent })
    mockedInvoke.mockRejectedValue(new ApiClientError('UNAUTHORIZED', '登录已失效'))
    await expect(invokeCommand('list_staff')).rejects.toMatchObject({
      code: 'UNAUTHORIZED',
    })
    expect(dispatchEvent).toHaveBeenCalledWith(
      expect.objectContaining({ type: 'salon:unauthorized' }),
    )
    vi.unstubAllGlobals()
  })
})
