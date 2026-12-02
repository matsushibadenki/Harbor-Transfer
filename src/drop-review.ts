export type DropAction = 'send' | 'replace' | 'keepBoth' | 'skip';
export type DropStatus = 'new' | 'existingFile' | 'otherConflict';
export type DropRow = { id: number; name: string; status: DropStatus; alternateName: string; isDirectory: boolean; sourceHint?: string | null };
export type DropDecision = { id: number; action: DropAction };
export type DropLanguage = 'ja' | 'en' | 'zh-CN';
export type DropReview = { language: DropLanguage; destination: string; rows: DropRow[] };
export type DropSource = { localPath: string; name: string; isDirectory: boolean };
type RemoteItem = { name: string; file_type: 'File' | 'Directory' | 'Symlink'; path_component?: string; download_name?: string; size: number; modified?: string };

export const dropReviewCopy = {
  ja: { title: 'アップロードの確認', all: 'すべてを選択', name: 'ファイル名', action: '同名項目の処理', apply: '選択した同名項目に適用', send: '送信', replace: '置き換え', keepBoth: '別名で送信', skip: 'スキップ', cancel: 'キャンセル', upload: 'アップロード', chosen: '送信 {{count}} 件', selection: '送信対象', otherConflict: '同名項目あり・別名のみ可', new: '新規', existingFile: '同名ファイルあり', changed: '送信先の項目が変更されました。もう一度ドロップしてください。', destination: '送信先' },
  en: { title: 'Review Upload', all: 'Select all', name: 'File name', action: 'Conflict action', apply: 'Apply to selected conflicts', send: 'Send', replace: 'Replace', keepBoth: 'Keep both', skip: 'Skip', cancel: 'Cancel', upload: 'Upload', chosen: '{{count}} to upload', selection: 'Include', otherConflict: 'Name conflict · keep both only', new: 'New', existingFile: 'File already exists', changed: 'An item at the destination changed. Drop the files again to review it.', destination: 'Destination' },
  'zh-CN': { title: '确认上传', all: '全选', name: '文件名', action: '冲突处理', apply: '应用于已选中的冲突项', send: '上传', replace: '替换', keepBoth: '保留两者', skip: '跳过', cancel: '取消', upload: '上传', chosen: '将上传 {{count}} 项', selection: '包含', otherConflict: '名称冲突 · 仅可另存', new: '新建', existingFile: '同名文件已存在', changed: '目标位置的项目已发生变化。请重新拖放以确认。', destination: '目标位置' },
} as const;

const nameKey = (name: string) => name.normalize('NFC').toLowerCase();

function indexRemoteItems(items: RemoteItem[]) {
  const byName = new Map<string, RemoteItem[]>();
  for (const item of items) {
    const key = nameKey(item.name);
    const matches = byName.get(key);
    if (matches) matches.push(item);
    else byName.set(key, [item]);
  }
  return byName;
}

export function planDrop(sources: DropSource[], remoteItems: RemoteItem[]) {
  const existing = indexRemoteItems(remoteItems);
  const counts = new Map<string, number>();
  for (const { name } of sources) {
    const key = nameKey(name);
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  const reserved = new Set([...existing.keys(), ...counts.keys()]);
  const seen = new Set<string>();
  return sources.map((source, id) => {
    const key = nameKey(source.name);
    const collisions = existing.get(key) ?? [];
    const repeated = seen.has(key);
    seen.add(key);
    const target = collisions[0];
    let status: DropStatus = 'otherConflict';
    if (!repeated && collisions.length === 0) status = 'new';
    if (!repeated && collisions.length === 1 && !source.isDirectory
        && target.file_type === 'File' && target.name === source.name && !target.download_name) {
      status = 'existingFile';
    }
    let alternateName = '';
    if (status !== 'new') {
      const dot = source.isDirectory ? -1 : source.name.lastIndexOf('.');
      const stem = dot > 0 ? source.name.slice(0, dot) : source.name;
      const extension = dot > 0 ? source.name.slice(dot) : '';
      let suffix = 2;
      do { alternateName = `${stem} (${suffix++})${extension}`; } while (reserved.has(nameKey(alternateName)));
      reserved.add(nameKey(alternateName));
    }
    const sourceHint = (counts.get(key) ?? 0) > 1 ? source.localPath.slice(0, source.localPath.lastIndexOf('/')) || '/' : undefined;
    const row: DropRow = { id, name: source.name, isDirectory: source.isDirectory, status, alternateName, sourceHint };
    return { source, row, target };
  });
}

export function resolveDrop(plan: ReturnType<typeof planDrop>, decision: DropDecision, freshItems: RemoteItem[]) {
  const item = plan[decision.id];
  const { action } = decision;
  if (!item || action === 'skip') return null;
  const { source, row, target } = item;
  const name = action === 'keepBoth' ? row.alternateName : row.name;
  const key = nameKey(name);
  const matches = freshItems.filter(entry => nameKey(entry.name) === key);
  const current = matches[0];
  const unchanged = action === 'replace'
    ? row.status === 'existingFile' && matches.length === 1 && current.name === target?.name
      && current.file_type === 'File' && !current.download_name && current.path_component === target.path_component
      && current.size === target.size && current.modified === target.modified
    : matches.length === 0;
  return { source, name, action, unchanged };
}
