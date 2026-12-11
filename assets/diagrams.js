// Mermaid diagrams: renders ```mermaid blocks on note pages and a live preview in the editor.
(() => {
  const isDark = () => {
    const t = document.documentElement.dataset.theme;
    return ['dark', 'dracula', 'nord'].includes(t) || (t === 'auto' && matchMedia('(prefers-color-scheme: dark)').matches);
  };
  let seq = 0;
  const init = () => mermaid.initialize({
    startOnLoad: false, securityLevel: 'strict', theme: isDark() ? 'dark' : 'default', fontFamily: 'inherit',
    themeVariables: { xyChart: { plotColorPalette: '#db4c3f,#4f8ef7,#3fb27f,#f5a623,#9b59b6,#17a2b8' } },
  });

  async function renderInto(el, src) {
    const id = 'mmd' + (++seq);
    try {
      const { svg } = await mermaid.render(id, src);
      el.innerHTML = svg;
      el.classList.remove('mermaid-error');
    } catch (e) {
      document.getElementById('d' + id)?.remove(); // mermaid leaves a temp error node in <body>
      el.classList.add('mermaid-error');
      el.textContent = '';
      const msg = document.createElement('div');
      msg.className = 'mermaid-msg';
      msg.textContent = 'Diagram error: ' + String(e.message || e).split('\n')[0];
      const code = document.createElement('pre');
      code.textContent = src;
      el.append(msg, code);
    }
  }

  // Note view: replace <pre><code class="language-mermaid"> with rendered diagrams.
  async function renderPage() {
    const blocks = [...document.querySelectorAll('pre > code.language-mermaid')];
    if (!blocks.length) return;
    init();
    for (const code of blocks) {
      const host = document.createElement('div');
      host.className = 'mermaid-block';
      code.parentElement.replaceWith(host);
      await renderInto(host, code.textContent);
    }
  }

  // Editor: preview every ```mermaid fence of the markdown in a panel below the editor.
  let timer = null, last = '';
  function preview(markdown, panel) {
    const srcs = [];
    const re = /^```mermaid[^\n]*\n([\s\S]*?)^```/gm;
    for (let m; (m = re.exec(markdown)); ) srcs.push(m[1]);
    const key = srcs.join('\u0000');
    panel.hidden = srcs.length === 0;
    if (key === last) return;
    last = key;
    clearTimeout(timer);
    timer = setTimeout(async () => {
      init();
      panel.querySelectorAll('.mermaid-block').forEach(n => n.remove());
      for (const s of srcs) {
        const host = document.createElement('div');
        host.className = 'mermaid-block';
        panel.append(host);
        await renderInto(host, s);
      }
    }, 600);
  }

  window.SNDiagrams = { preview };
  renderPage();
})();
