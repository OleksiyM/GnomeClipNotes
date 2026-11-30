import { EventEmitter } from 'events';
import { Readable, Writable } from 'stream';
import { ChildProcess } from 'child_process';

export class MockBridgeProcess extends EventEmitter {
  public stdin: Writable;
  public stdout: Readable;
  public killed: boolean = false;
  public exitCode: number | null = null;

  public currentRevision: string = 'rev_init_1234567890abcdef12345678';
  public currentContent: string = '# Hello from GnomeClipNotes\nInitial content.';
  public currentTitle: string = 'Test Note';
  public currentFolderId: number = 1;
  public currentFolderName: string = 'Notes';
  public currentKind: string = 'text';
  public currentOrigin: string = 'clipboard';
  public currentSource: string = 'Firefox';
  public currentSourceId: string = 'firefox.desktop';
  public currentPinnedAt: number = 0;
  public currentCategoryName: string | null = null;
  public currentSubcategoryName: string | null = null;
  public currentComment: string | null = null;
  public createdNotes: Array<{ id: number; folder_id: number; title: string; content: string; revision: string }> = [];
  public nextCreatedId: number = 100;

  public customHandler?: (req: any) => any;

  private buffer: string = '';

  constructor() {
    super();

    const self = this;
    this.stdout = new Readable({
      read() {}
    });

    this.stdin = new Writable({
      write(chunk, encoding, callback) {
        self.buffer += chunk.toString();
        const lines = self.buffer.split('\n');
        self.buffer = lines.pop() || '';
        for (const line of lines) {
          if (line.trim()) {
            self.handleIncomingRequest(line.trim());
          }
        }
        callback();
      }
    });
  }

  public sendLine(obj: any): void {
    this.stdout.push(JSON.stringify(obj) + '\n');
  }

  public sendEvent(eventObj: any): void {
    this.sendLine(eventObj);
  }

