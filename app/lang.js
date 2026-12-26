// The languages. The page is written in Traditional Chinese, and that text is also the key in the
// files of `app/lang`; the engine sends the one in use. See `hub-lang` for how the files are made.
// `?lang=de` shows this window in another language, without choosing it.

const inPage = typeof document !== 'undefined';
const API = inPage && location.protocol === 'file:' ? 'http://127.0.0.1:17890/api/language' : '/api/language';
const get = async path => { const response = await fetch(API + path); if (!response.ok) throw new Error(path); return response.json(); };
/** `chosen` is `auto` for the language of Windows. Without the engine, everything stays as it is written. */
export const language = { chosen: 'auto', system: 'zh-Hant', languages: [], texts: { code: 'zh-Hant', text: {}, keys: {} } };
try {
  Object.assign(language, await get(''));
  const other = inPage && new URLSearchParams(location.search).get('lang');
  if (other) language.texts = await get(`/${encodeURIComponent(other)}`);
} catch { /* the page says itself that the engine cannot be reached */ }
const { code, text, keys } = language.texts;

const has = (all, key) => Object.hasOwn(all, key);
/** `{0}` is the first value; `{0|step|steps}` is the first word if that value is 1. */
const put = (sentence, values) => values.length ? sentence.replace(/\{(\d+)(?:\|([^|}]*)\|([^}]*))?\}/g, (place, at, one, more) => values[at] === undefined ? place : one === undefined ? values[at] : String(values[at]) === '1' ? one : more) : sentence;
/** A sentence in the language in use. */
export const T = (key, ...values) => put(has(text, key) ? text[key] : key, values);
/** A name that is short enough for a key. */
export const Tk = (key, ...values) => put(has(keys, key) ? keys[key] : key, values);
/** The same letters on the page, in the pictures it draws and in those of the engine. */
export const FONT = { 'zh-Hant': '"Noto Sans TC","Microsoft JhengHei UI","PingFang TC",sans-serif', 'zh-Hans': '"Noto Sans SC","Microsoft YaHei UI","PingFang SC",sans-serif', ja: '"Noto Sans JP","Yu Gothic UI","Hiragino Sans",sans-serif' }[code] || '"Segoe UI",system-ui,sans-serif';

/** Asks the engine for another language; the page has to be loaded again after that. */
export async function chooseLanguage(wanted) {
  const response = await fetch(API, { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ language: wanted }) });
  if (!response.ok) throw new Error((await response.json()).error);
}

/* ---------- what index.html says ---------- */
if (inPage) {
  document.documentElement.lang = code;
  document.documentElement.style.setProperty('--font', FONT);
  document.title = T(document.title);
  const said = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (said.nextNode()) { const node = said.currentNode, key = node.data.trim(); if (has(text, key)) node.data = node.data.replace(key, () => text[key]); }
  for (const name of ['aria-label', 'title', 'placeholder', 'alt']) for (const element of document.querySelectorAll(`[${name}]`)) element.setAttribute(name, T(element.getAttribute(name)));
  document.documentElement.classList.add('ready');
}
