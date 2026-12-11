(() => {
  const data = JSON.parse(document.getElementById('note-data').textContent);
  const title = document.getElementById('title');
  const tags = document.getElementById('tags');
  const status = document.getElementById('status');
  let dirty = false, timer = null, ed = null;

  const panel = document.getElementById('diagram-preview');
  const updatePreview = () => window.SNDiagrams && SNDiagrams.preview(ed.getMarkdown(), panel);

  const schedule = () => {
    updatePreview();
    dirty = true;
    status.textContent = 'Unsaved…';
    clearTimeout(timer);
    timer = setTimeout(() => save(false), 800);
  };

  async function save(keepalive) {
    if (!dirty) return;
    dirty = false;
    clearTimeout(timer);
    const payload = { id: data.id, title: title.value, tags: tags.value, body: ed.getMarkdown() };
    try {
      const r = await fetch('/note/save', {
        method: 'POST', keepalive,
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      });
      if (!r.ok) throw new Error(await r.text());
      if (!dirty) status.textContent = 'Saved';
    } catch (err) {
      dirty = true;
      status.textContent = 'Save failed, retrying…';
      timer = setTimeout(() => save(false), 3000);
    }
  }

  ed = SNEditor.mount(document.getElementById('editor'), {
    markdown: data.markdown,
    onChange: schedule,
    uploadImage: async file => {
      const r = await fetch('/api/images', { method: 'POST', body: file });
      if (!r.ok) throw new Error(await r.text());
      return (await r.json()).url;
    },
  });
  updatePreview();
  title.addEventListener('input', schedule);
  tags.addEventListener('input', schedule);
  document.addEventListener('keydown', e => {
    if ((e.ctrlKey || e.metaKey) && e.key === 's') { e.preventDefault(); dirty = true; save(false); }
  });
  document.addEventListener('visibilitychange', () => { if (document.visibilityState === 'hidden') save(true); });
  window.addEventListener('pagehide', () => save(true));
})();
