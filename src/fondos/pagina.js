// What a Wallpaper Engine page expects to find. Runs before the page; the module fills in `DATOS`.
(() => {
  "use strict";
  const datos = DATOS;
  const canal = window.chrome && window.chrome.webview;
  const arriba = window === window.top;

  // Paths: pages only see their own folder.
  const ruta = (t) =>
    typeof t === "string" && (t.includes("file:///") || t.includes("__variante__"))
      ? t
          .replace(/file:\/\/\/(?=__variante__)/g, "")
          .replace(/(?:https:\/\/fondo\.example\/)?__variante__\//g, "https://variante.example/")
          .replace(/file:\/\/\//g, "https://fondo.example/")
      : t;
  for (const [clase, propiedad] of [
    [HTMLImageElement, "src"],
    [HTMLMediaElement, "src"],
    [HTMLSourceElement, "src"],
    [HTMLScriptElement, "src"],
  ]) {
    const d = Object.getOwnPropertyDescriptor(clase.prototype, propiedad);
    Object.defineProperty(clase.prototype, propiedad, { ...d, set(v) { d.set.call(this, ruta(typeof v === "string" ? v : String(v))); } });
  }
  const poner = Element.prototype.setAttribute;
  Element.prototype.setAttribute = function (n, v) { return poner.call(this, n, ruta(v)); };
  const abrir = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function (m, u, ...r) { return abrir.call(this, m, ruta(u), ...r); };
  const traer = window.fetch;
  window.fetch = function (u, ...r) { return traer.call(this, ruta(u), ...r); };
  // Styles can't be intercepted, so they are fixed when they change.
  const corregir = (e) => {
    for (const n of ["style", "src"]) {
      const v = e.getAttribute && e.getAttribute(n);
      const w = ruta(v);
      if (w !== v) poner.call(e, n, w);
    }
  };
  new MutationObserver((cambios) => {
    for (const c of cambios) {
      if (c.type === "attributes") corregir(c.target);
      for (const n of c.addedNodes) {
        if (n.nodeType !== 1) continue;
        corregir(n);
        n.querySelectorAll("[style*='file:'],[src*='file:'],[style*='__variante__']").forEach(corregir);
      }
    }
  }).observe(document, { subtree: true, childList: true, attributes: true, attributeFilter: ["style", "src"] });

  // Frame rate and pause. 0 follows the display.
  const pedir = window.requestAnimationFrame.bind(window);
  let pausado = false, turno = 0, ultimo = 0, pedido = false, cola = new Map();
  const cuadro = (t) => {
    pedido = false;
    if (pausado) return;
    if (datos.fps > 0 && t - ultimo < 1000 / datos.fps - 3) return siguiente();
    ultimo = t;
    const ahora = cola;
    cola = new Map();
    for (const f of ahora.values()) {
      try { f(t); } catch (e) { console.error(e); }
    }
    if (cola.size) siguiente();
  };
  const siguiente = () => {
    if (!pedido && !pausado) { pedido = true; pedir(cuadro); }
  };
  window.requestAnimationFrame = (f) => { cola.set(++turno, f); siguiente(); return turno; };
  window.cancelAnimationFrame = (n) => { cola.delete(n); };

  // Page volume.
  const medios = new Set();
  const ajustar = (m) => { m.muted = datos.volumen === 0; if (datos.volumen > 0) m.volume = Math.min(1, datos.volumen / 100); };
  const tocar = HTMLMediaElement.prototype.play;
  HTMLMediaElement.prototype.play = function () { medios.add(this); ajustar(this); return tocar.call(this); };
  document.addEventListener("play", (e) => { medios.add(e.target); ajustar(e.target); }, true);
  let parados = [];

  // Wallpaper Engine API.
  const oyentes = [];
  window.wallpaperRegisterAudioListener = (f) => {
    if (typeof f !== "function") return;
    oyentes.push(f);
    if (canal && oyentes.length === 1) canal.postMessage("sonido");
  };
  window.wallpaperRequestRandomFileForProperty = (n, f) => { if (typeof f === "function") f(n, ""); };
  for (const n of ["Status", "Properties", "Thumbnail", "Playback", "Timeline"]) window[`wallpaperRegisterMedia${n}Listener`] = () => {};
  window.wallpaperMediaIntegration = { PLAYBACK_PLAYING: 1, PLAYBACK_PAUSED: 2, PLAYBACK_STOPPED: 0, playback: { PLAYING: 1, PAUSED: 2, STOPPED: 0 } };

  const avisar = (nombre, valor) => {
    const l = window.wallpaperPropertyListener;
    if (l && typeof l[nombre] === "function") {
      try { l[nombre](valor); } catch (e) { console.error(e); }
    }
  };
  if (arriba) {
    let intentos = 0;
    const propiedades = () => {
      // Some pages add their listener a while after loading.
      if (!window.wallpaperPropertyListener) return void (++intentos < 20 && setTimeout(propiedades, 250));
      avisar("applyGeneralProperties", { fps: datos.fps || 60 });
      avisar("applyUserProperties", datos.propiedades);
    };
    window.addEventListener("load", () => setTimeout(propiedades, 50));
  }
  if (canal) {
    canal.addEventListener("message", (e) => {
      const { sonido, pausa } = e.data || {};
      if (sonido) {
        for (const f of oyentes) {
          try { f(sonido); } catch (x) { console.error(x); }
        }
      }
      if (typeof pausa === "boolean" && pausa !== pausado) {
        pausado = pausa;
        avisar("setPaused", pausa);
        if (pausa) {
          parados = [...document.querySelectorAll("video,audio"), ...medios].filter((m) => !m.paused);
          parados.forEach((m) => m.pause());
        } else {
          parados.forEach((m) => tocar.call(m).catch(() => {}));
          parados = [];
          if (cola.size) siguiente();
        }
      }
    });
  }
})();
