import { describe, expect, it } from 'vitest'
import { OperationKey } from './operationKey'

describe('OperationKey', () => {
  it('reuses the key across retries until reset', () => {
    const key = new OperationKey()
    const first = key.start()
    expect(key.start()).toBe(first)
    expect(key.start()).toBe(first)

    key.reset()
    expect(key.start()).not.toBe(first)
  })
})
