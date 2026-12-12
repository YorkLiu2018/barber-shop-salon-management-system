import { invokeCommand } from './client'
import type {
  AdjustInput,
  ConsumeInput,
  Page,
  RechargeInput,
  RefundInput,
  TransactionFilter,
  TransactionPublic,
} from '@/types/models'

export function recharge(input: RechargeInput): Promise<TransactionPublic> {
  return invokeCommand<TransactionPublic>('recharge', { input })
}

export function consume(input: ConsumeInput): Promise<TransactionPublic> {
  return invokeCommand<TransactionPublic>('consume', { input })
}

export function refund(input: RefundInput): Promise<TransactionPublic> {
  return invokeCommand<TransactionPublic>('refund', { input })
}

export function adjust(input: AdjustInput): Promise<TransactionPublic> {
  return invokeCommand<TransactionPublic>('adjust', { input })
}

export function listTransactions(filter: TransactionFilter): Promise<Page<TransactionPublic>> {
  return invokeCommand<Page<TransactionPublic>>('list_transactions', { filter })
}

export function getTransactionDetail(transactionId: number): Promise<TransactionPublic> {
  return invokeCommand<TransactionPublic>('get_transaction_detail', { transactionId })
}