  private handleIncomingRequest(raw: string): void {
    let req: any;
    try {
      req = JSON.parse(raw);
    } catch {
      this.sendLine({
        type: 'response',
        request_id: null,
        ok: false,
        error: { code: 'INVALID_REQUEST', message: 'Malformed JSON' }
      });
      return;
    }

    if (this.customHandler) {
      const customRes = this.customHandler(req);
      if (customRes !== undefined) {
        if (customRes !== null) {
          this.sendLine(customRes);
        }
        return;
      }
    }

    const { request_id, method, params } = req;

    switch (method) {
      case 'ping':
        this.sendLine({
          type: 'response',
          request_id,
          ok: true,
          result: { version: '1.0.0', max_content: 1048576 }
        });
        break;

      case 'list_folders':
        this.sendLine({
          type: 'response',
          request_id,
          ok: true,
          result: {
            folders: [
              { id: 1, name: 'Notes', item_count: 1, position: 1 },
              { id: 2, name: 'Work', item_count: 0, position: 2 }
            ]
          }
        });
        break;

      case 'list_items': {
        const allForFolder =
          params?.folder_id === this.currentFolderId
            ? [
                {
                  id: 42,
                  folder_id: this.currentFolderId,
                  title: this.currentTitle,
                  updated_at: 1000,
                  created_at: 900,
                  pinned_at: this.currentPinnedAt,
                  revision: this.currentRevision
                },
                ...this.createdNotes
                  .filter((n) => n.folder_id === params?.folder_id)
                  .map((n) => ({
                    id: n.id,
                    folder_id: n.folder_id,
                    title: n.title,
                    updated_at: 1000,
                    created_at: 1000,
                    pinned_at: 0,
                    revision: n.revision
                  }))
              ]
            : this.createdNotes
                .filter((n) => n.folder_id === params?.folder_id)
                .map((n) => ({
                  id: n.id,
                  folder_id: n.folder_id,
                  title: n.title,
                  updated_at: 1000,
                  created_at: 1000,
                  pinned_at: 0,
                  revision: n.revision
                }));
        const offset = params?.offset ?? 0;
        const limit = params?.limit ?? allForFolder.length;
        this.sendLine({
          type: 'response',
          request_id,
          ok: true,
          result: { items: allForFolder.slice(offset, offset + limit) }
        });
        break;
      }

      case 'read_item':
        if (params?.id === 42) {
          this.sendLine({
            type: 'response',
            request_id,
            ok: true,
            result: {
              id: 42,
              folder_id: this.currentFolderId,
              title: this.currentTitle,
              content: this.currentContent,
              updated_at: 1000,
              created_at: 900,
              pinned_at: this.currentPinnedAt,
              revision: this.currentRevision
            }
          });
        } else {
          this.sendLine({
            type: 'response',
            request_id,
            ok: false,
            error: { code: 'NOT_FOUND', message: `Item #${params?.id} not found` }
          });
        }
        break;

      case 'read_item_details':
        if (params?.id === 42) {
          const trimmedWords = this.currentContent.trim();
          this.sendLine({
            type: 'response',
            request_id,
            ok: true,
            result: {
              id: 42,
              folder_id: this.currentFolderId,
              folder_name: this.currentFolderName,
              title: this.currentTitle,
              kind: this.currentKind,
              origin: this.currentOrigin,
              source: this.currentSource,
              source_id: this.currentSourceId,
              created_at: 900,
              updated_at: 1000,
              copied_at: 1050,
              pinned_at: this.currentPinnedAt,
              char_count: Array.from(this.currentContent).length,
              word_count: trimmedWords ? trimmedWords.split(/\s+/).length : 0,
              category_name: this.currentCategoryName,
              subcategory_name: this.currentSubcategoryName,
              comment: this.currentComment
            }
          });
        } else {
          this.sendLine({
            type: 'response',
            request_id,
            ok: false,
            error: { code: 'NOT_FOUND', message: `Item #${params?.id} not found` }
          });
        }
        break;

      case 'save_item': {
        const { id, content, expected_revision } = params;
        if (id !== 42) {
          this.sendLine({
            type: 'response',
            request_id,
            ok: false,
            error: { code: 'NOT_FOUND', message: `Item #${id} not found` }
          });
          return;
        }

        if (content.length > 1048576) {
          this.sendLine({
            type: 'response',
            request_id,
            ok: false,
            error: {
              code: 'CONTENT_TOO_LARGE',
              message: 'Content exceeds 1 MiB',
              details: { max_bytes: 1048576, actual_bytes: content.length }
            }
          });
          return;
        }

        if (!content.trim() || content.includes('\0')) {
          this.sendLine({
            type: 'response',
            request_id,
            ok: false,
            error: {
              code: 'INVALID_CONTENT',
              message: 'Content cannot be empty or contain null bytes'
            }
          });
          return;
        }

        if (expected_revision !== this.currentRevision) {
          this.sendLine({
            type: 'response',
            request_id,
            ok: false,
            error: {
              code: 'CONFLICT',
              message: 'Revision mismatch',
              details: {
                current_revision: this.currentRevision,
                title: this.currentTitle,
                content: this.currentContent,
                updated_at: 1000
              }
            }
          });
          return;
        }

        // Success
        this.currentRevision = 'rev_new_' + Math.random().toString(36).substring(2, 10);
        this.currentContent = content;
        if (params?.title !== undefined) {
          this.currentTitle = params.title;
        }
        this.sendLine({
          type: 'response',
          request_id,
          ok: true,
          result: {
            id: 42,
            revision: this.currentRevision,
            updated_at: Math.floor(Date.now() / 1000)
          }
        });
        break;
      }

      case 'create_item': {
        const content = String(params?.content ?? '');
        const title = String(params?.title ?? '').trim();
        if (content.length > 1048576) {
          this.sendLine({
            type: 'response',
            request_id,
            ok: false,
            error: {
              code: 'CONTENT_TOO_LARGE',
              message: 'Content exceeds 1 MiB',
              details: { max_bytes: 1048576, actual_bytes: content.length }
            }
          });
          return;
        }
        if (!content.trim() || content.includes('\0')) {
          this.sendLine({
            type: 'response',
            request_id,
            ok: false,
            error: {
              code: 'INVALID_CONTENT',
              message: 'Content must not be empty or contain NUL characters'
            }
          });
          return;
        }
        const id = this.nextCreatedId++;
        const rev = 'rev_created_' + id;
        const nowTs = Math.floor(Date.now() / 1000);
        this.createdNotes.push({ id, folder_id: 1, title, content, revision: rev });
        this.sendLine({
          type: 'response',
          request_id,
          ok: true,
          result: {
            id,
            folder_id: 1,
            title,
            content,
            updated_at: nowTs,
            created_at: nowTs,
            pinned_at: 0,
            revision: rev
          }
        });
        break;
      }

      case 'rename_item': {
        if (params?.id !== 42) {
          this.sendLine({
            type: 'response',
            request_id,
            ok: false,
            error: { code: 'NOT_FOUND', message: `Item #${params?.id} not found` }
          });
          return;
        }
        if (params?.expected_revision && params.expected_revision !== this.currentRevision) {
          this.sendLine({
            type: 'response',
            request_id,
            ok: false,
            error: {
              code: 'CONFLICT',
              message: 'Revision mismatch',
              details: {
                current_revision: this.currentRevision,
                title: this.currentTitle,
                content: this.currentContent,
                updated_at: 1000
              }
            }
          });
          return;
        }
        this.currentTitle = String(params?.title ?? '').trim();
        this.currentRevision = 'rev_ren_' + Math.random().toString(36).substring(2, 10);
        this.sendLine({
          type: 'response',
          request_id,
          ok: true,
          result: {
            id: 42,
            folder_id: this.currentFolderId,
            title: this.currentTitle,
            revision: this.currentRevision,
            updated_at: Math.floor(Date.now() / 1000)
          }
        });
        break;
      }

      case 'move_item': {
        if (params?.folder_id === 0) {
          this.sendLine({
            type: 'response',
            request_id,
            ok: false,
            error: { code: 'FORBIDDEN', message: 'Items cannot be moved to History via bridge' }
          });
          return;
        }
        if (params?.id !== 42) {
          this.sendLine({
            type: 'response',
            request_id,
            ok: false,
            error: { code: 'NOT_FOUND', message: `Item #${params?.id} not found` }
          });
          return;
        }
        if (params?.folder_id !== 1 && params?.folder_id !== 2) {
          this.sendLine({
            type: 'response',
            request_id,
            ok: false,
            error: { code: 'NOT_FOUND', message: `Folder ${params?.folder_id} not found` }
          });
          return;
        }
        if (this.currentFolderId !== params.folder_id) {
          this.currentPinnedAt = 0;
        }
        this.currentFolderId = params.folder_id;
        this.currentFolderName = params.folder_id === 1 ? 'Notes' : 'Work';
        this.currentRevision = 'rev_mov_' + Math.random().toString(36).substring(2, 10);
        this.sendLine({
          type: 'response',
          request_id,
          ok: true,
          result: {
            id: 42,
            folder_id: this.currentFolderId,
            pinned_at: this.currentPinnedAt,
            revision: this.currentRevision,
            updated_at: Math.floor(Date.now() / 1000)
          }
        });
        break;
      }

      case 'search_items': {
        const q = String(params?.query ?? '').toLowerCase();
        const folderNames: Record<number, string> = { 1: 'Notes', 2: 'Work' };
        const pool = [
          {
            id: 42,
            folder_id: this.currentFolderId,
            folder_name: folderNames[this.currentFolderId] || 'Notes',
            title: this.currentTitle,
            content: this.currentContent,
            kind: this.currentKind,
            origin: this.currentOrigin,
            source: this.currentSource,
            created_at: 900,
            updated_at: 1000,
            copied_at: 1050,
            pinned_at: this.currentPinnedAt
          },
          ...this.createdNotes.map((n) => ({
            id: n.id,
            folder_id: n.folder_id,
            folder_name: folderNames[n.folder_id] || 'Notes',
            title: n.title,
            content: n.content,
            kind: 'text',
            origin: 'manual',
            source: '',
            created_at: 1000,
            updated_at: 1000,
            copied_at: 1000,
            pinned_at: 0
          }))
        ];
        const hits = pool
          .filter((it) => !q || it.title.toLowerCase().includes(q) || it.content.toLowerCase().includes(q))
          .map((it) => ({
            id: it.id,
            folder_id: it.folder_id,
            folder_name: it.folder_name,
            title: it.title,
            snippet: it.content.replace(/\s+/g, ' ').slice(0, 120),
            kind: it.kind,
            origin: it.origin,
            source: it.source,
            created_at: it.created_at,
            updated_at: it.updated_at,
            copied_at: it.copied_at,
            pinned_at: it.pinned_at
          }));
        this.sendLine({
          type: 'response',
          request_id,
          ok: true,
          result: { items: hits }
        });
        break;
      }

      case 'list_filters':
        this.sendLine({
          type: 'response',
          request_id,
          ok: true,
          result: {
            sources: [this.currentSource],
            classification_enabled: false,
            comments_enabled: false,
            categories: []
          }
        });
        break;

      default:
        this.sendLine({
          type: 'response',
          request_id,
          ok: false,
          error: { code: 'INVALID_REQUEST', message: `Unknown method '${method}'` }
        });
    }
  }

  public kill(signal?: string): boolean {
    this.killed = true;
    this.exitCode = 0;
    this.emit('exit', 0, signal || 'SIGTERM');
    return true;
  }
}

export function createMockSpawnFn(mockProc: MockBridgeProcess) {
  return (_cmd: string, _args: string[]): ChildProcess => {
    return mockProc as unknown as ChildProcess;
  };
}
