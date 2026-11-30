import { test, describe, beforeEach, afterEach } from 'node:test';
import * as assert from 'node:assert';
import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import { mockState } from './mockVscode';
import * as vscode from 'vscode';
import { activate, deactivate } from '../src/extension';
import { NoteNode } from '../src/treeDataProvider';

describe('Extension Activation & Commands', () => {
  const dummyContext: any = {
    subscriptions: []
  };
  let tmpDir: string;
  let mockBridgeBin: string;

  beforeEach(() => {
    mockState.reset();
    tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'gcn-ext-test-'));
    mockBridgeBin = path.join(tmpDir, 'mock-gcn');
    const script = `#!/usr/bin/env node
const readline = require('readline');
let title = 'Initial Note';
let folderId = 1;
let pinnedAt = 1234;
let rev = 'rev_1';
const rl = readline.createInterface({ input: process.stdin });
rl.on('line', (line) => {
  const req = JSON.parse(line);
  const { request_id, method, params } = req;
  if (method === 'list_folders') {
    console.log(JSON.stringify({ type: 'response', request_id, ok: true, result: { folders: [
      { id: 1, name: 'Notes', item_count: 1, position: 1 },
      { id: 2, name: 'Work', item_count: 0, position: 2 }
    ] } }));
  } else if (method === 'read_item') {
    console.log(JSON.stringify({ type: 'response', request_id, ok: true, result: {
      id: 42, folder_id: folderId, title, content: 'Body', updated_at: 1000, created_at: 900, pinned_at: pinnedAt, revision: rev
    } }));
  } else if (method === 'rename_item') {
    title = params.title;
    rev = 'rev_2';
    console.log(JSON.stringify({ type: 'response', request_id, ok: true, result: {
      id: 42, folder_id: folderId, title, revision: rev, updated_at: 1001
    } }));
  } else if (method === 'move_item') {
    folderId = params.folder_id;
    pinnedAt = 0;
    rev = 'rev_3';
    console.log(JSON.stringify({ type: 'response', request_id, ok: true, result: {
      id: 42, folder_id: folderId, pinned_at: pinnedAt, revision: rev, updated_at: 1002
    } }));
  } else if (method === 'search_items') {
    const q = (params.query || '').toLowerCase();
    const match = !q || title.toLowerCase().includes(q) || 'body'.includes(q);
    console.log(JSON.stringify({ type: 'response', request_id, ok: true, result: {
      items: match ? [{
        id: 42, folder_id: folderId, folder_name: folderId === 1 ? 'Notes' : 'Work',
        title, snippet: 'Body', kind: 'text', origin: 'manual', source: '',
        created_at: 900, updated_at: 1000, copied_at: 1000, pinned_at: pinnedAt
      }] : []
    } }));
  }
});
`;
    fs.writeFileSync(mockBridgeBin, script, { mode: 0o755 });
    mockState.configs.set('gnomeClipNotes.bridgePath', mockBridgeBin);
  });

  afterEach(() => {
    deactivate();
    fs.rmSync(tmpDir, { recursive: true, force: true });
  });

  test('activate registers commands and tree view', () => {
    activate(dummyContext);

    assert.ok(mockState.registeredCommands.has('gnomeClipNotes.newNote'));
    assert.ok(mockState.registeredCommands.has('gnomeClipNotes.searchNotes'));
    assert.ok(mockState.registeredCommands.has('gnomeClipNotes.refresh'));
    assert.ok(mockState.registeredCommands.has('gnomeClipNotes.openNote'));
    assert.ok(mockState.registeredCommands.has('gnomeClipNotes.renameNote'));
    assert.ok(mockState.registeredCommands.has('gnomeClipNotes.moveNote'));
    assert.ok(mockState.registeredCommands.has('gnomeClipNotes.clearCache'));

    assert.ok(dummyContext.subscriptions.length > 0);
  });

  test('newNote opens a local RAM draft when title is provided', async () => {
    activate(dummyContext);
    mockState.inputBoxQueue.push('Quick Idea');

    await vscode.commands.executeCommand('gnomeClipNotes.newNote');

    assert.ok(mockState.activeTextEditor);
    const openedPath = mockState.activeTextEditor.document.uri.fsPath;
    assert.ok(openedPath.includes('Quick_Idea.md'));
    assert.strictEqual(fs.readFileSync(openedPath, 'utf-8'), '');
  });

  test('renameNote and moveNote execute against bridge and ask confirmation for pinned note', async () => {
    activate(dummyContext);
    await vscode.commands.executeCommand('gnomeClipNotes.openNote', 42);

    mockState.inputBoxQueue.push('Renamed From Palette');
    await vscode.commands.executeCommand('gnomeClipNotes.renameNote');

    const noteNode = new NoteNode({
      id: 42,
      folder_id: 1,
      title: 'Renamed From Palette',
      updated_at: 1001,
      created_at: 900,
      pinned_at: 1234,
      revision: 'rev_2'
    });
    mockState.warningResponses.set('unpin it', 'Move');
    mockState.quickPickSelector = (items) => items.find((i) => i.folderId === 2);

    await vscode.commands.executeCommand('gnomeClipNotes.moveNote', noteNode);

    assert.ok(mockState.warningMessages.some((m) => m.includes('unpin it')));
    assert.strictEqual(mockState.errorMessages.length, 0);
  });

  test('searchNotes populates QuickPick and opens selected note', async () => {
    activate(dummyContext);

    await vscode.commands.executeCommand('gnomeClipNotes.searchNotes');
    await new Promise((r) => setTimeout(r, 80));

    assert.strictEqual(mockState.activeQuickPicks.length, 1);
    const qp = mockState.activeQuickPicks[0];
    assert.strictEqual(qp.items.length, 1);
    assert.strictEqual(qp.items[0].itemId, 42);
    assert.strictEqual(qp.items[0].alwaysShow, true);

    qp.selectedItems = [qp.items[0]];
    qp.fireAccept();
    await new Promise((r) => setTimeout(r, 50));
    assert.ok(mockState.activeTextEditor?.document.uri.fsPath.includes('42_'));
  });

  test('gnomeClipNotes.clearCache command executes cleanly', async () => {
    activate(dummyContext);

    await vscode.commands.executeCommand('gnomeClipNotes.clearCache');

    assert.ok(
      mockState.infoMessages.some((msg) =>
        msg.includes('GnomeClipNotes cache cleared successfully')
      )
    );
  });

  test('deactivate cleans up resources without errors', () => {
    activate(dummyContext);
    assert.doesNotThrow(() => {
      deactivate();
    });
  });
});
