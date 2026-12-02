import { convertFileSrc } from '@tauri-apps/api/core';

export const uiSizes = [11, 12, 13, 14, 16, 18, 20] as const;
export const uiFamilies = ['system', 'serif', 'monospace', 'notoSans', 'notoSerif'] as const;
export type UiFamily = typeof uiFamilies[number];
export type Typography = { uiFontSize: number; uiFontFamily: UiFamily; uiFontWeight: number };
export const defaultTypography: Typography = { uiFontSize: 13, uiFontFamily: 'system', uiFontWeight: 400 };

export function uiWeights(family: UiFamily) {
  return family === 'notoSans' || family === 'notoSerif'
    ? [100, 200, 300, 400, 500, 600, 700, 800, 900]
    : [400, 700];
}

export function readTypography(value: Partial<Typography>): Typography {
  const family = value.uiFontFamily && uiFamilies.includes(value.uiFontFamily) ? value.uiFontFamily : 'system';
  const size = uiSizes.find(size => size === value.uiFontSize) ?? defaultTypography.uiFontSize;
  const weights = uiWeights(family);
  const wanted = Number(value.uiFontWeight) || 400;
  const weight = weights.reduce((best, candidate) => Math.abs(candidate - wanted) < Math.abs(best - wanted) ? candidate : best);
  return { uiFontSize: size, uiFontFamily: family, uiFontWeight: weight };
}

const stacks = {
  system: '-apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif',
  serif: 'ui-serif, "Hiragino Mincho ProN", "Songti SC", serif',
  monospace: 'ui-monospace, SFMono-Regular, Menlo, monospace',
} as const;
let activeFamily: string | undefined;
let loadedFace: FontFace | undefined;
let revision = 0;
type FontStatus = 'loading' | 'ready' | 'failed' | '';
let fontStatus: FontStatus = '';
const fontListeners = new Set<() => void>();
export function getFontStatus() { return fontStatus; }
export function subscribeFontStatus(listener: () => void) {
  fontListeners.add(listener);
  return () => { fontListeners.delete(listener); };
}
function updateFontStatus(status: FontStatus) {
  fontStatus = status;
  fontListeners.forEach(listener => listener());
}

export function applyTypography(value: Partial<Typography> & { language?: string }) {
  const { uiFontFamily, uiFontSize, uiFontWeight } = readTypography(value);
  const root = document.documentElement;
  const language = value.language === 'en' || value.language === 'zh-CN' ? value.language : 'ja';
  root.lang = language;
  root.style.fontSize = `${uiFontSize}px`;
  root.style.setProperty('--ui-weight', String(uiFontWeight));
  root.style.setProperty('--ui-heading-weight', String(Math.min(900, uiFontWeight + 200)));
  const isNoto = uiFontFamily === 'notoSans' || uiFontFamily === 'notoSerif';
  const id = isNoto ? `${uiFontFamily === 'notoSans' ? 'sans' : 'serif'}-${language}` : uiFontFamily;
  if (activeFamily === id) return;
  activeFamily = id;
  const generation = ++revision;
  if (loadedFace) document.fonts.delete(loadedFace);
  loadedFace = undefined;
  const fallback = stacks[uiFontFamily === 'notoSans' ? 'system' : uiFontFamily === 'notoSerif' ? 'serif' : uiFontFamily];
  root.style.setProperty('--preferred-font', fallback);
  if (!isNoto) { updateFontStatus(''); return; }
  updateFontStatus('loading');
  try {
    const url = convertFileSrc(id, 'harborfont');
    const face = new FontFace('Harbor Noto', `url("${url}") format("truetype")`, { weight: '100 900' });
    void face.load().then(font => {
      if (generation !== revision) return;
      document.fonts.add(font);
      loadedFace = font;
      root.style.setProperty('--preferred-font', `"Harbor Noto", ${fallback}`);
      updateFontStatus('ready');
    }).catch(() => {
      if (generation === revision) {
        activeFamily = undefined;
        updateFontStatus('failed');
      }
    });
  } catch {
    activeFamily = undefined;
    updateFontStatus('failed');
  }
}

export const typographyCopy = {
  ja: { size: '画面の文字サイズ', family: '書体', weight: '文字の太さ', system: 'システム', serif: '明朝・セリフ', monospace: '等幅', notoSans: 'Noto Sans', notoSerif: 'Noto Serif', loading: 'フォントを読み込み中', failed: '代替フォントを表示中', retry: '再試行' },
  en: { size: 'Interface text size', family: 'Typeface', weight: 'Font weight', system: 'System', serif: 'Serif', monospace: 'Monospace', notoSans: 'Noto Sans', notoSerif: 'Noto Serif', loading: 'Loading font', failed: 'Using a fallback font', retry: 'Retry' },
  'zh-CN': { size: '界面文字大小', family: '字体', weight: '字重', system: '系统', serif: '衬线', monospace: '等宽', notoSans: 'Noto Sans', notoSerif: 'Noto Serif', loading: '正在加载字体', failed: '正在使用备用字体', retry: '重试' },
} as const;
