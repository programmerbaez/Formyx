import { useEffect, useState } from 'react';
import { CheckCircle2, Download, FolderOpen, RefreshCw, ShieldCheck } from 'lucide-react';
import { useProduct } from './context';
import { api } from './model';
import { formatBytes } from './ui';

type UpdateCurrent = { version: string; platform: string; arch: string; target: string };
export type UpdateAsset = {
  name: string;
  size: number;
  platform: string;
  arch: string;
  kind: string;
  sha256: string | null;
  recommended: boolean;
};
export type UpdateCheck = {
  currentVersion: string;
  platform: string;
  arch: string;
  target: string;
  latestVersion: string;
  tag: string;
  available: boolean;
  name: string;
  notes: string;
  publishedAt: string;
  htmlUrl: string;
  assets: UpdateAsset[];
};
type UpdateDownload = {
  name: string;
  path: string;
  bytes: number;
  sha256: string;
  verified: boolean;
  alreadyDownloaded: boolean;
};

export function platformLabel(platform: string, arch: string) {
  const name =
    platform === 'macos' ? 'macOS' : platform === 'windows' ? 'Windows' : platform === 'linux' ? 'Linux' : platform;
  const architecture = arch === 'x86_64' ? 'x64' : arch === 'aarch64' ? 'ARM64' : arch;
  return `${name} ${architecture}`;
}

function errorMessage(error: unknown) {
  if (typeof error === 'object' && error !== null && 'message' in error) {
    return String((error as { message: unknown }).message);
  }
  return String(error);
}

