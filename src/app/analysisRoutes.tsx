import { lazy, Suspense } from 'react';
import { Navigate } from 'react-router-dom';
import { useProduct } from '../features/product/context';
import { ProjectRequired } from '../features/product/viewShared';

const Wiki = lazy(() => import('../features/product/Wiki').then(module => ({ default: module.Wiki })));
const Architecture = lazy(() => import('../features/product/Architecture').then(module => ({ default: module.Architecture })));

export type AnalysisSection = 'wiki' | 'architecture';

export const analysisRoutes = [
  { path: '/wiki', section: 'wiki', legacy: true },
  { path: '/architecture', section: 'architecture', legacy: true },
  { path: '/projects/:projectId/wiki', section: 'wiki', legacy: false },
  { path: '/projects/:projectId/architecture', section: 'architecture', legacy: false },
] as const;

export function analysisPath(projectId: string, section: AnalysisSection) {
  return `/projects/${encodeURIComponent(projectId)}/${section}`;
}

export function analysisSidebarTarget(path: string, projectId?: string) {
  if (!projectId) return path;
  if (path === '/wiki') return analysisPath(projectId, 'wiki');
  if (path === '/architecture') return analysisPath(projectId, 'architecture');
  return path;
}

export function AnalysisRoute({ section, legacy }: { section: AnalysisSection; legacy: boolean }) {
  const c = useProduct();
  // The context is already validated against the current workspace by App.
  // Legacy routes also cover restored views saved before contextual routing.
  if (legacy && c.project) return <Navigate replace to={analysisPath(c.project.id, section)} />;
  const title = section === 'wiki' ? 'Wiki' : c.t('Arquitectura', 'Architecture');
  if (!c.project) return <section className="dashboard"><h1>{title}</h1><ProjectRequired>{null}</ProjectRequired></section>;
  return (
    <Suspense fallback={<section className="dashboard" role="status" aria-live="polite"><h1>{title}</h1><p>{c.t('Cargando módulo…', 'Loading module…')}</p></section>}>
      {section === 'wiki' ? <Wiki key={c.project.id} /> : <Architecture key={c.project.id} />}
    </Suspense>
  );
}
