// Drives the real window: node tests/window/smoke.mjs [path to storyforge.exe] [--shots]
// Works in a temporary folder with its own settings; the user's books are not touched.
import assert from 'node:assert/strict';
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { launch, sleep } from './cdp.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const args = process.argv.slice(2);
const exe = path.resolve(args.find(a => !a.startsWith('--')) ?? path.join(root, 'target/release/storyforge.exe'));
const shots = args.includes('--shots') ? path.join(root, 'docs/screenshots') : null;
const work = mkdtempSync(path.join(tmpdir(), 'storyforge-ui-'));
const file = name => path.join(work, name);
const PORT = 9400 + process.pid % 500;
const SHOWN = new Set(['library-light-en', 'write-light-en', 'write-dark-tr', 'world-light-en', 'timeline-dark-en', 'search-light-tr', 'goals-light-en', 'publish-dark-en']);
let count = 0;
const ok = name => { count++; console.log(`ok   ${name}`); };

let page;
// File dialogs belong to Windows, so the test passes the path that a dialog would return.
const invoke = (command, params = {}) => page.eval(`return await window.__TAURI_INTERNALS__.invoke(${JSON.stringify(command)},${JSON.stringify(params)})`);
const shelf = recent => invoke('settings_set', { key: 'recent', value: recent });
const reload = async () => { await page.eval('location.reload()'); await sleep(500); await page.until("document.querySelector('.library,.workspace')"); };
const words = () => page.eval("return document.querySelector('.chapter-list [aria-current=true] small')?.textContent");
const ctrl = n => page.key(String(n), { code: `Digit${n}`, vk: 48 + n, ctrl: true });
const saved = () => page.until("document.querySelector('.save-state.saved')", 'text is saved');

