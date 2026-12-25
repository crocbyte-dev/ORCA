// Chat view logic (pure, tested): Claude Code stream-json events and transcript lines → chat items.
//
// item kinds:
//   { kind: 'user', key, text, images: [{ mediaType, data } | { path }], yeacrew: null | { title, body } }
//   { kind: 'assistant', key, msgId, model, blocks: [ { type: 'text', text } | { type: 'thinking' }
//       | { type: 'tool', id, name, input, result, isError, done } ] }
//   { kind: 'note', key, text, tone }            (stopped, errors, session restarts)

import { PERM_MODES, describeChat, shortModel } from './logic.js';

let seq = 0;
const key = (p) => `${p}${++seq}`;

export function newChat() {
  return {
    items: [],
    busy: false,
    perms: [], // [{ requestId, tool, input, suggestions, description }]
    live: null, // { msgId, blocks: { [index]: { type, text } } } while a reply streams
    model: '',
    sessionId: '',
    rate: null, // { util5h, resetsAt, util7d, resets7d }
    turnTokens: null,
    queued: 0,
    started: false,
    // from Claude Code's `initialize` answer
    models: [], // [{ value, resolvedModel, displayName, description, supportedEffortLevels, supportsAutoMode }]
    agents: [], // [{ name, description, model }] Claude Code's agent types
    commands: [], // [{ name, description, argumentHint }]
    permMode: '', // default | acceptEdits | auto | plan | bypassPermissions | dontAsk
    ctx: null, // { used, max, pct, compactAt, cats: [{ name, tokens }] }
    suggestion: '', // Claude's predicted next prompt (prompt_suggestion), if it sends one
    lastUuid: '', // transcript id of the newest line: an edited prompt forks the session after it
    todos: null, // latest TodoWrite list
  };
}

