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

export const renderMarkdown = (t) => DOMPurify.sanitize(marked.parse(t ?? ''), { USE_PROFILES: { html: true } });
