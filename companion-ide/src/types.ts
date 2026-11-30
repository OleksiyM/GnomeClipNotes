/**
 * Protocol and domain types for GnomeClipNotes IDE Companion.
 */

export interface BridgeRequest {
  request_id: string;
  method: string;
  params?: Record<string, any>;
}

export interface BridgeErrorDetails {
  code:
    | 'INVALID_REQUEST'
    | 'NOT_FOUND'
    | 'CONTENT_TOO_LARGE'
    | 'INVALID_CONTENT'
    | 'CONFLICT'
    | 'FORBIDDEN'
    | 'INTERNAL_ERROR'
    | string;
  message: string;
  details?: any;
}

export interface BridgeSuccessResponse<T = any> {
  type: 'response';
  request_id: string;
  ok: true;
  result: T;
}

export interface BridgeErrorResponse {
  type: 'response';
  request_id: string;
  ok: false;
  error: BridgeErrorDetails;
}

export type BridgeResponse<T = any> = BridgeSuccessResponse<T> | BridgeErrorResponse;

export interface BridgeChangedEvent {
  type: 'event';
  event: 'changed';
  timestamp: number;
}

export type BridgeMessage = BridgeResponse | BridgeChangedEvent;

export interface PingResult {
  version: string;
  max_content: number;
}

export interface Folder {
  id: number;
  name: string;
  item_count: number;
  position: number;
}

export interface ItemSummary {
  id: number;
  folder_id: number;
  title: string;
  updated_at: number;
  created_at: number;
  pinned_at?: number;
  revision: string;
}

export interface ItemDetail {
  id: number;
  folder_id: number;
  title: string;
  content: string;
  updated_at: number;
  created_at: number;
  pinned_at?: number;
  revision: string;
}

export interface ItemDetails {
  id: number;
  folder_id: number;
  folder_name: string;
  title: string;
  kind: string;
  origin: string;
  source: string;
  source_id: string;
  created_at: number;
  updated_at: number;
  copied_at: number;
  pinned_at: number;
  char_count: number;
  word_count: number;
  category_name: string | null;
  subcategory_name: string | null;
  comment: string | null;
}

export type ConnectionMode = 'local' | 'ssh';

export interface SaveItemResult {
  id: number;
  revision: string;
  updated_at: number;
}

export interface RenameItemResult {
  id: number;
  folder_id: number;
  title: string;
  revision: string;
  updated_at: number;
}

export interface MoveItemResult {
  id: number;
  folder_id: number;
  pinned_at: number;
  revision: string;
  updated_at: number;
}

export interface SearchItemsParams {
  query?: string;
  folder_id?: number;
  include_history?: boolean;
  kind?: '' | 'text' | 'link';
  source?: string;
  since?: number;
  until?: number;
  category_id?: number;
  subcategory_id?: number;
  comment?: string;
  pinned?: boolean;
  limit?: number;
  offset?: number;
}

export interface SearchItemResult {
  id: number;
  folder_id: number;
  folder_name: string;
  title: string;
  snippet: string;
  kind: string;
  origin: string;
  source: string;
  created_at: number;
  updated_at: number;
  copied_at: number;
  pinned_at: number;
}

export interface FilterSubcategory {
  id: number;
  name: string;
}

export interface FilterCategory {
  id: number;
  name: string;
  children: FilterSubcategory[];
}

export interface FiltersResult {
  sources: string[];
  classification_enabled: boolean;
  comments_enabled: boolean;
  categories: FilterCategory[];
}

export interface ConflictDetails {
  current_revision: string;
  title: string;
  content: string;
  updated_at: number;
}

export interface ContentTooLargeDetails {
  max_bytes: number;
  actual_bytes: number;
}

export class BridgeError extends Error {
  public readonly code: string;
  public readonly details?: any;

  constructor(details: BridgeErrorDetails) {
    super(details.message);
    this.name = 'BridgeError';
    this.code = details.code;
    this.details = details.details;
  }
}

export interface TrackedNote {
  id: number;
  folderId: number;
  title: string;
  revision: string;
  filePath: string;
  lastSyncedHash: string;
  lastSyncedAt: number;
}