try {
  const t0 = Date.now();
  page = await launch(exe, file('data'), PORT);
  await page.until("document.querySelector('dialog[open]')", 'guide');
  console.log(`     window usable after ${Date.now() - t0} ms`);
  await invoke('settings_set', { key: 'language', value: 'en' }); await invoke('settings_set', { key: 'theme', value: 'light' });
  await reload();
  await page.click('dialog button', 'Next'); await page.click('dialog button', 'Next'); await page.click('dialog button', 'Start');
  await page.until("document.querySelector('.library .empty')");
  ok('first start: guide and empty shelf');

  await invoke('book_create', { path: file('Novel.storyforge'), info: { title: 'Novel', author: 'A. Writer', language: 'tr', bookGoal: 1000, dailyGoal: 10, notes: '' } });
  await invoke('book_close');
  await shelf([{ path: file('Novel.storyforge'), title: 'Novel', words: 0 }]);
  await reload();
  await page.click('.spine', 'Novel');
  await page.click('button', 'New chapter');
  await page.until("document.querySelector('.manuscript')");
  await page.click('.manuscript');
  await page.send('Input.insertText', { text: 'Işık söndü. Elif bekledi.' });
  await page.key('Enter', { vk: 13 });
  await page.send('Input.insertText', { text: 'Rüzgâr Elif’in sesini aldı.' });
  await saved();
  assert.match(await words(), /^8$/);
  ok('write a chapter; words are counted and saved');

  // The guide says the margin shows who appears here.
  await ctrl(2);
  await page.click('.list .character button[aria-label]');
  await page.fill('Name', 'Elif');
  await page.until("document.querySelector('.occurrences li')?.textContent.includes('2×')", 'occurrences of the new name');
  await page.click('.occurrences button');
  await page.until("document.querySelector('.names button.character')?.textContent==='Elif'", 'name in the margin');
  ok('a character finds its chapter');

  await page.eval("document.querySelector('.manuscript').focus()");
  await page.key('a', { code: 'KeyA', vk: 65, ctrl: true }); await page.key('Delete', { vk: 46 });
  await saved(); await page.until("document.querySelector('.versions button')", 'a version is kept before deleting');
  await page.click('.versions button'); await page.click('dialog button', 'Restore this version');
  await page.until("document.querySelector('.manuscript')?.textContent.includes('Işık söndü')", 'restored text');
  ok('deleted text comes back from a version');

  await page.click('[aria-label="New chapter"]');
  await page.until("document.querySelectorAll('.chapter-list li').length===2&&document.querySelector('.manuscript')?.textContent===''");
  await page.eval("const e=document.querySelector('.chapter-title');e.focus();e.select()"); await page.send('Input.insertText', { text: 'İkinci' }); await page.eval('document.activeElement.blur()');
  await page.until("document.querySelectorAll('.chapter-list li')[1]?.textContent.includes('İkinci')", 'new title in the outline');
  await page.eval("document.querySelectorAll('.chapter-list button')[1].focus()");
  await page.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', key: 'ArrowUp', code: 'ArrowUp', windowsVirtualKeyCode: 38, modifiers: 1 });
  await page.until("document.querySelectorAll('.chapter-list li')[0]?.textContent.includes('İkinci')", 'moved by keyboard');
  const [a, b] = [await page.at('.chapter-list li:nth-child(1)'), await page.at('.chapter-list li:nth-child(2)')];
  await page.drag(a, [b[0], b[1] + 6]);
  await page.until("document.querySelectorAll('.chapter-list li')[1]?.textContent.includes('İkinci')", 'moved by mouse');
  ok('order chapters with keyboard and mouse');

  // Words typed right before leaving must not be lost.
  await page.click('.chapter-list button', 'Untitled'); await page.until("document.querySelector('.manuscript')?.textContent.includes('Işık')");
  await page.click('.manuscript p:last-child'); await page.key('End', { vk: 35 });
  await page.send('Input.insertText', { text: ' Son.' });
  await ctrl(4);
  await page.until("document.querySelector('input[type=search]')");
  await page.click('input[type=search]'); await page.send('Input.insertText', { text: 'son.' });
  await page.until("document.querySelector('.hits mark')?.textContent==='Son.'", 'search hit');
  await page.click('.hits button');
  await page.until("getSelection().toString()==='Son.'", 'hit is selected in the chapter');
  ok('search finds the last words and jumps to them');

  await page.key('F11', { vk: 122 }); await page.until("document.querySelector('.workspace.focus')"); await sleep(400);
  await page.key('Escape', { vk: 27 }); await page.until("!document.querySelector('.workspace.focus')");
  ok('focus mode by keyboard');

  await page.send('Input.insertText', { text: 'Kapanış' });
  await page.closeWindow();
  assert.ok(existsSync(file('Novel backups')));
  page = await launch(exe, file('data'), PORT + 1);
  await page.click('.spine', 'Novel');
  await page.click('.chapter-list button', 'Untitled');
  await page.until("document.querySelector('.manuscript')?.textContent.includes('Kapanış')", 'last words after closing the window');
  ok('closing the window saves the last words');

  for (const [format, ext] of [['epub', 'epub'], ['markdown', 'md'], ['text', 'txt']]) await invoke('book_export', { format, path: file(`out.${ext}`) });
  assert.match(readFileSync(file('out.md'), 'utf8'), /^# Novel\n\n\*A\. Writer\*\n\n## Untitled\n\nIşık söndü\. Elif bekledi\./);
  assert.ok(readFileSync(file('out.epub')).length > 1500);
  ok('export to EPUB, Markdown and text');
  await page.click('.rail .icon-only');

  const audit = `
    const lum=c=>{const[r,g,b]=c.map(v=>{v/=255;return v<=.03928?v/12.92:((v+.055)/1.055)**2.4});return .2126*r+.7152*g+.0722*b};
    const rgb=s=>(s.match(/[\\d.]+/g)||[]).map(Number);
    const back=e=>{for(;e;e=e.parentElement){const c=rgb(getComputedStyle(e).backgroundColor);if(c.length===3||c[3]===1)return c.slice(0,3)}return[255,255,255]};
    const bad=[];
    for(const e of document.querySelectorAll('#root *')){
      if(!e.getClientRects().length||e.closest('.spine,svg'))continue;
      const own=[...e.childNodes].some(n=>n.nodeType===3&&n.textContent.trim());
      if(e.matches('button,h1,h2,label,.name')&&e.scrollWidth>e.clientWidth+1)bad.push('clipped '+e.textContent);
      if(own&&!e.closest(':disabled')&&!e.closest('option')){const a=lum(rgb(getComputedStyle(e).color).slice(0,3)),b=lum(back(e)),k=(Math.max(a,b)+.05)/(Math.min(a,b)+.05);if(k<4.5)bad.push('contrast '+k.toFixed(2)+' '+e.className+' '+e.textContent.slice(0,40))}
    }
    for(const e of document.querySelectorAll('button,input,select,textarea'))if(e.getClientRects().length&&!(e.textContent.trim()||e.ariaLabel||e.labels?.length))bad.push('no name '+e.outerHTML.slice(0,80));
    if(document.documentElement.scrollWidth>innerWidth)bad.push('page scrolls sideways');
    return [...new Set(bad)]`;
  const found = [];
  const books = { en: file('The Lighthouse Ledger.storyforge'), tr: file('Deniz Feneri Defteri.storyforge') };
  for (const language of ['en', 'tr']) { await invoke('book_sample', { path: books[language], turkish: language === 'tr' }); await invoke('book_close'); }
  const stock = [['The Lighthouse Ledger (sample)', 'en', 212], ['Deniz Feneri Defteri (örnek)', 'tr', 141]];
  for (const language of ['en', 'tr']) for (const theme of ['light', 'dark']) {
    await invoke('settings_set', { key: 'language', value: language }); await invoke('settings_set', { key: 'theme', value: theme });
    await shelf([...stock.map(([title, l, n]) => ({ path: books[l], title, words: n })), { path: file('Novel.storyforge'), title: 'Novel', words: 9 }]);
    await reload();
    for (const [w, h] of [[1280, 800], [960, 600]]) {
      await page.send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false });
      const look = async screen => { await sleep(250); found.push(...(await page.eval(audit)).map(x => `${language}/${theme}/${w} ${screen}: ${x}`)); if (shots && w > 1000 && SHOWN.has(`${screen}-${theme}-${language}`)) await page.shot(path.join(shots, `${screen}-${theme}-${language}.png`)); };
      await look('library');
      await page.click('.spine', stock.find(s => s[1] === language)[0]);
      await page.until("document.querySelector('.names button')"); await look('write');
      await ctrl(2); await page.click('.list .character li button'); await look('world');
      await ctrl(3); await page.until("document.querySelectorAll('.events li').length===4"); await look('timeline');
      await ctrl(4); await page.click('input[type=search]'); await page.send('Input.insertText', { text: language === 'tr' ? 'IŞIK' : 'light' }); await page.until("document.querySelector('.hits li')"); await look('search');
      await ctrl(5); await look('goals'); await ctrl(6); await look('publish'); await ctrl(7); await look('settings');
      await page.click('.rail .icon-only'); await page.until("document.querySelector('.library')");
    }
  }
  assert.deepEqual([...new Set(found)], []);
  ok('two languages, two themes, two window sizes: contrast, clipping, names of controls');

  // A chapter of 10,000 words must not slow typing down.
  await page.send('Emulation.clearDeviceMetricsOverride');
  const paragraph = text => ({ type: 'paragraph', content: [{ type: 'text', text }] });
  await invoke('book_create', { path: file('Long.storyforge'), info: { title: 'Long', author: '', language: 'en', bookGoal: 1000, dailyGoal: 10, notes: '' } });
  const id = await invoke('chapter_add', { title: 'Long', after: null });
  await invoke('chapter_save', { id, doc: JSON.stringify({ type: 'doc', content: Array.from({ length: 100 }, () => paragraph('word '.repeat(100))) }) });
  await invoke('book_close'); await shelf([{ path: file('Long.storyforge'), title: 'Long', words: 10000 }]); await reload();
  await page.click('.spine', 'Long'); await page.until("document.querySelectorAll('.manuscript p').length===100");
  await page.click('.manuscript p');
  const times = [];
  for (let i = 0; i < 40; i++) { const at = performance.now(); await page.send('Input.insertText', { text: 'x' }); await page.eval('await new Promise(requestAnimationFrame)'); times.push(performance.now() - at); }
  times.sort((x, y) => x - y);
  console.log(`     one letter in 10,000 words: median ${times[20].toFixed(1)} ms, slowest ${times[39].toFixed(1)} ms (including the test connection)`);
  assert.ok(times[20] < 40);
  ok('typing stays fast in a long chapter');

  assert.deepEqual(page.errors, []);
  ok('no script errors');
  console.log(`\n${count} scenarios passed`);
} catch (e) {
  console.error('FAILED', e);
  if (page) { console.error(page.errors); await page.shot(path.join(root, 'tests/window/failure.png')).catch(() => {}); }
  process.exitCode = 1;
} finally {
  await page?.close();
  if (path.basename(work).startsWith('storyforge-ui-') && readdirSync(work).length) try { rmSync(work, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 }); } catch { /* WebView2 may hold it a moment longer */ }
}
