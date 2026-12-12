export const MAX_TRANSACTION_CENTS = 100_000_000

export function formatCents(cents: number, symbol = true): string {
  const sign = cents < 0 ? '-' : ''
  const abs = Math.abs(cents)
  const yuan = Math.floor(abs / 100)
  const fen = abs % 100
  return `${sign}${symbol ? '¥' : ''}${yuan.toLocaleString('en-US')}.${String(fen).padStart(2, '0')}`
}

export function formatCentsPlain(cents: number): string {
  return formatCents(cents, false)
}

/**
 * 把用户输入的“元”字符串转换为整数分，全程使用字符串拆解，不经过浮点运算。
 * 支持最多两位小数、可选负号（调账）和千分位逗号；非法或超出上限返回 null。
 */
export function parseYuanToCents(text: string): number | null {
  const value = text.trim().replace(/,/g, '')
  if (!/^-?\d+(\.\d{1,2})?$/.test(value) && !/^-?\d+\.$/.test(value)) return null
  const negative = value.startsWith('-')
  const unsigned = negative ? value.slice(1) : value
  const [yuanPart, fractionPart = ''] = unsigned.split('.')
  if (!/^\d+$/.test(yuanPart) || yuanPart.length > 9) return null
  const fraction = fractionPart.padEnd(2, '0')
  const cents = Number(yuanPart) * 100 + Number(fraction || '0')
  if (!Number.isSafeInteger(cents) || cents > MAX_TRANSACTION_CENTS) return null
  return negative ? -cents : cents
}

export function parsePositiveYuanToCents(text: string): number | null {
  const cents = parseYuanToCents(text)
  if (cents === null || cents <= 0) return null
  return cents
}
