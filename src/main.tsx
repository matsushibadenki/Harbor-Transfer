import { lazy, StrictMode, Suspense } from 'react';
import { createRoot } from 'react-dom/client';
import App, { SshKeyManagerWindow } from './App';
import { QuickLookProvider } from './quick-look';
import { applyTypography } from './typography';
import './styles.css';
import './phase2.css';
import './file-browser.css';

const systemDarkMode = window.matchMedia('(prefers-color-scheme: dark)');

function updateResolvedTheme() {
  const theme = document.documentElement.dataset.theme ?? 'system';
  document.documentElement.dataset.resolvedTheme = theme === 'system'
    ? (systemDarkMode.matches ? 'dark' : 'light')
    : theme;
}

function applySavedAppearance(value: string | null) {
  try {
    const saved = JSON.parse(value ?? '{}');
    document.documentElement.dataset.theme = saved.theme ?? 'system';
    applyTypography(saved);
  } catch {
    document.documentElement.dataset.theme = 'system';
    applyTypography({});
  }
}
applySavedAppearance(localStorage.getItem('harbor-transfer.preferences'));
window.addEventListener('storage', event => {
  if (event.key === 'harbor-transfer.preferences') applySavedAppearance(event.newValue);
});

updateResolvedTheme();
new MutationObserver(updateResolvedTheme).observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
systemDarkMode.addEventListener('change', updateResolvedTheme);

const isKeyManagerWindow = window.location.hash === '#ssh-keys';
const isDropReviewWindow = window.location.hash === '#drop-review';
const DropReviewWindow = lazy(() => import('./drop-review-window'));
document.body.classList.toggle('key-manager-body', isKeyManagerWindow);
document.body.classList.toggle('drop-review-body', isDropReviewWindow);

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    {isDropReviewWindow ? <Suspense fallback={null}><DropReviewWindow /></Suspense>
      : isKeyManagerWindow ? <SshKeyManagerWindow /> : <QuickLookProvider><App /></QuickLookProvider>}
  </StrictMode>,
);
