import { Editor } from '@tiptap/core';
import StarterKit from '@tiptap/starter-kit';
import Image from '@tiptap/extension-image';
import { Table, TableRow, TableCell, TableHeader } from '@tiptap/extension-table';
import TaskList from '@tiptap/extension-task-list';
import TaskItem from '@tiptap/extension-task-item';
import { Markdown } from '@tiptap/markdown';

const BUTTONS = [
  ['B', 'Bold', e => e.chain().focus().toggleBold().run(), 'bold'],
  ['I', 'Italic', e => e.chain().focus().toggleItalic().run(), 'italic'],
  ['S', 'Strike', e => e.chain().focus().toggleStrike().run(), 'strike'],
  ['H1', 'Heading 1', e => e.chain().focus().toggleHeading({ level: 1 }).run(), ['heading', { level: 1 }]],
  ['H2', 'Heading 2', e => e.chain().focus().toggleHeading({ level: 2 }).run(), ['heading', { level: 2 }]],
  ['H3', 'Heading 3', e => e.chain().focus().toggleHeading({ level: 3 }).run(), ['heading', { level: 3 }]],
  ['•', 'Bullet list', e => e.chain().focus().toggleBulletList().run(), 'bulletList'],
  ['1.', 'Numbered list', e => e.chain().focus().toggleOrderedList().run(), 'orderedList'],
  ['☑', 'Task list', e => e.chain().focus().toggleTaskList().run(), 'taskList'],
  ['❝', 'Quote', e => e.chain().focus().toggleBlockquote().run(), 'blockquote'],
  ['</>', 'Code', e => e.chain().focus().toggleCodeBlock().run(), 'codeBlock'],
  ['—', 'Rule', e => e.chain().focus().setHorizontalRule().run(), null],
  ['🔗', 'Link', e => {
    const prev = e.getAttributes('link').href || '';
    const url = window.prompt('Link URL (empty to remove)', prev);
    if (url === null) return;
    if (url === '') e.chain().focus().unsetLink().run();
    else e.chain().focus().extendMarkRange('link').setLink({ href: url }).run();
  }, 'link'],
  ['◇', 'Mermaid diagram', e => e.chain().focus().insertContent({
    type: 'codeBlock', attrs: { language: 'mermaid' },
    content: [{ type: 'text', text: 'flowchart TD\n  A[Start] --> B{Choice}\n  B -->|yes| C[Done]\n  B -->|no| A' }],
  }).run(), null],
  ['▦', 'Table', e => e.chain().focus().insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run(), null],
];

function mount(el, { markdown = '', onChange, uploadImage } = {}) {
  const bar = document.createElement('div');
  bar.className = 'ed-toolbar';
  const host = document.createElement('div');
  host.className = 'ed-body';
  el.append(bar, host);

  const insertImages = async (files) => {
    for (const f of files) {
      if (!f.type.startsWith('image/') || !uploadImage) continue;
      try {
        const url = await uploadImage(f);
        editor.chain().focus().setImage({ src: url, alt: f.name }).run();
      } catch (err) { alert('Image upload failed: ' + err.message); }
    }
  };

  const editor = new Editor({
    element: host,
    extensions: [
      StarterKit.configure({ link: { openOnClick: false } }),
      Image,
      Table, TableRow, TableHeader, TableCell,
      TaskList, TaskItem.configure({ nested: true }),
      Markdown,
    ],
    content: markdown,
    contentType: 'markdown',
    editorProps: {
      handlePaste(_v, ev) {
        const files = [...(ev.clipboardData?.files || [])].filter(f => f.type.startsWith('image/'));
        if (!files.length) return false;
        insertImages(files); return true;
      },
      handleDrop(_v, ev) {
        const files = [...(ev.dataTransfer?.files || [])].filter(f => f.type.startsWith('image/'));
        if (!files.length) return false;
        insertImages(files); return true;
      },
    },
    onUpdate: () => onChange && onChange(editor.getMarkdown()),
    onTransaction: () => refresh(),
  });

  const btns = BUTTONS.map(([label, title, run, active]) => {
    const b = document.createElement('button');
    b.type = 'button'; b.textContent = label; b.title = title;
    b.addEventListener('mousedown', ev => ev.preventDefault());
    b.addEventListener('click', () => run(editor));
    bar.append(b);
    return [b, active];
  });
  const imgBtn = document.createElement('button');
  imgBtn.type = 'button'; imgBtn.textContent = '🖼'; imgBtn.title = 'Insert image';
  const picker = document.createElement('input');
  picker.type = 'file'; picker.accept = 'image/*'; picker.multiple = true; picker.hidden = true;
  picker.addEventListener('change', () => { insertImages([...picker.files]); picker.value = ''; });
  imgBtn.addEventListener('click', () => picker.click());
  bar.append(imgBtn, picker);

  function refresh() {
    for (const [b, a] of btns) {
      if (!a) continue;
      const on = Array.isArray(a) ? editor.isActive(a[0], a[1]) : editor.isActive(a);
      b.classList.toggle('on', on);
    }
  }
  return { editor, getMarkdown: () => editor.getMarkdown() };
}

export { mount };
