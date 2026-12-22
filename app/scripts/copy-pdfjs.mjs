// pdf.js fonts / character maps / image decoders, served from /pdfjs/ (the file viewer needs them for some PDFs)
import { cpSync, existsSync, mkdirSync } from 'node:fs';
const src = 'node_modules/pdfjs-dist';
const dst = 'public/pdfjs';
mkdirSync(dst, { recursive: true });
for (const d of ['cmaps', 'standard_fonts', 'wasm', 'iccs']) if (existsSync(`${src}/${d}`)) cpSync(`${src}/${d}`, `${dst}/${d}`, { recursive: true });
