import React, { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { open } from '@tauri-apps/plugin-dialog';
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow';
import './style.css';

type Report = { name: string; files: number; framework: string; warnings: string[]; features: string[]; adjustments: string[] };
type IconName = 'folder' | 'link' | 'terminal' | 'arrow' | 'check' | 'alert' | 'chevron' | 'layers' | 'sun' | 'moon' | 'system';
const icons: Record<IconName, ReactNode> = {
  folder: <path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>,
  link: <><path d="M10 13a4 4 0 0 0 6 0l3-3a4 4 0 0 0-6-6l-2 2"/><path d="M14 11a4 4 0 0 0-6 0l-3 3a4 4 0 0 0 6 6l2-2"/></>,
  terminal: <><rect x="3" y="4" width="18" height="16" rx="3"/><path d="m7 9 3 3-3 3m6 0h4"/></>,
  arrow: <path d="M4 12h15m-6-6 6 6-6 6"/>,
  check: <path d="m5 12 4 4L19 6"/>,
  alert: <><circle cx="12" cy="12" r="9"/><path d="M12 7v6m0 3h.01"/></>,
  chevron: <path d="m6 9 6 6 6-6"/>,
  sun: <><circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l2 2m10 10 2 2M19 5l-2 2M7 17l-2 2"/></>,
  moon: <path d="M20 15a8 8 0 0 1-11-11 8.5 8.5 0 1 0 11 11z"/>,
  system: <><rect x="3" y="4" width="18" height="13" rx="2"/><path d="M8 21h8m-4-4v4"/></>,
  layers: <><path d="m12 3 9 5-9 5-9-5 9-5z"/><path d="m3 12 9 5 9-5m-18 4 9 5 9-5"/></>
};
function Icon({ name, size = 20 }: { name: IconName; size?: number }) {
  return <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{icons[name]}</svg>;
}
function Logo() {
  return <svg className="brand-mark" viewBox="0 0 64 64" aria-hidden="true"><rect width="64" height="64" rx="16" fill="#245cff"/><path d="m16 20 12 12-12 12m19 0h12" fill="none" stroke="white" strokeWidth="5" strokeLinecap="round" strokeLinejoin="round"/></svg>;
}
function explainError(error: string): string {
  const e = error.toLowerCase();
  if (e.includes('no electron')) return 'This folder does not look like an Electron project. Choose the folder containing its package.json.';
  if (e.includes('package.json')) return 'We couldn’t read the project settings. Make sure the selected folder contains a valid package.json.';
  if (e.includes('index.html')) return 'This project needs an index.html in its root folder for the current converter.';
  if (e.includes('existing outputs') || e.includes('never overwritten')) return 'A folder with that name already exists. Move or rename it, then try again.';
  if (e.includes('git could not be started')) return 'Git isn’t available. Install Git and make sure it is on your system PATH.';
  if (e.includes('git clone failed') || e.includes('https') || e.includes('repository url')) return 'We couldn’t download that repository. Check the public HTTPS repository link and your connection.';
  if (e.includes('permission') || e.includes('access is denied')) return 'We couldn’t access that folder. Choose a location you can read and write to.';
  return 'We couldn’t finish this step. Check the output console for details, then try again.';
}
type Theme = 'system' | 'light' | 'dark';
function savedTheme(): Theme {
  try {
    const value = localStorage.getItem('etr-theme');
    return value === 'light' || value === 'dark' ? value : 'system';
  } catch { return 'system'; }
}
function App() {
  const [theme, setTheme] = useState<Theme>(savedTheme);
  const [systemDark, setSystemDark] = useState(() => window.matchMedia('(prefers-color-scheme: dark)').matches);
  useEffect(() => {
    const media = window.matchMedia('(prefers-color-scheme: dark)');
    const update = () => setSystemDark(media.matches);
    update();
    media.addEventListener('change', update);
    return () => media.removeEventListener('change', update);
  }, []);
  useLayoutEffect(() => {
    document.documentElement.dataset.theme = theme === 'system' ? (systemDark ? 'dark' : 'light') : theme;
    try { localStorage.setItem('etr-theme', theme); } catch { /* Storage may be unavailable. */ }
  }, [theme, systemDark]);
  const [mode, setMode] = useState<'folder' | 'url'>('folder');
  const [sourceUrl, setSourceUrl] = useState('');
  const [downloadFolder, setDownloadFolder] = useState('');
  const [path, setPath] = useState('');
  const [report, setReport] = useState<Report | null>(null);
  const [activity, setActivity] = useState('');
  const [logs, setLogs] = useState<string[]>([]);
  const [result, setResult] = useState('');
  const [error, setError] = useState('');
  const busy = Boolean(activity);
  const [dragging, setDragging] = useState(false);
  const dropHandler = useRef<(paths: string[]) => void>(() => {});
  dropHandler.current = paths => {
    if (busy) return;
    if (paths.length !== 1) { setError('Drop one project folder at a time.'); return; }
    setMode('folder'); reset();
    void analyze(paths[0]).catch(fail).finally(() => setActivity(''));
  };
  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    try {
      void getCurrentWebviewWindow().onDragDropEvent(({ payload }) => {
        if (payload.type === 'enter' || payload.type === 'over') setDragging(true);
        if (payload.type === 'leave') setDragging(false);
        if (payload.type === 'drop') { setDragging(false); dropHandler.current(payload.paths); }
      }).then(stop => { if (disposed) stop(); else unlisten = stop; }).catch(() => {});
    } catch { /* Desktop window required. */ }
    return () => { disposed = true; unlisten?.(); };
  }, []);
  function log(message: string) { setLogs(old => [...old.slice(-1999), message]); }
  function fail(e: unknown) { const detail = String(e); setError(explainError(detail)); log('Error: ' + detail); }
  function reset() { setReport(null); setPath(''); setResult(''); setError(''); setLogs([]); }
  async function analyze(selected: string) {
    setPath(selected); setActivity('Analyzing project'); log('[tauri::invoke] analyze ' + selected);
    const info = await invoke<Report>('analyze', { path: selected });
    setReport(info);
  }
  async function select() {
    try {
      const selected = await open({ directory: true, multiple: false });
      if (typeof selected !== 'string') return;
      reset(); await analyze(selected);
    } catch (e) { fail(e); } finally { setActivity(''); }
  }
  async function chooseDownloadFolder() {
    try {
      const selected = await open({ directory: true, multiple: false });
      if (typeof selected === 'string') setDownloadFolder(selected);
    } catch (e) { fail(e); }
  }
  async function fetchSource() {
    reset(); setActivity('Downloading repository');
    setLogs(['[tauri::invoke] fetch_source ' + sourceUrl.trim()]);
    let stop: (() => void) | undefined;
    try {
      stop = await listen<string>('conversion-progress', e => log(e.payload));
      const downloaded = await invoke<string>('fetch_source', { url: sourceUrl.trim(), parent: downloadFolder });
      await analyze(downloaded);
    } catch (e) { fail(e); } finally { stop?.(); setActivity(''); }
  }
  async function start() {
    setActivity('Converting project'); setError(''); setResult(''); setLogs(['[tauri::invoke] convert ' + path]);
    let stop: (() => void) | undefined;
    try {
      stop = await listen<string>('conversion-progress', e => log(e.payload));
      const output = await invoke<string>('convert', { path });
      setResult(output);
    } catch (e) { fail(e); } finally { stop?.(); setActivity(''); }
  }
  async function openOutput() {
    try { await invoke('open_directory', { path: result }); } catch (e) { fail(e); }
  }
  const processSteps = activity === 'Converting project'
    ? ['Inspect source', 'Copy frontend', 'Generate Tauri project']
    : activity === 'Downloading repository' ? ['Download repository'] : ['Read project files'];
  const processIndex = activity === 'Converting project'
    ? logs.some(l => l.startsWith('[fs::write]')) ? 2 : logs.some(l => l.startsWith('[fs::copy]')) ? 1 : 0
    : 0;
  const step = result || activity === 'Converting project' ? 3 : report ? 2 : 1;
  return <div className="app">
    <header className="topbar">
      <div className="brand"><Logo/><span>ETR Converter</span><span className="brand-divider"/><span className="brand-context">Workspace</span></div>
      <div className="header-controls">
        <div className="theme-switch" role="group" aria-label="Color theme">
          {(['system', 'light', 'dark'] as const).map(value => <button key={value} type="button" aria-pressed={theme === value} onClick={() => setTheme(value)}>
            <Icon name={value === 'light' ? 'sun' : value === 'dark' ? 'moon' : 'system'} size={16}/>{value[0].toUpperCase() + value.slice(1)}
          </button>)}
        </div>

      </div>
    </header>
    <main className="workspace">
      {dragging && !busy && <div className="drop-overlay" role="status"><Icon name="folder" size={32}/><strong>Drop your project folder</strong><span>Release to analyze the project</span></div>}
      <div className="intro enter">
        <div className="eyebrow"><span className="eyebrow-line"/> CONVERSION WORKSPACE</div>
        <h1>Convert Electron projects</h1>
        <p>Move your desktop frontend into a new Tauri 2 workspace.</p>
      </div>
      <nav className="steps enter" aria-label="Conversion progress">
        {['Select source', 'Review project', 'Convert'].map((label, i) => <div key={label} className={'step ' + (step === i + 1 ? 'current' : step > i + 1 ? 'complete' : '')} aria-current={step === i + 1 ? 'step' : undefined}>
          <span className="step-number">{step > i + 1 ? <Icon name="check" size={15}/> : '0' + (i + 1)}</span><span>{label}</span>
        </div>)}
      </nav>
      <section className="panel enter">
        <div className="panel-heading"><div><h2>Project source</h2><p>Choose where your Electron project is located.</p></div><span className="panel-icon"><Icon name="layers" size={21}/></span></div>
        <div className="source-tabs" aria-label="Source type">
          <button className={mode === 'folder' ? 'tab selected' : 'tab'} aria-pressed={mode === 'folder'} disabled={busy} onClick={() => { setMode('folder'); reset(); }}><Icon name="folder" size={17}/> Local folder</button>
          <button className={mode === 'url' ? 'tab selected' : 'tab'} aria-pressed={mode === 'url'} disabled={busy} onClick={() => { setMode('url'); reset(); }}><Icon name="link" size={17}/> Git URL</button>
        </div>
        {mode === 'folder' ? <div className="source-box">
          <div className="source-icon"><Icon name="folder" size={25}/></div>
          <h3>Select a project folder</h3>
          <p>Drop a folder here or browse for the folder containing package.json.</p>
          <button className="primary" disabled={busy} onClick={select}>Browse folders <Icon name="arrow" size={17}/></button>
        </div> : <div className="url-box">
          <label htmlFor="source-url">Public repository HTTPS URL</label>
          <input id="source-url" type="url" placeholder="https://github.com/owner/project" value={sourceUrl} disabled={busy} onChange={e => { setSourceUrl(e.target.value); reset(); }}/>
          <div className="actions"><button className="secondary" disabled={busy} onClick={chooseDownloadFolder}><Icon name="folder" size={17}/> Choose download folder</button>
            <button className="primary" disabled={busy || !sourceUrl.trim() || !downloadFolder} onClick={fetchSource}>Download and analyze <Icon name="arrow" size={17}/></button></div>
          <p>Git must be installed and available on PATH.</p>
        </div>}
        {(path || (mode === 'url' && downloadFolder)) && <div className="path">{path || downloadFolder}</div>}
      </section>
      {report && <section className="panel enter">
        <div className="panel-heading"><div><h2>Compatibility report</h2><p>Review the findings before starting conversion.</p></div></div>
        <div className="stats"><span>{report.name}</span><span>{report.framework}</span><span>{report.files} files</span></div>
        {report.adjustments.length > 0 && <div className="adjustments"><h3>Local configuration assistant</h3><ul className="warnings">{report.adjustments.map((a, i) => <li key={i}>{a}</li>)}</ul></div>}
        {report.features.length > 0 && <p>Detected features: {report.features.join(', ')}</p>}
        {report.warnings.length > 0 && <ul className="warnings">{report.warnings.map((w, i) => <li key={i}>{w}</li>)}</ul>}
        <button className="primary" disabled={busy} onClick={start}>Start conversion <Icon name="arrow" size={17}/></button>
      </section>}
      {busy && <div className="activity enter" role="status" aria-live="polite">
        <div className="activity-heading"><span className="spinner"/><div><strong>{processSteps[processIndex]}</strong><p>Step {processIndex + 1} of {processSteps.length}</p></div><span className="pulse-bars" aria-hidden="true"><i/><i/><i/></span></div>
        <ol className="process-list">{processSteps.map((label, i) => <li key={label} className={i < processIndex ? 'done' : i === processIndex ? 'active' : ''} aria-current={i === processIndex ? 'step' : undefined}><span>{i < processIndex ? <Icon name="check" size={13}/> : i + 1}</span>{label}</li>)}</ol>
      </div>}
      {result && <div className="notice enter" role="status"><Icon name="check"/><div><strong>Conversion complete</strong><p className="path">{result}</p><button className="secondary" onClick={openOutput}>Open output folder</button></div></div>}
      {error && <div className="notice error enter" role="alert"><Icon name="alert"/><div><strong>Something needs attention</strong><p>{error}</p></div></div>}
      <details className="console">
        <summary><span className="console-title"><Icon name="terminal" size={19}/> Output console</span><span className="console-meta">{logs.length ? logs.length + ' events' : 'Hidden'}</span><Icon name="chevron" size={17}/></summary>
        <pre>{logs.length ? logs.join('\n') : 'No commands have run yet.'}</pre>
      </details>
    </main>
  </div>;
}
createRoot(document.getElementById('root')!).render(<App/>);
