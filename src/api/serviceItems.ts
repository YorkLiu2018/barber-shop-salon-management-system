import { invokeCommand } from './client'
import type {
  ServiceItemInput,
  ServiceItemPublic,
  ServiceItemStatus,
} from '@/types/models'

export function listServiceItems(includeInactive = false): Promise<ServiceItemPublic[]> {
  return invokeCommand<ServiceItemPublic[]>('list_service_items', { includeInactive })
}

export function createServiceItem(input: ServiceItemInput): Promise<ServiceItemPublic> {
  return invokeCommand<ServiceItemPublic>('create_service_item', { input })
}

export function updateServiceItem(
  itemId: number,
  input: ServiceItemInput,
): Promise<ServiceItemPublic> {
  return invokeCommand<ServiceItemPublic>('update_service_item', { itemId, input })
}

export function setServiceItemStatus(
  itemId: number,
  status: ServiceItemStatus,
): Promise<ServiceItemPublic> {
  return invokeCommand<ServiceItemPublic>('set_service_item_status', { itemId, status })
}
