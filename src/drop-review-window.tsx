import { invoke } from '@tauri-apps/api/core';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { File, Folder, Upload } from 'lucide-react';
import { dropReviewCopy, type DropAction, type DropReview, type DropRow } from './drop-review';

const allowed = (row: DropRow, action: DropAction) => action !== 'replace' || row.status === 'existingFile';

export default function DropReviewWindow() {
  const [review, setReview] = useState<DropReview>();
  const [excluded, setExcluded] = useState(new Set<number>());
  const [actions, setActions] = useState(new Map<number, DropAction>());
  const [error, setError] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const submittingRef = useRef(false);
  const master = useRef<HTMLInputElement>(null);
  const text = dropReviewCopy[review?.language ?? 'ja'];
  const rows = review?.rows ?? [];
  const selected = rows.length - excluded.size;
  const actionFor = (row: DropRow): DropAction => row.status === 'new' ? 'send' : actions.get(row.id) ?? 'skip';
  const uploadCount = rows.filter(row => !excluded.has(row.id) && actionFor(row) !== 'skip').length;
  const partial = selected > 0 && selected < rows.length;

  useEffect(() => {
    let disposed = false;
    void invoke<DropReview>('drop_review_load').then(data => {
      if (!disposed) setReview(data);
    }).catch(reason => {
      if (!disposed) setError(String(reason));
    });
    return () => { disposed = true; };
  }, []);

  useLayoutEffect(() => {
    if (master.current) master.current.indeterminate = partial;
  }, [partial]);

  const close = useCallback(async () => {
    try { await getCurrentWebviewWindow().close(); }
    catch (reason) { setError(String(reason)); }
  }, []);

  useEffect(() => {
    function onEscape(event: KeyboardEvent) {
      if (event.key === 'Escape' && !submittingRef.current && !event.defaultPrevented) {
        event.preventDefault();
        void close();
      }
    }
    window.addEventListener('keydown', onEscape);
    return () => window.removeEventListener('keydown', onEscape);
  }, [close]);

  async function submit() {
    if (!uploadCount || submittingRef.current) return;
    submittingRef.current = true;
    setSubmitting(true);
    setError('');
    try {
      const decisions = rows.filter(row => !excluded.has(row.id)).map(row => ({ id: row.id, action: actionFor(row) }));
      await invoke('drop_review_submit', { decisions });
    } catch (reason) {
      setError(String(reason));
      submittingRef.current = false;
      setSubmitting(false);
      return;
    }
    await close();
  }

  function applyBulk(action: DropAction) {
    setActions(current => {
      const next = new Map(current);
      for (const row of rows) {
        if (row.status === 'new' || excluded.has(row.id)) continue;
        next.set(row.id, allowed(row, action) ? action : 'skip');
      }
      return next;
    });
  }

  return <main className="drop-review-window">
    <header className="drop-review-header">
      <h1>{text.title}</h1>
      {review && <p title={review.destination}>{text.destination} · {review.destination}</p>}
    </header>
    {review && <div className="drop-review-bulk">
      <label htmlFor="bulk-drop-action">{text.apply}</label>
      <select id="bulk-drop-action" value="" disabled={submitting || !rows.some(row => !excluded.has(row.id) && row.status !== 'new')} onChange={event => applyBulk(event.target.value as DropAction)}>
        <option value="" disabled>—</option>
        <option value="replace">{text.replace}</option>
        <option value="keepBoth">{text.keepBoth}</option>
        <option value="skip">{text.skip}</option>
      </select>
    </div>}
    <div className="drop-review-list">
      {review && <table>
        <thead><tr>
          <th scope="col"><input ref={master} type="checkbox" aria-label={text.all} title={text.all} checked={selected === rows.length} disabled={submitting}
            onChange={() => setExcluded(selected === rows.length ? new Set(rows.map(row => row.id)) : new Set())}/></th>
          <th scope="col">{text.name}</th><th scope="col">{text.action}</th>
        </tr></thead>
        <tbody>{rows.map(row => {
          const action = actionFor(row);
          const included = !excluded.has(row.id);
          const Icon = row.isDirectory ? Folder : File;
          return <tr key={row.id}>
            <td><input type="checkbox" checked={included} disabled={submitting} aria-label={`${text.selection} · ${row.name}${row.sourceHint ? ` · ${row.sourceHint}` : ''}`} onChange={() => setExcluded(current => {
              const next = new Set(current);
              if (included) next.add(row.id); else next.delete(row.id);
              return next;
            })}/></td>
            <td><div className="drop-review-name"><Icon size={15} aria-hidden="true"/><div>
              <span>{row.name}</span>
              {row.sourceHint && <small>{row.sourceHint}</small>}
              <small>{action === 'keepBoth' ? row.alternateName : text[row.status]}</small>
            </div></div></td>
            <td>{row.status === 'new' ? <span>{included ? text.send : text.skip}</span> : <select value={action} disabled={!included || submitting} aria-label={`${text.action} · ${row.name}`} onChange={event => {
              const choice = event.target.value as DropAction;
              setActions(current => new Map(current).set(row.id, choice));
            }}>
              <option value="skip">{text.skip}</option>
              {allowed(row, 'replace') && <option value="replace">{text.replace}</option>}
              <option value="keepBoth">{text.keepBoth}</option>
            </select>}</td>
          </tr>;
        })}</tbody>
      </table>}
    </div>
    {error && <p className="error-banner" role="alert">{error}</p>}
    <footer className="drop-review-footer">
      <span role="status">{review && text.chosen.replace('{{count}}', String(uploadCount))}</span>
      <button type="button" onClick={() => void close()} disabled={submitting}>{text.cancel}</button>
      <button type="button" className="primary" onClick={() => void submit()} disabled={!uploadCount || submitting}><Upload size={15}/>{text.upload}</button>
    </footer>
  </main>;
}
