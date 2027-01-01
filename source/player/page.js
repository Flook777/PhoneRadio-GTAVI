// SPDX-License-Identifier: AGPL-3.0-only
// Runs inside our own YouTube Music window. Answers the program: search, library, play, skip, volume.
// Uses only music.youtube.com itself, with the login made in that window.
(() => {
  if (location.host !== 'music.youtube.com' || window.top !== window) return;
  const host = window.chrome && window.chrome.webview; if (!host) return;
  addEventListener('beforeunload', e => e.stopImmediatePropagation(), true);   // no "Leave site?" when the song changes
  // Kept over a reload of the page, so that a song never starts louder than last told.
  let vol = +(sessionStorage.getItem('phoneradio-vol') ?? 0.7), fx = null, fxWant = null, fxOn = null;
  function sound() {
    const v = video(); if (!v || !fxWant || (fxOn === v && fx === null)) return;
    if (fxOn !== v) { fxOn = v; try { const c = new AudioContext(), s = c.createMediaElementSource(v), f = c.createBiquadFilter(), p = c.createStereoPanner(); f.type = 'lowpass'; f.frequency.value = 20000; s.connect(f).connect(p).connect(c.destination); fx = { c, f, p }; } catch (e) { fx = null; return; } }
    if (fx.c.state !== 'running') fx.c.resume(); const t = fx.c.currentTime; fx.p.pan.setTargetAtTime(fxWant[0], t, 0.12); fx.f.frequency.setTargetAtTime(fxWant[1] ? 1100 : 20000, t, 0.12);
  }
   const player = () => document.getElementById('movie_player'), video = () => document.querySelector('video');
  const cookie = n => (document.cookie.split('; ').find(c => c.startsWith(n + '=')) || '').slice(n.length + 1);
  const signedIn = () => !!(window.ytcfg && ytcfg.get('LOGGED_IN'));
  async function ask(what, body) {
    const h = { 'Content-Type': 'application/json' }, key = cookie('SAPISID') || cookie('__Secure-3PAPISID');
    if (key) { const t = Math.floor(Date.now() / 1000), d = await crypto.subtle.digest('SHA-1', new TextEncoder().encode(t + ' ' + key + ' ' + location.origin));
      h.Authorization = 'SAPISIDHASH ' + t + '_' + [...new Uint8Array(d)].map(b => b.toString(16).padStart(2, '0')).join(''); h['X-Origin'] = location.origin; h['X-Goog-AuthUser'] = String(ytcfg.get('SESSION_INDEX') || 0); }
    const r = await fetch('/youtubei/v1/' + what + '?prettyPrint=false', { method: 'POST', credentials: 'include', headers: h, body: JSON.stringify({ context: ytcfg.get('INNERTUBE_CONTEXT'), ...body }) });
    if (!r.ok) throw new Error('YouTube ' + r.status); return r.json();
  }
  let list = new URLSearchParams(location.search).get('list') || '', turn = 0; const d0 = () => { const p = player(); return p && p.getVideoData ? p.getVideoData() : {}; };
  const text = t => t && t.runs ? t.runs.map(x => x.text).join('') : '';
  function find(o, k) { if (!o || typeof o !== 'object') return null; if (o[k]) return o[k]; for (const v of Object.values(o)) { const r = find(v, k); if (r) return r; } return null; }
  function art(o) { const t = find(o, 'thumbnails'); return t && t.length ? t[Math.min(1, t.length - 1)].url : ''; }
  function links(o, out = []) { if (o && typeof o === 'object') { if (o.browseEndpoint && o.browseEndpoint.browseId) out.push(o.browseEndpoint.browseId); for (const v of Object.values(o)) links(v, out); } return out; }
  const more = e => e && e.browseEndpoint ? { m: e.browseEndpoint.browseId, mp: e.browseEndpoint.params || '' } : {};
  function card(r) {   // the best match of a search
    const nav = find(r.title, 'browseEndpoint'), w = find([r.title, r.buttons], 'watchEndpoint'), b = nav ? nav.browseId : '', v = b ? '' : w && w.videoId || '', t = text(r.title);
    return t && (v || b) ? { top: true, t, s: text(r.subtitle), a: art(r.thumbnail), v, l: '', b, ar: v ? links(r.subtitle).find(x => /^UC/.test(x)) || '' : '', round: /^UC/.test(b) } : null;
  }
  function artist(j) {
    const r = (j.header || {}).musicImmersiveHeaderRenderer || (j.header || {}).musicVisualHeaderRenderer; if (!r) return null;
    const th = find(r.thumbnail || r.foregroundThumbnail, 'thumbnails') || [], p = find(r.playButton, 'watchEndpoint') || find(r.playButton, 'watchPlaylistEndpoint') || {}, q = find(r.startRadioButton, 'watchEndpoint') || find(r.startRadioButton, 'watchPlaylistEndpoint') || {};
    return { artist: text(r.title), s: text(find(r.subscriptionButton, 'subscriberCountText')) || text(r.monthlyListenerCount), a: th.length ? th[Math.min(th.length - 1, 2)].url : '', p: [p.videoId || '', p.playlistId || ''], q: [q.videoId || '', q.playlistId || ''] };
  }
  const chips = (o, out = []) => { if (o && typeof o === 'object') { const c = o.chipCloudChipRenderer, e = c && find(c.navigationEndpoint, 'searchEndpoint'); if (e && e.params && text(c.text)) out.push({ n: text(c.text), f: e.params }); else for (const v of Object.values(o)) chips(v, out); } return out; };
  function item(r, row) {
    let title, sub; if (row) { const c = (r.flexColumns || []).map(x => text((x.musicResponsiveListItemFlexColumnRenderer || {}).text)); title = c[0]; sub = c.slice(1).filter(Boolean).join(' • '); } else { title = text(r.title); sub = text(r.subtitle); }
    const w = find(row ? [r.overlay, r.flexColumns, r.playlistItemData] : [r.navigationEndpoint, r.thumbnailOverlay], 'watchEndpoint'), nav = r.navigationEndpoint && r.navigationEndpoint.browseEndpoint;
    const v = (r.playlistItemData && r.playlistItemData.videoId) || (w && !(nav) && w.videoId) || '', b = nav ? nav.browseId : '';
    const who = find(row ? r.flexColumns : r.subtitle, 'browseEndpoint') && links(row ? r.flexColumns : r.subtitle).find(x => /^UC/.test(x));
    return title && (v || b) ? { ar: v || /^MPREb/.test(b) ? who || '' : '', round: /^UC/.test(b), t: title, s: sub || '', a: art(r.thumbnail || r.thumbnailRenderer), v: v, l: v && w && w.playlistId || '', b: v ? '' : b } : null;
  }
  function items(o, out) {
    if (!o || typeof o !== 'object') return out; if (Array.isArray(o)) { o.forEach(x => items(x, out)); return out; }
    for (const [k, v] of Object.entries(o)) {
      if (k === 'musicResponsiveListItemRenderer' || k === 'musicTwoRowItemRenderer') { const i = item(v, k[5] === 'R'); if (i) out.push(i); }
      else if (k === 'musicCardShelfRenderer') { const c = card(v); if (c) out.push(c); items(v.contents, out); }
      else if (k === 'musicShelfRenderer') { if (v.title) out.push({ h: text(v.title), ...more(v.bottomEndpoint || (v.title.runs && v.title.runs[0].navigationEndpoint)) }); items(v.contents, out); }
      else if (/^music(CarouselShelfBasicHeader|ResponsiveHeader)Renderer$/.test(k) && v.title) out.push({ h: text(v.title), ...more(find(v.moreContentButton, 'navigationEndpoint') || (v.title.runs && v.title.runs[0].navigationEndpoint)) });
      else if (k === 'header' || k === 'contents' || k === 'content' || typeof v === 'object') items(v, out);
    } return out;
  }
  const tidy = l => { const r = []; for (const x of l) { if (x.h && r.length && r[r.length - 1].h) r.pop(); r.push(x); } while (r.length && r[r.length - 1].h) r.pop(); return r.slice(0, 200); };
  // For the panel inside the game: one song at a time, what comes after it is the panel's to say.
  let asked = '', before = '', real = '', over = false; const unseen = new Set();   // asked for, then replaced before the page showed it
  const jobs = {
    raw: async a => { const i = a.indexOf('\n'); return await ask(a.slice(0, i), JSON.parse(a.slice(i + 1))); },
    load: async a => { const [v, t] = a.split(','), app = document.querySelector('ytmusic-app'); before = d0().video_id || ''; const again = before === v || (v === asked && real !== '' && before === real);
      if (asked && !real && asked !== v) unseen.add(asked); unseen.delete(v); if (!again) real = ''; else if (before === v) real = v; asked = v; over = false; const me = ++turn;
      const reload = () => location.assign('/watch?v=' + encodeURIComponent(v) + (+t > 1 ? '&t=' + Math.floor(+t) + 's' : ''));
      if (again && video()) { const p = player(); p && p.seekTo ? p.seekTo(+t || 0, true) : video().currentTime = +t || 0; await video().play(); return true; }
      if (!app || !player()) { sessionStorage.setItem('phoneradio-asked', v); setTimeout(reload, 30); return true; }
      app.dispatchEvent(new CustomEvent('yt-navigate', { bubbles: true, composed: true, detail: { endpoint: { watchEndpoint: { videoId: v, ...(+t > 1 ? { startTimeSeconds: Math.floor(+t) } : {}) } } } }));
      setTimeout(() => { if (me === turn && (d0().video_id || '') === before) { sessionStorage.setItem('phoneradio-asked', v); reload(); } }, 4000); return true; },
    search: async a => { const [q, f] = a.split('\n'), j = await ask('search', { query: q, ...(f ? { params: f } : {}) }), l = tidy(items(j.contents, [])), c = chips(j); return c.length ? [{ chips: c }, ...l] : l; },
    open: async a => { const [id, p] = a.split('\n'), j = await ask('browse', { browseId: id, ...(p ? { params: p } : {}) }), l = tidy(items(j.contents, [])), w = artist(j); return w ? [w, ...l] : l; },
    play: async a => { const [v, l, p] = a.split(','), app = document.querySelector('ytmusic-app'), was = d0().video_id; list = l || 'RDAMVM' + v;
      const reload = () => location.assign('/watch?v=' + encodeURIComponent(v) + '&list=' + encodeURIComponent(list) + (+p > 5 ? '&t=' + (+p) + 's' : ''));
      if (!app || !player()) { setTimeout(reload, 30); return true; }
      // the page's own way of opening a song: no reload, so it starts in about half a second
      app.dispatchEvent(new CustomEvent('yt-navigate', { bubbles: true, composed: true, detail: { endpoint: { watchEndpoint: { videoId: v, playlistId: list, ...(+p > 5 ? { startTimeSeconds: +p } : {}) } } } }));
      const me = ++turn; setTimeout(() => { if (me === turn && v !== was && d0().video_id === was) reload(); }, 4000); return true; },
    list: async l => { if (/^(RD|OLAK|PL)/.test(l)) return l; if (/^MPREb/.test(l)) { const w = find(await ask('browse', { browseId: l }), 'watchPlaylistEndpoint'); if (!w) throw new Error('empty'); return w.playlistId; } return l.replace(/^VL/, ''); },
    playlist: async l => { l = await jobs.list(l); const r = await ask('next', { playlistId: l }), w = find(r.contents, 'playlistPanelVideoRenderer'); if (!w) throw new Error('empty'); return jobs.play(w.videoId + ',' + l); },
    channel: async l => { const r = await ask('next', { playlistId: l }), all = (find(r.contents, 'playlistPanelRenderer') || {}).contents || []; const v = all.map(x => (find(x, 'playlistPanelVideoRenderer') || {}).videoId).filter(Boolean); if (!v.length) throw new Error('empty'); return jobs.play(v[Math.floor(Math.random() * v.length)] + ',' + l); },
    cmd: async c => { const p = player(), v = video();
      if (c === 'next' || c === 'prev') { const b = document.querySelector('ytmusic-player-bar .' + (c === 'next' ? 'next' : 'previous') + '-button'); if (b) (b.querySelector('button') || b).click(); return !!b; }
      if (!v) return false; if (c === 'toggle') c = v.paused ? 'play' : 'pause'; // Held at a song's end, "play" stays there: going on would start the service's own next song. A seek never goes to the very end.
      if (over && c === 'play' && v.duration - v.currentTime < 1) return true; if (c.startsWith('seek')) { over = false; if (v.duration > 5) c = 'seek' + Math.min(+c.slice(4), v.duration - 1); } if (c === 'play') await v.play(); else if (c === 'pause') v.pause(); else if (c.startsWith('seek')) p && p.seekTo ? p.seekTo(+c.slice(4), true) : v.currentTime = +c.slice(4); return true; },
  };
  host.addEventListener('message', async e => {
    const m = String(e.data), a = m.indexOf('|'), b = m.indexOf('|', a + 1), id = m.slice(0, a), what = m.slice(a + 1, b), arg = m.slice(b + 1);
    if (what === 'fx') { const [p, m] = arg.split(',').map(Number); if (fxWant || p || m) fxWant = [p, m]; sound(); return; }
    if (what === 'vol') { vol = +arg; sessionStorage.setItem('phoneradio-vol', vol); const v = video(); if (v) v.volume = vol; return; }
    let out; try { out = { ok: true, r: await jobs[what](arg) }; } catch (x) { out = { ok: false, e: String(x && x.message || x) }; }
    host.postMessage('r|' + id + '|' + JSON.stringify(out));
  });
  for (const k of ['loadstart', 'play', 'playing']) document.addEventListener(k, e => { if (e.target.tagName === 'VIDEO') e.target.volume = vol; }, true);
  { const kept = sessionStorage.getItem('phoneradio-asked'); if (kept) { asked = kept; sessionStorage.removeItem('phoneradio-asked'); } }
  // The service plays its own song version of some videos: it is the song that was asked for all the same.
  const named = id => { if (!asked || !id) return id || ''; if (!real && id !== before && (id === asked || !unseen.has(id))) { real = id; unseen.clear(); } return id === real ? asked : id; };
  const last = e => { const v = e.target; if (asked && !over && !document.querySelector('.ad-showing') && named(d0().video_id) === asked && isFinite(v.duration) && v.duration > 5 && v.duration - v.currentTime < 0.45) { over = true; const p = player(); if (p && p.pauseVideo) p.pauseVideo(); v.pause(); tell(); } };
  let heard = null;
  function tell() {
    const v = video(), p = player(), d = p && p.getVideoData ? p.getVideoData() : {}; if (fxWant && v && fxOn !== v) sound(); if (v && Math.abs(v.volume - vol) > 0.01) v.volume = vol;
    const s = { ms: v ? Math.round(v.currentTime * 1000) : 0, t: d.title || '', s: (d.author || '').replace(/ - Topic$/, ''), v: d.video_id || '', a: d.video_id ? 'https://i.ytimg.com/vi/' + d.video_id + '/mqdefault.jpg' : '', on: !!(v && !v.paused && !v.ended), p: v ? Math.floor(v.currentTime) : 0, d: v && isFinite(v.duration) ? Math.floor(v.duration) : 0, in: signedIn(), id: named(d.video_id), end: over, ad: !!document.querySelector('.ad-showing'), l: new URLSearchParams(location.search).get('list') || list };
    host.postMessage('s|' + (s.on ? 1 : 0) + '|' + JSON.stringify(s)); host.postMessage('t|0|' + (s.t ? s.t + ' - ' + s.s : ''));
    if (v && heard !== v) { heard = v; for (const k of ['play', 'pause', 'loadeddata', 'seeked']) v.addEventListener(k, tell); v.addEventListener('timeupdate', last); }
  }
  setInterval(tell, 500);
})();
