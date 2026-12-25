// Tidy up spoken text: sounds that are not words, repeated words, doubled punctuation. Careful on purpose: it only
// removes what is never meant, so nothing you really said goes missing. Pure (tested).
const SOUNDS = 'h+m+|m+h+m+|m{2,}|u+h+m*|u+m{2,}|e+r+m+|e+h+m+|ä+h*m+|ä+h+|e+u+h+|ö+h+m*';
// "um" and "er" are real words in German, so they only go when the text is not German
const GERMAN = /\b(ich|und|nicht|ist|das|die|der|ein|eine|wir|mit|auf|für)\b/gi;
// said twice by accident; "very very", "no no", "that that" can be meant
const STUTTER = 'i|the|a|an|to|and|we|it|is|so|but|in|of|my|you|your|this|for|on|with|if|when|can|should|will|would|then|because';

/** text = what the speech model heard; tidy = false gives it back as it is. */
export function cleanSpeech(text, tidy = true) {
  let t = String(text ?? '').replace(/\s+/g, ' ').trim();
  if (!tidy || !t) return t;
  const german = (t.match(GERMAN) ?? []).length >= 2;
  const sounds = german ? SOUNDS : `${SOUNDS}|um|er`;
  const B = '(?<![\\p{L}\\p{N}\'’-])';
  const E = '(?![\\p{L}\\p{N}\'’-])';
  // a sound with the commas or dots that belong to it: ", um," → ","  ·  "Um, I" → "I"  ·  "… uh. So" → "… So"
  t = t.replace(new RegExp(`([,.!?…]?)\\s*${B}(?:${sounds})${E}([,.!?…]*)`, 'giu'), (_, before, after) => {
    if (/[.!?…]/.test(before)) return before;
    if (/[.!?]/.test(after)) return after[0];
    return before && after ? before : '';
  });
  // the the → the; "I want, I want" → "I want" (two or three words said again)
  const one = new RegExp(`${B}(${STUTTER})(?:,?\\s+\\1)+${E}`, 'giu');
  const more = new RegExp(`${B}([\\p{L}'’]+(?:\\s+[\\p{L}'’]+){1,2})(?:,?\\s+\\1)+${E}`, 'giu');
  t = t.replace(one, '$1').replace(more, '$1');
  t = t.replace(/\s+([,.!?…])/g, '$1').replace(/,{2,}/g, ',').replace(/^[\s,.!?…]+/, '').replace(/\s{2,}/g, ' ').trim();
  // a sentence that lost its first word starts with a capital again
  return t.replace(/(^|[.!?]\s+)(\p{Ll})/gu, (_, a, b) => a + b.toUpperCase());
}

/** Put spoken text where the cursor is, with the spaces it needs. → { text, pos } */
export function insertSpoken(old, spoken, from = old.length, to = from) {
  const a = old.slice(0, from);
  const b = old.slice(to);
  const mid = (a && !/\s$/.test(a) ? ' ' : '') + spoken + (b && !/^[\s,.!?]/.test(b) ? ' ' : '');
  return { text: a + mid + b, pos: a.length + mid.length };
}

export const clock = (secs) => `${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, '0')}`;
export const megabytes = (n) => `${Math.round(n / 1e6)} MB`;
