import { ask } from './link.svelte.js';

/** Send a file to the computer; photos are made smaller first (Claude takes images up to 5 MB). */
export async function upload(file) {
  let blob = file;
  let name = file.name || 'photo.jpg';
  if (/^image\/(jpeg|png|webp|heic|heif)$/.test(file.type) && (file.size > 1_500_000 || /hei[cf]/.test(file.type))) {
    const img = await createImageBitmap(file);
    const k = Math.min(1, 2000 / Math.max(img.width, img.height));
    const c = document.createElement('canvas');
    c.width = Math.round(img.width * k);
    c.height = Math.round(img.height * k);
    c.getContext('2d').drawImage(img, 0, 0, c.width, c.height);
    blob = await new Promise((r) => c.toBlob(r, 'image/jpeg', 0.85));
    name = name.replace(/\.\w+$/, '') + '.jpg';
  }
  if (blob.size > 16_000_000) throw new Error('Files up to 16 MB can be sent from here.');
  const url = await new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(r.result);
    r.onerror = () => reject(new Error('That file could not be read.'));
    r.readAsDataURL(blob);
  });
  return { name, path: await ask('upload', { name, data: url.slice(url.indexOf(',') + 1) }) };
}
