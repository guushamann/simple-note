(() => {
  // theme
  const sel = document.getElementById('theme');
  if (sel) {
    sel.value = localStorage.getItem('theme') || 'auto';
    sel.addEventListener('change', () => {
      localStorage.setItem('theme', sel.value);
      document.documentElement.dataset.theme = sel.value;
      if (document.querySelector('.mermaid-block')) location.reload(); // diagrams pick the theme at render time
    });
  }
  if ('serviceWorker' in navigator) navigator.serviceWorker.register('/sw.js').catch(() => {});

  // confirm dialogs (CSP forbids inline handlers)
  document.addEventListener('submit', e => {
    const msg = e.target.dataset && e.target.dataset.confirm;
    if (msg && !confirm(msg)) e.preventDefault();
  });

  // checklist drag & drop reordering
  let dragIdx = null;
  const item = el => el.closest && el.closest('li.item');
  const clear = () => document.querySelectorAll('.drop-before,.drop-after,.dragging').forEach(n => n.classList.remove('drop-before', 'drop-after', 'dragging'));
  document.addEventListener('mousedown', e => {
    const h = e.target.closest && e.target.closest('.handle');
    if (h) item(h).draggable = true;
  });
  document.addEventListener('dragstart', e => {
    const li = item(e.target);
    if (!li || !li.draggable) return;
    dragIdx = +li.dataset.idx;
    e.dataTransfer.effectAllowed = 'move';
    e.dataTransfer.setData('text/plain', String(dragIdx));
    li.classList.add('dragging');
  });
  document.addEventListener('dragover', e => {
    const li = item(e.target);
    if (dragIdx === null || !li) return;
    e.preventDefault();
    const r = li.getBoundingClientRect();
    const after = e.clientY > r.top + r.height / 2;
    document.querySelectorAll('.drop-before,.drop-after').forEach(n => n.classList.remove('drop-before', 'drop-after'));
    li.classList.add(after ? 'drop-after' : 'drop-before');
  });
  document.addEventListener('drop', e => {
    const li = item(e.target);
    if (dragIdx === null || !li) return;
    e.preventDefault();
    const r = li.getBoundingClientRect();
    const to = +li.dataset.idx + (e.clientY > r.top + r.height / 2 ? 1 : 0);
    const id = document.getElementById('cl').dataset.id;
    const from = dragIdx;
    dragIdx = null;
    clear();
    htmx.ajax('POST', '/list/move', { target: '#cl', swap: 'outerHTML', values: { id, from, to } });
  });
  document.addEventListener('dragend', () => {
    dragIdx = null;
    clear();
    document.querySelectorAll('li.item[draggable=true]').forEach(n => (n.draggable = false));
  });
})();
