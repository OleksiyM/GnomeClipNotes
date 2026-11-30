import * as vscode from 'vscode';
import { BridgeClient } from './bridgeClient';
import { ProjectionManager } from './projectionManager';
import { GnomeClipNotesTreeDataProvider, NoteNode } from './treeDataProvider';
import { BridgeError, ConnectionMode, SearchItemResult } from './types';

let bridgeClient: BridgeClient | null = null;
let projectionManager: ProjectionManager | null = null;
let treeDataProvider: GnomeClipNotesTreeDataProvider | null = null;

interface SearchQuickPickItem extends vscode.QuickPickItem {
  itemId: number;
  folderId: number;
  rawTitle: string;
  pinnedAt: number;
}

function readConnectionSettings() {
  const config = vscode.workspace.getConfiguration('gnomeClipNotes');
  const rawMode = config.get<string>('connectionMode', 'local');
  const connectionMode: ConnectionMode = rawMode === 'ssh' ? 'ssh' : 'local';
  return {
    connectionMode,
    bridgePath: config.get<string>('bridgePath', 'gnome-clip-notes'),
    sshHost: config.get<string>('sshHost', ''),
    remoteBridgePath: config.get<string>('remoteBridgePath', ''),
    debounceMs: config.get<number>('debounceMs', 250)
  };
}

function formatBridgeFailure(action: string, err: any): string {
  if (
    err instanceof BridgeError &&
    err.code === 'INVALID_REQUEST' &&
    typeof err.message === 'string' &&
    err.message.includes('Unknown method')
  ) {
    return `Failed to ${action}: connected gnome-clip-notes bridge does not support this command yet. Update GnomeClipNotes on the host.`;
  }
  return `Failed to ${action}: ${err?.message || String(err)}`;
}

async function listNotesViaSearchOrFolders(
  client: BridgeClient,
  query: string,
  limit = 50
): Promise<SearchItemResult[]> {
  try {
    return await client.searchItems({
      query,
      include_history: false,
      limit
    });
  } catch (err: any) {
    if (
      err instanceof BridgeError &&
      err.code === 'INVALID_REQUEST' &&
      err.message.includes('Unknown method')
    ) {
      const folders = await client.listFolders(false);
      const q = query.trim().toLowerCase();
      const all = await Promise.all(
        folders.map(async (f) => {
          const items = await client.listItems(f.id);
          return items
            .filter((it) => !q || (it.title || '').toLowerCase().includes(q))
            .map((it) => ({
              id: it.id,
              folder_id: f.id,
              folder_name: f.name,
              title: it.title,
              snippet: '',
              kind: 'text',
              origin: 'manual',
              source: '',
              created_at: it.created_at,
              updated_at: it.updated_at,
              copied_at: it.updated_at,
              pinned_at: it.pinned_at ?? 0
            }));
        })
      );
      return all.flat().slice(0, limit);
    }
    throw err;
  }
}

async function resolveTargetNoteId(
  client: BridgeClient,
  projection: ProjectionManager | null,
  target: number | NoteNode | undefined,
  placeHolder: string
): Promise<{ id: number; title?: string; folderId?: number; pinnedAt?: number } | undefined> {
  if (typeof target === 'number') {
    return { id: target };
  }
  if (target instanceof NoteNode) {
    return {
      id: target.item.id,
      title: target.item.title,
      folderId: target.item.folder_id,
      pinnedAt: target.item.pinned_at ?? 0
    };
  }

  const activePath = vscode.window.activeTextEditor?.document.uri.fsPath;
  if (activePath && projection) {
    const activeId = projection.getNoteIdForFilePath(activePath);
    if (activeId !== undefined) {
      const tracked = projection.getTrackedNote(activeId);
      return {
        id: activeId,
        title: tracked?.title,
        folderId: tracked?.folderId
      };
    }
  }

  const notes = await listNotesViaSearchOrFolders(client, '', 100);
  if (notes.length === 0) {
    vscode.window.showInformationMessage('No notes found in GnomeClipNotes.');
    return undefined;
  }

  const picked = await vscode.window.showQuickPick<SearchQuickPickItem>(
    notes.map((it) => ({
      label: `${it.pinned_at > 0 ? '$(pinned) ' : ''}${it.title || `Note #${it.id}`}`,
      description: `$(folder) ${it.folder_name}`,
      detail: it.snippet || undefined,
      itemId: it.id,
      folderId: it.folder_id,
      rawTitle: it.title,
      pinnedAt: it.pinned_at
    })),
    { placeHolder }
  );

  if (!picked) {
    return undefined;
  }
  return {
    id: picked.itemId,
    title: picked.rawTitle,
    folderId: picked.folderId,
    pinnedAt: picked.pinnedAt
  };
}

