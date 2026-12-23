import React, { useState } from 'react';
import { createRoot } from 'react-dom/client';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { open } from '@tauri-apps/plugin-dialog';
import './style.css';

type Report = { name: string; files: number; framework: string; warnings: string[]; features: string[] };
function App() {
  const [mode, setMode] = useState<'folder' | 'url'>('folder');
  const [sourceUrl, setSourceUrl] = useState('');
  const [downloadFolder, setDownloadFolder] = useState('');
  const [path, setPath] = useState('');
  const [report, setReport] = useState<Report | null>(null);
  const [busy, setBusy] = useState(false);
  const [logs, setLogs] = useState<string[]>([]);
  const [result, setResult] = useState('');
  const [error, setError] = useState('');
  async function chooseDownloadFolder() {
    try {
      const selected = await open({ directory: true, multiple: false });
      if (typeof selected === 'string') setDownloadFolder(selected);
    } catch (e) { setError(String(e)); }
  }
  async function fetchSource() {
    setBusy(true); setError(''); setReport(null); setResult(''); setPath(''); setLogs([]);
    try {
      const downloaded = await invoke<string>('fetch_source', { url: sourceUrl.trim(), parent: downloadFolder });
      setPath(downloaded);
      setReport(await invoke<Report>('analyze', { path: downloaded }));
    } catch (e) { setError(String(e)); } finally { setBusy(false); }
  }
  async function select() {
    try {
      const selected = await open({ directory: true, multiple: false });
      if (typeof selected !== 'string') return;
      setPath(selected); setReport(null); setResult(''); setError(''); setLogs([]); setBusy(true);
      const info = await invoke<Report>('analyze', { path: selected });
      setReport(info);
    } catch (e) { setError(String(e)); } finally { setBusy(false); }
  }
  async function start() {
    setBusy(true); setError(''); setResult(''); setLogs([]);
    let stop: (() => void) | undefined;
    try {
      stop = await listen<string>('conversion-progress', e => setLogs(old => [...old, e.payload]));
      setResult(await invoke<string>('convert', { path }));
    } catch (e) { setError(String(e)); } finally { stop?.(); setBusy(false); }
  }
  return <main>
    <header><span className="eyebrow">DESKTOP MIGRATION TOOL</span><h1>Electron → Tauri 2</h1><p>Analyze an Electron project and generate a new Tauri workspace.</p></header>
    <section><h2>01 / Select project</h2><p>Choose a local project or download a public Git repository.</p>
      <div className="source-options">
        <button disabled={busy} aria-pressed={mode === 'folder'} onClick={() => { setMode('folder'); setReport(null); setPath(''); setResult(''); setError(''); }}>Local folder</button>
        <button disabled={busy} aria-pressed={mode === 'url'} onClick={() => { setMode('url'); setReport(null); setPath(''); setResult(''); setError(''); }}>Git URL</button>
      </div>
      {mode === 'folder' ? <button disabled={busy} onClick={select}>Select folder</button> : <>
        <label htmlFor="source-url">Repository HTTPS URL</label>
        <input id="source-url" type="url" placeholder="https://github.com/owner/project" value={sourceUrl}
          disabled={busy} onChange={e => { setSourceUrl(e.target.value); setReport(null); setPath(''); setResult(''); }} />
        <button disabled={busy} onClick={chooseDownloadFolder}>Choose download folder</button>
        {downloadFolder && <div className="path">{downloadFolder}</div>}
        <button disabled={busy || !sourceUrl.trim() || !downloadFolder} onClick={fetchSource}>Download and analyze</button>
        <p>Requires Git on PATH. GitHub, GitLab, Bitbucket and other HTTPS Git servers are supported.</p>
      </>}
      {path && <div className="path">{path}</div>}
    </section>
    {report && <section><h2>02 / Compatibility</h2><div className="stats"><span>{report.name}</span><span>{report.framework}</span><span>{report.files} files</span></div>
      {report.features.length > 0 && <p>Detected: {report.features.join(', ')}</p>}
      {report.warnings.length > 0 ? <ul>{report.warnings.map((w, i) => <li key={i}>{w}</li>)}</ul> : <p>No migration warnings detected.</p>}
      <button disabled={busy} onClick={start}>Start conversion</button>
    </section>}
    {(busy || logs.length > 0 || result || error) && <section aria-live="polite"><h2>03 / Activity</h2>
      {busy && <p>Working…</p>}{logs.map((l, i) => <div className="log" key={i}>{l}</div>)}
      {result && <><p className="success">Generated: {result}</p><button onClick={() => invoke("open_directory", { path: result }).catch(e => setError(String(e)))}>Open output folder</button></>}{error && <p className="error">{error}</p>}
    </section>}
  </main>;
}
createRoot(document.getElementById('root')!).render(<App />);
