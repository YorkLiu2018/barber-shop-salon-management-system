/**
 * 一次操作的幂等键。弹窗打开时生成，提交失败后重试继续使用同一个键，
 * 只有成功或重新打开弹窗才生成新键，防止重复退款/调账。
 */
export class OperationKey {
  private value = ''

  start(): string {
    if (!this.value) {
      this.value = globalThis.crypto.randomUUID()
    }
    return this.value
  }

  reset(): void {
    this.value = ''
  }
}