export function UpdatePanel() {
  const c = useProduct();
  const [current, setCurrent] = useState<UpdateCurrent | null>(null);
  const [info, setInfo] = useState<UpdateCheck | null>(null);
  const [checking, setChecking] = useState(false);
  const [downloading, setDownloading] = useState('');
  const [result, setResult] = useState<UpdateDownload | null>(null);
  const [error, setError] = useState('');

  useEffect(() => {
    let active = true;
    void api<UpdateCurrent>('updates_current')
      .then((value) => {
        if (active) setCurrent(value);
      })
      .catch((reason) => {
        if (active) setError(errorMessage(reason));
      });
    return () => {
      active = false;
    };
  }, []);

  const check = async () => {
    setChecking(true);
    setError('');
    try {
      setInfo(await api<UpdateCheck>('updates_check'));
    } catch (reason) {
      setError(errorMessage(reason));
    } finally {
      setChecking(false);
    }
  };

  const download = async (asset: string) => {
    setDownloading(asset);
    setError('');
    try {
      setResult(await api<UpdateDownload>('updates_download', { asset }));
    } catch (reason) {
      setError(errorMessage(reason));
    } finally {
      setDownloading('');
    }
  };

  const version = current?.version ?? info?.currentVersion;

  return (
    <div className="module section-space">
      <h2>
        <RefreshCw size={16} />
        {c.t('Actualizaciones', 'Updates')}
      </h2>
      <p className="muted">
        {c.t(
          'Comprueba manualmente los releases públicos de GitHub. Antes de guardar el archivo en la carpeta de actualizaciones, Formyx verifica la suma SHA-256 publicada; la instalación es manual.',
          'Manually checks the public GitHub releases. Before saving a file to the updates folder, Formyx verifies the published SHA-256 checksum; installation is manual.',
        )}
      </p>

      <div className="toolbar">
        <button type="button" className="primary" disabled={checking} onClick={() => void check()}>
          <RefreshCw size={14} />
          {checking ? c.t('Buscando…', 'Checking…') : c.t('Buscar actualizaciones', 'Check for updates')}
        </button>
        {info?.htmlUrl && (
          <button
            type="button"
            onClick={() => void c.run(() => api('updates_open_release', { url: info.htmlUrl }))}
          >
            {c.t('Abrir release en GitHub', 'Open release on GitHub')}
          </button>
        )}
        <button type="button" onClick={() => void c.run(() => api('open_data_folder', { kind: 'updates' }))}>
          <FolderOpen size={14} />
          {c.t('Abrir carpeta de actualizaciones', 'Open updates folder')}
        </button>
      </div>

      <p className="muted" style={{ marginTop: 10 }}>
        {c.t('Versión instalada', 'Installed version')}: <strong>{version ?? '…'}</strong>
        {current && <> · {platformLabel(current.platform, current.arch)}</>}
        {info && (
          <>
            {' '}
            · {c.t('Última publicada', 'Latest published')}: <strong>{info.latestVersion}</strong>
          </>
        )}
      </p>

      {info && (
        <div role="status" aria-live="polite" style={{ marginTop: 8 }}>
          {info.available ? (
            <>
              <p style={{ fontWeight: 600, margin: '4px 0' }}>
                {c.t(`Nueva versión disponible: ${info.latestVersion}`, `New version available: ${info.latestVersion}`)}
              </p>
              <p className="muted" style={{ margin: '2px 0' }}>
                {info.name}
                {info.publishedAt ? ` · ${info.publishedAt.slice(0, 10)}` : ''}
              </p>
              {info.notes && (
                <details style={{ marginTop: 6 }}>
                  <summary>{c.t('Notas de la versión', 'Release notes')}</summary>
                  <pre style={{ whiteSpace: 'pre-wrap', fontSize: 12.5, margin: '6px 0' }}>{info.notes}</pre>
                </details>
              )}
            </>
          ) : (
            <p style={{ margin: '4px 0' }}>
              <CheckCircle2 size={14} aria-hidden="true" />{' '}
              {c.t('Estás al día: no hay una versión más reciente.', 'You are up to date: no newer version is available.')}
            </p>
          )}
        </div>
      )}

      {info && info.assets.length > 0 && (
        <div style={{ marginTop: 10 }}>
          <h3 style={{ fontSize: 13, margin: '6px 0' }}>{c.t('Archivos publicados', 'Published files')}</h3>
          {info.assets.map((asset) => (
            <div className="record-row" key={asset.name}>
              <div style={{ flex: 1, minWidth: 0 }}>
                <strong className="mono" style={{ fontSize: 12.5 }}>
                  {asset.name}
                </strong>{' '}
                <span className="pill">{platformLabel(asset.platform, asset.arch)}</span>
                {asset.recommended && (
                  <span className="pill" style={{ marginLeft: 6 }}>
                    {c.t('Recomendado', 'Recommended')}
                  </span>
                )}
                <p className="muted" style={{ margin: '4px 0 0' }}>
                  {formatBytes(asset.size)} · SHA-256:{' '}
                  <code className="mono" style={{ overflowWrap: 'anywhere' }}>
                    {asset.sha256 ?? c.t('no publicada', 'not published')}
                  </code>
                </p>
                {!asset.sha256 && (
                  <small className="danger">
                    {c.t('Sin SHA-256 publicado: la descarga está bloqueada.', 'No published SHA-256: download is blocked.')}
                  </small>
                )}
              </div>
              {info.available && (
                <button
                  type="button"
                  disabled={!asset.sha256 || downloading !== ''}
                  onClick={() => void download(asset.name)}
                >
                  <Download size={14} />
                  {downloading === asset.name
                    ? c.t('Descargando…', 'Downloading…')
                    : c.t('Descargar', 'Download')}
                </button>
              )}
            </div>
          ))}
        </div>
      )}

      {result?.verified && (
        <div
          role="status"
          aria-live="polite"
          style={{ marginTop: 10, paddingTop: 10, borderTop: '1px solid hsl(var(--border))' }}
        >
          <p style={{ margin: 0, fontWeight: 600 }}>
            <ShieldCheck size={14} aria-hidden="true" />{' '}
            {result.alreadyDownloaded
              ? c.t('Archivo ya descargado y verificado', 'File already downloaded and verified')
              : c.t('Archivo descargado y verificado', 'File downloaded and verified')}
          </p>
          <p className="path" style={{ margin: '4px 0' }}>
            {result.path}
          </p>
          <p className="muted" style={{ fontSize: 12.5, margin: 0 }}>
            {c.t('SHA-256 verificado', 'SHA-256 verified')}:{' '}
            <code className="mono" style={{ overflowWrap: 'anywhere' }}>
              {result.sha256}
            </code>
          </p>
        </div>
      )}

      {error && (
        <p role="alert" className="error-banner" aria-live="assertive" aria-atomic="true">
          {error}
        </p>
      )}
    </div>
  );
}
