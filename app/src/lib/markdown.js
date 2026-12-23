// Markdown → safe HTML for chat replies and the file viewer.
import { marked } from 'marked';
import DOMPurify from 'dompurify';

marked.use({
  gfm: true,
  breaks: true,
  // only ~~double~~ tildes strike through: a single ~ is usually a home folder (~/.local/bin)
  tokenizer: {
    del(src) {
      if (src.startsWith('~') && !src.startsWith('~~')) return { type: 'text', raw: '~', text: '~' };
      return false;
    },
  },
});

const COPY_BTN = '<div class="code-bar"><button type="button" class="code-copy" title="Copy this block" aria-label="Copy code">Copy</button></div>';

// copyButtons: wrap every code block with a Copy button (the chat handles its click)
export const renderMarkdown = (t, { copyButtons = false } = {}) => {
  const html = DOMPurify.sanitize(marked.parse(t ?? ''), { USE_PROFILES: { html: true } });
  return copyButtons ? html.replaceAll('<pre>', `<div class="codeblk">${COPY_BTN}<pre>`).replaceAll('</pre>', '</pre></div>') : html;
};
