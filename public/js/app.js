// Small additions on top of HTMX, which does all the loading and swapping.
(() => {
  'use strict';

  const porId = (id) => document.getElementById(id);
  const panel = porId('panel');
  if (!panel) return;

  // ---- Panel ----

  document.addEventListener('htmx:afterSwap', (e) => {
    const destino = e.detail.target;
    if (destino.id === 'panel-contenido') {
      if (!panel.open) panel.showModal();
      else panel.scrollTop = 0;
      panel.querySelector('[aria-invalid]')?.focus();
    } else if (destino.id === 'aviso') {
      mostrarAviso();
    }
  });
  // Sent by the server once a change is saved.
  document.addEventListener('panel-cerrar', () => panel.close());

  // Capture phase: runs before HTMX follows the link of the close button.
  panel.addEventListener('click', (e) => {
    const cerrar = e.target.closest('[data-cerrar]');
    // A tap outside closes the panel, but never loses a form being filled.
    const fuera = e.target === panel && !panel.querySelector('form');
    if (!cerrar && !fuera) return;
    e.preventDefault();
    e.stopPropagation();
    panel.close();
  }, true);

  // Changing the start keeps the length of the booking.
  let inicioPrevio = -1;
  panel.addEventListener('focusin', (e) => {
    if (e.target.name === 'hora_inicio') inicioPrevio = e.target.selectedIndex;
  });
  panel.addEventListener('change', (e) => {
    if (e.target.name !== 'hora_inicio') return;
    // Both lists start with "Elegir"; the same index is 30 minutes later in "Hasta".
    const inicio = e.target.selectedIndex;
    const fin = e.target.form.elements.hora_fin;
    if (inicio > 0) {
      const largo = inicioPrevio > 0 && fin.selectedIndex >= inicioPrevio
        ? fin.selectedIndex - inicioPrevio
        : 1;
      fin.selectedIndex = Math.min(inicio + largo, fin.options.length - 1);
    }
    inicioPrevio = inicio;
  });

  // ---- Notices ----

  // Shown again each time, to stay above a panel opened in between.
  function mostrarAviso() {
    const aviso = porId('aviso');
    if (aviso.matches(':popover-open')) aviso.hidePopover();
    aviso.showPopover();
  }
  document.addEventListener('htmx:oobAfterSwap', (e) => {
    if (e.detail.target.id === 'aviso') mostrarAviso();
  });
  function sinConexion(e) {
    // The automatic refresh fails quietly and tries again later.
    if (e.detail.requestConfig?.triggeringEvent?.type === 'refrescar') return;
    const p = document.createElement('p');
    p.className = 'error';
    p.setAttribute('role', 'alert');
    p.textContent = 'Sin conexión con el sistema. Revisa el Wi-Fi e inténtalo otra vez.';
    porId('aviso').replaceChildren(p);
    mostrarAviso();
  }
  document.addEventListener('htmx:sendError', sinConexion);
  document.addEventListener('htmx:timeout', sinConexion);

  // ---- Schedule ----

  // Keep the same time of day on screen when the schedule is replaced.
  let posicion = null;
  document.addEventListener('htmx:beforeSwap', (e) => {
    if (e.detail.target.id !== 'programa') return;
    const r = porId('rejilla');
    posicion = {
      vista: porId('programa').className,
      arriba: r.scrollTop / r.scrollHeight,
      izquierda: r.scrollLeft,
    };
  });
  document.addEventListener('htmx:afterSwap', () => {
    const r = porId('rejilla');
    if (!posicion || !r) return;
    r.scrollTop = posicion.arriba * r.scrollHeight;
    if (porId('programa').className === posicion.vista) r.scrollLeft = posicion.izquierda;
    posicion = null;
  });

  // First load: start a little above the current time.
  const ahora = document.querySelector('.eje .ahora');
  if (ahora) porId('rejilla').scrollTop = ahora.offsetTop - 160;

  document.addEventListener('click', (e) => {
    if (e.target.matches('.semana-actual input')) {
      // Desktop browsers only open the calendar from its icon, hidden here.
      try { e.target.showPicker(); } catch { /* the field still accepts typing */ }
      return;
    }
    const enlace = e.target.closest('#programa .cabecera a');
    if (!enlace) return;
    const { dir } = enlace.dataset;
    if (dir) document.documentElement.dataset.dir = dir;
    else delete document.documentElement.dataset.dir;
  }, true);

  // Swipe between days. In the week view the swipe already moves between courts.
  let toque = null;
  document.addEventListener('touchstart', (e) => {
    const dentro = e.touches.length === 1 && e.target.closest('.dia .rejilla');
    toque = dentro ? { x: e.touches[0].clientX, y: e.touches[0].clientY } : null;
  }, { passive: true });
  document.addEventListener('touchend', (e) => {
    if (!toque) return;
    const dx = e.changedTouches[0].clientX - toque.x;
    const dy = e.changedTouches[0].clientY - toque.y;
    toque = null;
    if (Math.abs(dx) < 60 || Math.abs(dx) < Math.abs(dy) * 2) return;
    porId(dx < 0 ? 'dia-siguiente' : 'dia-anterior')?.click();
  }, { passive: true });

  // Bookings made on another device: check every 30 s and when coming back.
  // An open panel waits, because its form writes into the current schedule.
  function refrescar() {
    if (document.visibilityState === 'visible' && !panel.open && porId('programa')) {
      htmx.trigger('#programa', 'refrescar');
    }
  }
  setInterval(refrescar, 30_000);
  document.addEventListener('visibilitychange', refrescar);
})();
