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

  // "Todo el saldo" writes the balance; the server checks it again.
  document.addEventListener('click', (e) => {
    // "Pagó todo", while booking, takes the price of the time on screen.
    const inicial = e.target.matches('[data-copiar-precio]');
    const formulario = e.target.form;
    const importe = inicial
      ? formulario.querySelector('.total')?.dataset.importe
      : e.target.matches('button') && e.target.dataset.importe;
    if (!importe) return;
    const campo = formulario.elements[inicial ? 'pago_importe' : 'importe'];
    campo.value = importe;
    campo.focus();
  });

  // Amounts: digits and up to two decimals. Phones already show the numeric
  // keyboard, but some add other symbols, and text can be pasted.
  const IMPORTE = /^\d{0,6}([.,]\d{0,2})?$/;
  let previo = { valor: '', cursor: 0 };
  document.addEventListener('beforeinput', (e) => {
    if (e.target.inputMode === 'decimal') previo = { valor: e.target.value, cursor: e.target.selectionStart };
  });
  document.addEventListener('input', (e) => {
    const campo = e.target;
    if (campo.inputMode !== 'decimal' || IMPORTE.test(campo.value)) return;
    campo.value = previo.valor;
    campo.setSelectionRange(previo.cursor, previo.cursor);
  });

  // A form opened by its own address has no HTMX (see `pagina_simple`), and
  // must not keep showing the price of another time.
  document.addEventListener('change', async (e) => {
    const nombres = ['fecha', 'hora_inicio', 'hora_fin'];
    const precio = e.target.closest('.hoja form')?.querySelector('.precio');
    if (!precio || !nombres.includes(e.target.name)) return;
    const datos = new FormData(precio.closest('form'));
    const campos = nombres.map((n) => [n, datos.get(n)]);
    const r = await fetch(`${precio.getAttribute('hx-get')}?${new URLSearchParams(campos)}`);
    if (r.ok && !r.redirected) precio.innerHTML = await r.text();
  });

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
  const ahora = document.querySelector('.linea-ahora');
  if (ahora) {
    const r = porId('rejilla');
    r.scrollTop = ahora.getBoundingClientRect().top - r.getBoundingClientRect().top - 200;
  }

  // A free stretch is one link; the point under the finger decides the start.
  const INTERVALO = 30;
  function horaEn(hueco, y) {
    const { inicio, fin } = hueco.dataset;
    const caja = hueco.getBoundingClientRect();
    const total = (fin - inicio) / INTERVALO;
    const fila = Math.floor(((y - caja.top) / caja.height) * total);
    const desde = Math.min(Math.max(fila, 0), total - 1);
    return { desde, alto: Math.min(2, total - desde), minutos: Number(inicio) + desde * INTERVALO };
  }
  function apuntar(e) {
    const hueco = e.target.closest?.('a.hueco');
    for (const otro of document.querySelectorAll('.apuntado')) {
      if (otro !== hueco) otro.classList.remove('apuntado');
    }
    if (!hueco) return;
    const { desde, alto, minutos } = horaEn(hueco, e.clientY);
    const h = Math.floor(minutos / 60);
    hueco.dataset.hora = `${h % 12 || 12}:${String(minutos % 60).padStart(2, '0')} ${h < 12 ? 'am' : 'pm'}`;
    hueco.style.setProperty('--desde', desde);
    hueco.style.setProperty('--alto', alto);
    hueco.classList.add('apuntado');
  }
  document.addEventListener('pointerdown', apuntar);
  document.addEventListener('pointermove', (e) => { if (e.pointerType === 'mouse') apuntar(e); });
  // The finger started a scroll, or the form is closed: nothing is chosen.
  const soltar = () => document.querySelector('.apuntado')?.classList.remove('apuntado');
  document.addEventListener('pointercancel', soltar);
  panel.addEventListener('close', soltar);
  document.addEventListener('htmx:configRequest', (e) => {
    const { elt, triggeringEvent: clic } = e.detail;
    // `detail` is 0 when the link was followed from the keyboard.
    if (!elt.matches('a.hueco') || !clic?.detail) return;
    const { minutos } = horaEn(elt, clic.clientY);
    const hora = [Math.floor(minutos / 60), minutos % 60].map((n) => String(n).padStart(2, '0')).join(':');
    e.detail.path = e.detail.path.replace(/hora=[\d:]+/, `hora=${hora}`);
  });

  document.addEventListener('click', (e) => {
    if (e.target.matches('.titulo input')) {
      // Desktop browsers only open the calendar from its icon, hidden here.
      try { e.target.showPicker(); } catch { /* the field still accepts typing */ }
      return;
    }
    const enlace = e.target.closest('#programa :is(.cabecera, .barra) a');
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

  // Changes made on another device: check every 30 s and when coming back.
  // An open panel waits, because its form writes into the current screen.
  const pantalla = () => porId('programa') ?? porId('ingresos');
  function refrescar() {
    if (document.visibilityState === 'visible' && !panel.open && pantalla()) {
      htmx.trigger(pantalla(), 'refrescar');
    }
  }
  setInterval(refrescar, 30_000);
  // Sent by the server after a payment or a mark of attended: the panel stays
  // open on the booking and the screen behind it shows the new state.
  document.addEventListener('programa-cambio', () => {
    if (pantalla()) htmx.trigger(pantalla(), 'refrescar');
  });
  document.addEventListener('visibilitychange', refrescar);
})();