export function activate(context: vscode.ExtensionContext): void {
  const settings = readConnectionSettings();

  bridgeClient = new BridgeClient({
    connectionMode: settings.connectionMode,
    bridgePath: settings.bridgePath,
    sshHost: settings.sshHost,
    remoteBridgePath: settings.remoteBridgePath
  });

  projectionManager = new ProjectionManager(bridgeClient, {
    debounceMs: settings.debounceMs,
    onNoteCreated: () => {
      treeDataProvider?.refresh();
    }
  });
  projectionManager.activate(context);

  treeDataProvider = new GnomeClipNotesTreeDataProvider(bridgeClient);

  const treeView = vscode.window.createTreeView('gnomeClipNotesFolders', {
    treeDataProvider,
    showCollapseAll: true
  });
  context.subscriptions.push(treeView);

  const refreshCommand = vscode.commands.registerCommand(
    'gnomeClipNotes.refresh',
    () => {
      treeDataProvider?.refresh();
    }
  );
  context.subscriptions.push(refreshCommand);

  const newNoteCommand = vscode.commands.registerCommand(
    'gnomeClipNotes.newNote',
    async () => {
      if (!projectionManager) {
        return;
      }
      const rawTitle = await vscode.window.showInputBox({
        prompt: 'New note title (optional)',
        placeHolder: 'Leave empty for an untitled note — saved to Notes on first non-empty save'
      });
      if (rawTitle === undefined) {
        return;
      }
      try {
        await projectionManager.createDraftNote(rawTitle);
      } catch (err: any) {
        vscode.window.showErrorMessage(`Failed to create note draft: ${err?.message || String(err)}`);
      }
    }
  );
  context.subscriptions.push(newNoteCommand);

  const searchNotesCommand = vscode.commands.registerCommand(
    'gnomeClipNotes.searchNotes',
    async () => {
      if (!bridgeClient || !projectionManager) {
        return;
      }
      const client = bridgeClient;
      const projection = projectionManager;
      const quickPick = vscode.window.createQuickPick<SearchQuickPickItem>();
      quickPick.placeholder = 'Search notes in GnomeClipNotes...';
      quickPick.matchOnDescription = true;
      quickPick.matchOnDetail = true;

      let seq = 0;
      let timer: NodeJS.Timeout | undefined;
      let disposed = false;

      const runSearch = async (queryText: string) => {
        const currentSeq = ++seq;
        quickPick.busy = true;
        try {
          const hits = await listNotesViaSearchOrFolders(client, queryText, 50);
          if (disposed || currentSeq !== seq) {
            return;
          }
          quickPick.items = hits.map((it) => ({
            label: `${it.pinned_at > 0 ? '$(pinned) ' : ''}${it.title || `Note #${it.id}`}`,
            description: `$(folder) ${it.folder_name}`,
            detail: it.snippet || undefined,
            alwaysShow: true,
            itemId: it.id,
            folderId: it.folder_id,
            rawTitle: it.title,
            pinnedAt: it.pinned_at
          }));
        } catch (err: any) {
          if (!disposed && currentSeq === seq) {
            vscode.window.showErrorMessage(formatBridgeFailure('search notes', err));
            quickPick.hide();
          }
        } finally {
          if (!disposed && currentSeq === seq) {
            quickPick.busy = false;
          }
        }
      };

      quickPick.onDidChangeValue((value) => {
        if (timer) {
          clearTimeout(timer);
        }
        timer = setTimeout(() => {
          void runSearch(value);
        }, 200);
      });

      quickPick.onDidAccept(async () => {
        const selected = quickPick.selectedItems[0];
        quickPick.hide();
        if (selected) {
          try {
            await projection.openNote(selected.itemId);
          } catch (err: any) {
            vscode.window.showErrorMessage(`Failed to open note #${selected.itemId}: ${err?.message || String(err)}`);
          }
        }
      });

      quickPick.onDidHide(() => {
        disposed = true;
        if (timer) {
          clearTimeout(timer);
        }
        quickPick.dispose();
      });

      quickPick.show();
      void runSearch('');
    }
  );
  context.subscriptions.push(searchNotesCommand);

  const openNoteCommand = vscode.commands.registerCommand(
    'gnomeClipNotes.openNote',
    async (target?: number | NoteNode) => {
      let noteId: number | undefined;
      if (typeof target === 'number') {
        noteId = target;
      } else if (target instanceof NoteNode) {
        noteId = target.item.id;
      }

      if (noteId === undefined) {
        try {
          if (!bridgeClient) {
            return;
          }
          const notes = await listNotesViaSearchOrFolders(bridgeClient, '', 100);
          if (notes.length === 0) {
            vscode.window.showInformationMessage('No notes found in GnomeClipNotes.');
            return;
          }
          const picked = await vscode.window.showQuickPick(
            notes.map((it) => ({
              label: it.title || `Note #${it.id}`,
              description: `Folder: ${it.folder_name}`,
              id: it.id
            })),
            { placeHolder: 'Select a note to open' }
          );
          if (picked) {
            noteId = picked.id;
          } else {
            return;
          }
        } catch (err: any) {
          vscode.window.showErrorMessage(`Failed to list notes: ${err?.message || String(err)}`);
          return;
        }
      }

      try {
        await projectionManager?.openNote(noteId);
      } catch (err: any) {
        vscode.window.showErrorMessage(`Failed to open note #${noteId}: ${err?.message || String(err)}`);
      }
    }
  );
  context.subscriptions.push(openNoteCommand);

  const renameNoteCommand = vscode.commands.registerCommand(
    'gnomeClipNotes.renameNote',
    async (target?: number | NoteNode) => {
      if (!bridgeClient) {
        return;
      }
      try {
        const resolved = await resolveTargetNoteId(
          bridgeClient,
          projectionManager,
          target,
          'Select a note to rename'
        );
        if (!resolved) {
          return;
        }

        let currentTitle = resolved.title;
        if (currentTitle === undefined) {
          const item = await bridgeClient.readItem(resolved.id);
          currentTitle = item.title;
        }

        const newTitle = await vscode.window.showInputBox({
          prompt: 'Rename note (leave empty to clear title)',
          value: currentTitle
        });
        if (newTitle === undefined) {
          return;
        }
        const trimmed = newTitle.trim();
        if (trimmed === currentTitle.trim()) {
          return;
        }

        const res = await bridgeClient.renameItem(resolved.id, trimmed);
        projectionManager?.applyMetadataUpdate(resolved.id, {
          title: res.title,
          folderId: res.folder_id,
          revision: res.revision,
          updatedAt: res.updated_at
        });
        treeDataProvider?.refresh();
      } catch (err: any) {
        vscode.window.showErrorMessage(formatBridgeFailure('rename note', err));
      }
    }
  );
  context.subscriptions.push(renameNoteCommand);

  const moveNoteCommand = vscode.commands.registerCommand(
    'gnomeClipNotes.moveNote',
    async (target?: number | NoteNode) => {
      if (!bridgeClient) {
        return;
      }
      try {
        const resolved = await resolveTargetNoteId(
          bridgeClient,
          projectionManager,
          target,
          'Select a note to move'
        );
        if (!resolved) {
          return;
        }

        let currentFolderId = resolved.folderId;
        let pinnedAt = resolved.pinnedAt;
        if (currentFolderId === undefined || pinnedAt === undefined) {
          const item = await bridgeClient.readItem(resolved.id);
          currentFolderId = item.folder_id;
          pinnedAt = item.pinned_at ?? 0;
        }

        const folders = await bridgeClient.listFolders(false);
        const targetFolders = folders.filter((f) => f.id !== currentFolderId);
        if (targetFolders.length === 0) {
          vscode.window.showInformationMessage('No other folders available to move this note into.');
          return;
        }

        const pickedFolder = await vscode.window.showQuickPick(
          targetFolders.map((f) => ({
            label: `$(folder) ${f.name}`,
            description: `(${f.item_count})`,
            folderId: f.id
          })),
          { placeHolder: 'Move note to folder' }
        );
        if (!pickedFolder) {
          return;
        }

        if (pinnedAt > 0) {
          const confirm = await vscode.window.showWarningMessage(
            'Moving a pinned note to another folder will unpin it.',
            'Move',
            'Cancel'
          );
          if (confirm !== 'Move') {
            return;
          }
        }

        const res = await bridgeClient.moveItem(resolved.id, pickedFolder.folderId);
        projectionManager?.applyMetadataUpdate(resolved.id, {
          folderId: res.folder_id,
          revision: res.revision,
          updatedAt: res.updated_at
        });
        treeDataProvider?.refresh();
      } catch (err: any) {
        vscode.window.showErrorMessage(formatBridgeFailure('move note', err));
      }
    }
  );
  context.subscriptions.push(moveNoteCommand);

  const clearCacheCommand = vscode.commands.registerCommand(
    'gnomeClipNotes.clearCache',
    () => {
      projectionManager?.clearCache();
      vscode.window.showInformationMessage('GnomeClipNotes cache cleared successfully.');
    }
  );
  context.subscriptions.push(clearCacheCommand);

  const configListener = vscode.workspace.onDidChangeConfiguration((e) => {
    if (
      e.affectsConfiguration('gnomeClipNotes.connectionMode') ||
      e.affectsConfiguration('gnomeClipNotes.bridgePath') ||
      e.affectsConfiguration('gnomeClipNotes.sshHost') ||
      e.affectsConfiguration('gnomeClipNotes.remoteBridgePath')
    ) {
      const next = readConnectionSettings();
      bridgeClient?.setConnectionConfig({
        connectionMode: next.connectionMode,
        bridgePath: next.bridgePath,
        sshHost: next.sshHost,
        remoteBridgePath: next.remoteBridgePath
      });
      treeDataProvider?.refresh();
    }
    if (e.affectsConfiguration('gnomeClipNotes.debounceMs')) {
      const next = readConnectionSettings();
      projectionManager?.setDebounceMs(next.debounceMs);
    }
  });
  context.subscriptions.push(configListener);
}

export function deactivate(): void {
  try {
    projectionManager?.deactivate();
  } catch (err) {
    console.error('Error during projectionManager deactivation:', err);
  } finally {
    projectionManager = null;
  }

  try {
    bridgeClient?.dispose();
  } catch (err) {
    console.error('Error during bridgeClient disposal:', err);
  } finally {
    bridgeClient = null;
  }

  treeDataProvider = null;
}
