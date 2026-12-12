import { invokeCommand } from './client'
import type {
  CreateCustomerInput,
  CustomerDetail,
  CustomerStatus,
  CustomerSummary,
  Page,
  TransactionPublic,
  UpdateCustomerInput,
} from '@/types/models'

export function searchCustomers(
  query: string,
  limit = 20,
  offset = 0,
): Promise<CustomerSummary[]> {
  return invokeCommand<CustomerSummary[]>('search_customers', { query, limit, offset })
}

export function createCustomer(input: CreateCustomerInput): Promise<CustomerSummary> {
  return invokeCommand<CustomerSummary>('create_customer', { input })
}

export function updateCustomer(
  customerId: number,
  input: UpdateCustomerInput,
): Promise<CustomerSummary> {
  return invokeCommand<CustomerSummary>('update_customer', { customerId, input })
}

export function getCustomer(customerId: number): Promise<CustomerDetail> {
  return invokeCommand<CustomerDetail>('get_customer', { customerId })
}

export function setCustomerStatus(
  customerId: number,
  status: CustomerStatus,
): Promise<CustomerSummary> {
  return invokeCommand<CustomerSummary>('set_customer_status', { customerId, status })
}

export function listCustomerTransactions(
  customerId: number,
  limit = 20,
  offset = 0,
): Promise<Page<TransactionPublic>> {
  return invokeCommand<Page<TransactionPublic>>('list_customer_transactions', {
    customerId,
    limit,
    offset,
  })
}