// ---------- Yeacrew's own protocol messages show as small system cards ----------
const YEACREW_KINDS = [
  [/^Handoff notes for you/, 'Handoff delivered'],
  [/^New posts in your team channel/, 'Team posts delivered'],
  [/^(You have about .*tokens left today — be brief\.\s*)?Please write a handoff note/, 'Asked for a handoff'],
  [/^(You have about .*tokens left today — be brief\.\s*)?\S+ \d+: (please post|what's next)/, 'Team check'],
  [/^Budget check:/, 'Budget check'],
  [/^Your role in this project/, 'Role instructions'],
];

/** Yeacrew-written user messages → { title, body } (else null). */
export function ownMessage(text) {
  const t = (text ?? '').trim();
  for (const [rx, title] of YEACREW_KINDS) if (rx.test(t)) return { title, body: t.replace(/\n\n\(Time now: [^)]*\)\s*$/, '') };
  return null;
}

// ---------- content helpers ----------
/** Messages Yeacrew typed into a terminal come back wrapped in <pasted_content …> … </pasted_content …>. */
export function unwrapPaste(t) {
  return (t ?? '').replace(/^\s*<pasted_content[^>]*>\s*/, '').replace(/\s*<\/pasted_content[^>]*>\s*$/, '');
}

function textOf(content) {
  if (typeof content === 'string') return content;
  if (!Array.isArray(content)) return '';
  return content
    .filter((b) => b?.type === 'text')
    .map((b) => b.text)
    .join('\n');
}

/** Tool result content → plain text (capped). */
export function resultText(content, max = 6000) {
  let t = typeof content === 'string' ? content : Array.isArray(content) ? content.map((b) => (b?.type === 'text' ? b.text : b?.type === 'image' ? '[image]' : '')).join('\n') : '';
  if (t.length > max) t = t.slice(0, max) + `\n… (${t.length - max} more characters)`;
  return t;
}

/** One line describing a tool call: "Read  src/App.svelte". */
export function toolSummary(name, input = {}) {
  const i = input ?? {};
  const pick = () => i.file_path ?? i.path ?? i.notebook_path ?? i.command ?? i.pattern ?? i.url ?? i.query ?? i.description ?? i.prompt ?? '';
  switch (name) {
    case 'Bash':
      return i.command ?? '';
    case 'Read':
      return `${i.file_path ?? ''}${i.offset ? ` (from line ${i.offset})` : ''}`;
    case 'Grep':
      return `${i.pattern ?? ''}${i.path ? `  in ${i.path}` : ''}`;
    case 'TodoWrite':
      return `${(i.todos ?? []).length} to-dos`;
    case 'Task':
    case 'Agent':
      return `${i.subagent_type ? i.subagent_type + ': ' : ''}${i.description ?? ''}`;
    default: {
      const v = pick();
      return typeof v === 'string' ? v : JSON.stringify(v ?? '').slice(0, 120);
    }
  }
}

/** Edit / MultiEdit / Write input → diff lines [{ t: '-' | '+' | ' ', s }], capped. */
export function toolDiff(name, input = {}, max = 60) {
  const out = [];
  const add = (t, text) => {
    for (const s of String(text ?? '').split('\n')) out.push({ t, s });
  };
  if (name === 'Edit') {
    add('-', input.old_string);
    add('+', input.new_string);
  } else if (name === 'MultiEdit') {
    for (const e of input.edits ?? []) {
      add('-', e.old_string);
      add('+', e.new_string);
    }
  } else if (name === 'Write') add('+', input.content);
  else return null;
  const more = out.length - max;
  return { lines: out.slice(0, max), more: Math.max(0, more), added: out.filter((l) => l.t === '+').length, removed: out.filter((l) => l.t === '-').length };
}

// ---------- building the chat ----------
function findTool(chat, id) {
  for (let i = chat.items.length - 1; i >= 0; i--) {
    const it = chat.items[i];
    if (it.kind !== 'assistant') continue;
    const b = it.blocks.find((x) => x.type === 'tool' && x.id === id);
    if (b) return b;
  }
  return null;
}

function addAssistant(chat, msg, uuid = '') {
  if (uuid) chat.lastUuid = uuid;
  for (const b of msg.content ?? []) if (b?.type === 'tool_use' && b.name === 'TodoWrite' && Array.isArray(b.input?.todos)) chat.todos = b.input.todos;
  const id = msg.id ?? key('m');
  let it = chat.items.findLast?.((x) => x.kind === 'assistant' && x.msgId === id) ?? [...chat.items].reverse().find((x) => x.kind === 'assistant' && x.msgId === id);
  if (!it) {
    it = { kind: 'assistant', key: key('a'), msgId: id, model: msg.model ?? '', blocks: [] };
    chat.items.push(it);
  }
  for (const b of msg.content ?? []) {
    if (b.type === 'text') {
      if (b.text?.trim()) it.blocks.push({ type: 'text', text: b.text });
    } else if (b.type === 'thinking' || b.type === 'redacted_thinking') {
      if (!it.blocks.some((x) => x.type === 'thinking')) it.blocks.push({ type: 'thinking', text: b.thinking ?? '' });
    } else if (b.type === 'tool_use') {
      if (!it.blocks.some((x) => x.type === 'tool' && x.id === b.id))
        it.blocks.push({ type: 'tool', id: b.id, name: b.name, input: b.input ?? {}, result: null, isError: false, done: false });
    }
  }
  if (!it.blocks.length) chat.items.splice(chat.items.indexOf(it), 1);
}

function addUser(chat, msg, { echo = false, uuid = '', parentUuid = '' } = {}) {
  const content = msg.content;
  // tool results belong to the tool cards
  if (Array.isArray(content) && content.some((b) => b?.type === 'tool_result')) {
    for (const b of content) {
      if (b?.type !== 'tool_result') continue;
      const tool = findTool(chat, b.tool_use_id);
      if (tool) Object.assign(tool, { result: resultText(b.content), isError: !!b.is_error, done: true });
    }
    if (uuid) chat.lastUuid = uuid;
    return;
  }
  const text = unwrapPaste(textOf(content));
  const images = Array.isArray(content) ? content.filter((b) => b?.type === 'image').map((b) => ({ mediaType: b.source?.media_type, data: b.source?.data })) : [];
  if (!text.trim() && !images.length) return;
  if (/^<(command-name|local-command-stdout|command-message)>/.test(text.trim())) return; // slash-command plumbing
  // a message we sent ourselves comes back only from history; live, it is already shown
  if (echo) return;
  chat.items.push({ kind: 'user', key: key('u'), text, images, yeacrew: ownMessage(text), uuid, parentUuid: parentUuid || chat.lastUuid });
  if (uuid) chat.lastUuid = uuid;
}

/** Transcript lines (from chat_history) → items. */
export function fromHistory(chat, lines) {
  chat.items = [];
  chat.lastUuid = '';
  for (const l of lines ?? []) {
    if (l.type === 'assistant') addAssistant(chat, l.message ?? {}, l.uuid);
    else if (l.type === 'user') addUser(chat, l.message ?? {}, { uuid: l.uuid, parentUuid: l.parentUuid });
    if (l.uuid) chat.lastUuid = l.uuid;
  }
  for (const it of chat.items) if (it.kind === 'assistant') for (const b of it.blocks) if (b.type === 'tool') b.done = true;
  return chat;
}

/** You send a message: show it right away (Claude does not echo it). */
export function addOwnMessage(chat, text, images = []) {
  chat.items.push({ kind: 'user', key: key('u'), text, images, yeacrew: ownMessage(text), queued: chat.busy, uuid: '', parentUuid: '', own: true });
  if (chat.busy) chat.queued++;
  chat.busy = true;
  chat.suggestion = '';
}

/** Apply one stream-json event. Returns a hint for the UI: 'perm' | 'done' | null. */
export function applyEvent(chat, ev) {
  switch (ev?.type) {
    case 'system':
      if (ev.subtype === 'init') {
        chat.model = ev.model ?? chat.model;
        chat.sessionId = ev.session_id ?? chat.sessionId;
        if (ev.permissionMode) chat.permMode = ev.permissionMode;
        chat.started = true;
        return 'init';
      }
      if (ev.subtype === 'status' && ev.permissionMode) chat.permMode = ev.permissionMode;
      return null;
    case 'stream_event': {
      const e = ev.event ?? {};
      if (e.type === 'message_start') chat.live = { msgId: e.message?.id, blocks: {} };
      else if (e.type === 'content_block_start' && chat.live) chat.live.blocks[e.index] = { type: e.content_block?.type, text: '' };
      else if (e.type === 'content_block_delta' && chat.live) {
        const b = (chat.live.blocks[e.index] ??= { type: 'text', text: '' });
        if (e.delta?.type === 'text_delta') b.text += e.delta.text ?? '';
        if (e.delta?.type === 'thinking_delta') b.type = 'thinking';
      } else if (e.type === 'content_block_stop' && chat.live) delete chat.live.blocks[e.index];
      else if (e.type === 'message_stop') chat.live = null;
      chat.busy = true;
      return null;
    }
    case 'assistant':
      addAssistant(chat, ev.message ?? {}, ev.parent_tool_use_id ? '' : ev.uuid);
      chat.busy = true;
      return null;
    case 'user': {
      // --replay-user-messages: our own message comes back with its transcript id (needed to edit it later)
      if (ev.isReplay) {
        const own = chat.items.find((it) => it.kind === 'user' && it.own && !it.uuid);
        if (own && ev.uuid) {
          own.uuid = ev.uuid;
          own.parentUuid = chat.lastUuid;
          chat.lastUuid = ev.uuid;
        }
        return null;
      }
      if (ev.parent_tool_use_id) return null; // a subagent's inner conversation
      addUser(chat, ev.message ?? {}, { echo: !Array.isArray(ev.message?.content) || !ev.message.content.some((b) => b?.type === 'tool_result'), uuid: ev.uuid });
      return null;
    }
    case 'control_response':
      return controlResponse(chat, ev.response ?? {});
    case 'prompt_suggestion': {
      const t = ev.suggestion ?? ev.prompt ?? ev.text ?? '';
      if (typeof t === 'string') chat.suggestion = t.trim();
      return null;
    }
    case 'control_request': {
      const r = ev.request ?? {};
      if (r.subtype === 'can_use_tool')
        chat.perms.push({ requestId: ev.request_id, tool: r.tool_name, input: r.input ?? {}, suggestions: r.permission_suggestions ?? [], description: r.description ?? '' });
      return 'perm';
    }
    case 'result': {
      chat.live = null;
      if (chat.queued > 0) chat.queued--;
      else chat.busy = false;
      for (const it of chat.items) if (it.kind === 'user' && it.queued && chat.queued === 0) it.queued = false;
      chat.turnTokens = ev.usage ?? null;
      if (ev.subtype === 'error_during_execution') chat.items.push({ kind: 'note', key: key('n'), text: 'Stopped.', tone: 'muted' });
      else if (ev.is_error) chat.items.push({ kind: 'note', key: key('n'), text: ev.result || 'Something went wrong.', tone: 'error' });
      // anything still "running" from that turn is over
      for (const it of chat.items) if (it.kind === 'assistant') for (const b of it.blocks) if (b.type === 'tool' && !b.done) b.done = true;
      return 'done';
    }
    case 'rate_limit_event': {
      const u = ev.rate_limit_info?.unifiedWindows ?? {};
      const w = u.five_hour;
      const wk = u.seven_day;
      if (w || wk)
        chat.rate = {
          util5h: w?.utilization ?? chat.rate?.util5h ?? null,
          resetsAt: w?.resetsAt ?? chat.rate?.resetsAt ?? null,
          util7d: wk?.utilization ?? chat.rate?.util7d ?? null,
          resets7d: wk?.resetsAt ?? chat.rate?.resets7d ?? null,
        };
      return 'rate';
    }
    default:
      return null;
  }
}

// ---------- what we send ----------
export const userLine = (text, images = []) =>
  JSON.stringify({
    type: 'user',
    message: {
      role: 'user',
      content: [
        ...images.map((im) => ({ type: 'image', source: { type: 'base64', media_type: im.mediaType, data: im.data } })),
        ...(text ? [{ type: 'text', text }] : []),
      ],
    },
  });

/** Answer a permission request. decision: 'allow' | 'always' | 'deny'. */
export function permLine(perm, decision, reason = '') {
  const response =
    decision === 'deny'
      ? { behavior: 'deny', message: reason || 'The user denied this. Ask them or try another way.' }
      : {
          behavior: 'allow',
          updatedInput: perm.input,
          ...(decision === 'always' ? { updatedPermissions: (perm.suggestions ?? []).filter((s) => s.type === 'addRules') } : {}),
        };
  return JSON.stringify({ type: 'control_response', response: { subtype: 'success', request_id: perm.requestId, response } });
}

/** AskUserQuestion answered from the chat: allow with the chosen labels as answers. */
export function answerLine(perm, answers) {
  return JSON.stringify({
    type: 'control_response',
    response: { subtype: 'success', request_id: perm.requestId, response: { behavior: 'allow', updatedInput: { ...perm.input, answers } } },
  });
}

export const interruptLine = (id) => JSON.stringify({ type: 'control_request', request_id: id, request: { subtype: 'interrupt' } });

/** "always allow" label: the rule Claude Code suggested, e.g. "Bash(./gradlew clean)". */
export function alwaysLabel(perm) {
  const r = (perm.suggestions ?? []).find((s) => s.type === 'addRules')?.rules?.[0];
  return r ? `${r.toolName}${r.ruleContent ? `(${r.ruleContent})` : ''}` : '';
}

/** The text a file attachment adds to a message (images go as image blocks instead). */
export function filesNote(paths) {
  return paths.length ? `\n\nAttached files (read them as needed):\n${paths.map((p) => `- ${p}`).join('\n')}` : '';
}

export const isImagePath = (p) => /\.(png|jpe?g|gif|webp)$/i.test(p ?? '');

// ---------- control requests Yeacrew sends (answers come back as control_response with the same id) ----------
let reqSeq = 0;
/** kind: init | model | mode | effort | ctx — the id carries it so the answer can be routed. */
export function ctrlLine(kind, request) {
  return JSON.stringify({ type: 'control_request', request_id: `${kind}-${++reqSeq}`, request });
}
export const initLine = () => ctrlLine('init', { subtype: 'initialize' });
export const modelLine = (model) => ctrlLine('model', { subtype: 'set_model', model });
export const modeLine = (mode) => ctrlLine('mode', { subtype: 'set_permission_mode', mode });
export const effortLine = (level) => ctrlLine('effort', { subtype: 'apply_flag_settings', settings: { effortLevel: level || null } });
export const ctxLine = () => ctrlLine('ctx', { subtype: 'get_context_usage' });

function controlResponse(chat, r) {
  const kind = String(r.request_id ?? '').split('-')[0];
  if (r.subtype === 'error') {
    if (kind !== 'ctx') chat.items.push({ kind: 'note', key: key('n'), text: `Claude Code said no: ${r.error ?? 'unknown error'}`, tone: 'error' });
    return 'ctl-error';
  }
  const v = r.response ?? {};
  if (kind === 'init') {
    chat.models = Array.isArray(v.models) ? v.models : [];
    chat.agents = Array.isArray(v.agents) ? v.agents : [];
    chat.commands = (Array.isArray(v.commands) ? v.commands : []).filter((c) => c?.name && !HIDDEN_COMMANDS.has(c.name));
    if (v.current_permission_mode) chat.permMode = v.current_permission_mode;
    return 'init-done';
  }
  if (kind === 'model' && v.model) chat.model = v.model;
  if (kind === 'mode' && v.mode) chat.permMode = v.mode;
  if (kind === 'ctx') chat.ctx = contextOf(v);
  return kind;
}

/** get_context_usage answer → { used, max, pct, compactAt, cats } */
export function contextOf(v) {
  if (!v || typeof v.totalTokens !== 'number') return null;
  const max = v.maxTokens || v.rawMaxTokens || 0;
  const cats = (v.categories ?? []).filter((c) => c.kind !== 'free' && !/free space|autocompact buffer/i.test(c.name) && c.tokens > 0).map((c) => ({ name: c.name, tokens: c.tokens }));
  return { used: v.totalTokens, max, pct: max ? v.totalTokens / max : 0, compactAt: v.isAutoCompactEnabled ? v.autoCompactThreshold ?? null : null, cats };
}

// slash commands that would pull the session out from under Yeacrew (it tracks sessions by id) or need a full TUI
export const HIDDEN_COMMANDS = new Set(['clear', 'exit', 'quit', 'resume', 'login', 'logout', 'heapdump', 'ide', 'terminal-setup', 'vim', 'theme', 'color', 'remote-control', 'teleport', 'install-github-app', 'upgrade', 'mobile', 'desktop', 'chrome', 'stickers']);

/** Text typed so far is a slash command being picked ("/com" → matches), else null. */
export function slashQuery(text) {
  const m = /^\/([\w:.-]*)$/.exec(text ?? '');
  return m ? m[1].toLowerCase() : null;
}
export function filterCommands(commands, q, max = 12) {
  const a = [];
  const b = [];
  for (const c of commands ?? []) {
    const n = c.name.toLowerCase();
    if (n.startsWith(q)) a.push(c);
    else if (q && (n.includes(q) || (q.length >= 3 && (c.description ?? '').toLowerCase().includes(q)))) b.push(c);
  }
  return [...a, ...b].slice(0, max);
}

/** The "@word" right before the caret: { start, q } or null. */
export function mentionAt(text, caret) {
  const before = (text ?? '').slice(0, caret);
  const m = /(^|\s)@([^\s@]*)$/.exec(before);
  return m ? { start: before.length - m[2].length - 1, q: m[2].toLowerCase() } : null;
}
/** Files matching an @-query: name matches first, then path matches; shorter paths first. */
export function filterFiles(files, q, max = 12) {
  if (!q) return (files ?? []).slice(0, max);
  const name = [];
  const path = [];
  for (const f of files ?? []) {
    const l = f.toLowerCase();
    const base = l.slice(l.lastIndexOf('/') + 1);
    if (base.includes(q)) name.push(f);
    else if (l.includes(q)) path.push(f);
  }
  const by = (x, y) => x.length - y.length || (x < y ? -1 : 1);
  return [...name.sort(by), ...path.sort(by)].slice(0, max);
}

/**
 * Suggested replies for the last answer, made locally (no tokens): numbered options when the reply ends by
 * asking you to pick one, "Yes, go ahead" / "Not yet" for a yes-or-no question. Claude's own prediction
 * (prompt_suggestion) comes first when it sends one.
 */
export function suggestReplies(text, claudeSuggestion = '') {
  const out = [];
  const add = (label, send = label) => {
    if (label && !out.some((o) => o.send === send)) out.push({ label, send });
  };
  if (claudeSuggestion) add(claudeSuggestion.length > 60 ? claudeSuggestion.slice(0, 57) + '…' : claudeSuggestion, claudeSuggestion);
  const t = (text ?? '').trim();
  if (!t) return out;
  const paras = t.split(/\n\s*\n/);
  const last = paras[paras.length - 1].trim();
  const tail = paras.slice(-4).join('\n');
  const asks = /\?\s*(\*\*)?\s*$/.test(last) || /\?\s*$/m.test(last);
  if (!asks) return out;
  // numbered options near the end ("1. foo", "**2.** bar", "3) baz", "Option A:")
  const opts = [...tail.matchAll(/^\s*(?:[-*]\s*)?(?:\*\*)?(?:option\s+)?(\d|[A-D])[.):](?:\*\*)?\s+(.+)$/gim)].map((m) => ({ n: m[1], what: m[2].replace(/\*\*/g, '').replace(/[`_]/g, '').trim() }));
  const pickQ = /\b(which|pick|choose|prefer|option|one of)\b/i.test(last);
  if (opts.length >= 2 && opts.length <= 6 && pickQ) {
    for (const o of opts) add(`${o.n} · ${o.what.length > 28 ? o.what.slice(0, 26) + '…' : o.what}`, o.n);
    return out;
  }
  if (/\b(should i|shall i|want me to|do you want|would you like|ready to|go ahead|proceed|ok to|okay to|start\??|continue\??|sound good|good to go|confirm)\b/i.test(last)) {
    add('Yes, go ahead');
    add('Not yet — wait');
  }
  return out;
}

/** Where an edited prompt forks the session: the transcript line before it (null = cannot edit). */
export const editPoint = (it) => (it?.kind === 'user' && !it.yeacrew && !it.queued && it.parentUuid ? it.parentUuid : null);

/** Text of a chat item for copy / search. */
export function itemText(it) {
  if (!it) return '';
  if (it.kind === 'user') return it.yeacrew ? `${it.yeacrew.title}\n${it.yeacrew.body}` : it.text ?? '';
  if (it.kind === 'assistant') return it.blocks.map((b) => (b.type === 'text' ? b.text : b.type === 'tool' ? `${b.name} ${toolSummary(b.name, b.input)}` : '')).filter(Boolean).join('\n');
  return it.text ?? '';
}

/** Absolute file path the UI can open in the viewer (from a link or `code`), else null. */
export function filePathOf(s) {
  let t = String(s ?? '').trim();
  let url = false;
  if (t.startsWith('file://')) {
    try {
      t = decodeURIComponent(t.slice(7)).replace(/^\/(?=[A-Za-z]:\/)/, '');
      url = true;
    } catch {
      return null;
    }
  }
  t = t.replace(/:\d+(:\d+)?$/, ''); // "file.js:12"
  return (url ? /^(\/|[A-Za-z]:\/)[^<>"|*?\n]+\.[A-Za-z0-9]{1,8}$/ : /^(\/|~[\\/]|[A-Za-z]:[\\/])[^\s<>"|*?]+\.[A-Za-z0-9]{1,8}$/).test(t) ? t : null;
}

// ---------- 1.11: what a chat runs with (the chat box here and the phone show the same) ----------
const EFFORT_HINT = { low: 'Fastest, fewest tokens', medium: 'Balanced', high: 'Thinks more', xhigh: 'Thinks a lot', max: 'Deepest thinking, most tokens' };
/** tab + its chat + provider → the choices and what is chosen now. */
export function chatSetup(tab, chat, prov = null, provModels = []) {
  const models = tab.provider ? provModels : chat?.models ?? [];
  const args = tab.args ?? [];
  const i = args.lastIndexOf('--model');
  const argModel = i >= 0 ? args[i + 1] : '';
  // the model this session runs: picked here, else what Claude reported, else the role's --model, else the default
  const cur =
    models.find((m) => m.value === tab.opts?.model) ??
    (tab.provider ? models.find((m) => m.value === chat?.model) : null) ??
    models.find((m) => m.resolvedModel === chat?.model && m.value !== 'default') ??
    models.find((m) => m.value === argModel) ??
    (!chat?.model && !argModel ? models.find((m) => m.value === 'default') : null) ??
    null;
  const mode = chat?.permMode || tab.opts?.mode || 'default';
  const known = chat?.permMode || tab.opts?.mode || (chat?.started || models.length ? 'default' : null);
  const levels = (cur ?? models[0])?.supportedEffortLevels ?? ['low', 'medium', 'high', 'xhigh', 'max'];
  const segments = describeChat({
    model: cur?.displayName?.replace(/ \(.*\)$/, '') || shortModel(chat?.model) || argModel,
    provider: prov?.name,
    effort: prov ? '' : tab.opts?.effort,
    mode: known,
    ctx: chat?.ctx,
    budget: null,
  });
  const sections = !models.length
    ? []
    : [
        { key: 'model', label: 'Model', value: cur?.value ?? null, items: models.map((m) => ({ value: m.value, label: m.displayName ?? m.value, hint: m.description })) },
        ...(prov ? [] : [{ key: 'effort', label: 'Effort', value: tab.opts?.effort ?? '', items: [{ value: '', label: 'Default', hint: "The model's own default" }, ...levels.map((l) => ({ value: l, label: l[0].toUpperCase() + l.slice(1), hint: EFFORT_HINT[l] ?? '' }))] }]),
        { key: 'mode', label: 'Permissions', value: mode, items: PERM_MODES.filter((m) => m.value !== 'auto' || !cur || cur.supportsAutoMode !== false).map((m) => ({ ...m })) },
      ];
  return { segments, sections };
}
