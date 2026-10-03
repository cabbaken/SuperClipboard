type KeyPress = Pick<KeyboardEvent, 'code' | 'key' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey' | 'repeat' | 'isComposing' | 'getModifierState'>;
const namedKeys = new Set(['Space', 'Enter', 'Backspace', 'Delete', 'Insert', 'Home', 'End', 'PageUp', 'PageDown', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Backquote', 'Backslash', 'BracketLeft', 'BracketRight', 'Comma', 'Equal', 'Minus', 'Period', 'Quote', 'Semicolon', 'Slash', 'Pause', 'PrintScreen', 'ScrollLock', 'CapsLock', 'NumLock', 'NumpadAdd', 'NumpadDecimal', 'NumpadDivide', 'NumpadEnter', 'NumpadEqual', 'NumpadMultiply', 'NumpadSubtract']);
export function recordShortcut(event: KeyPress): { shortcut?: string; error?: string } {
  if (event.repeat || event.isComposing || ['Control', 'Alt', 'Shift', 'Meta'].includes(event.key)) return {};
  if (event.getModifierState('AltGraph')) return { error: 'Use a shortcut without AltGr.' };
  if (!event.ctrlKey && !event.altKey && !event.metaKey) return { error: 'Include Ctrl, Alt, or the Windows/Command key.' };
  const code = event.code;
  if (!/^Key[A-Z]$|^Digit[0-9]$|^Numpad[0-9]$|^F([1-9]|1[0-9]|2[0-4])$/.test(code) && !namedKeys.has(code)) return { error: 'Choose a letter, number, function key, or navigation key.' };
  return { shortcut: [event.ctrlKey && 'Control', event.altKey && 'Alt', event.shiftKey && 'Shift', event.metaKey && 'Super', code].filter(Boolean).join('+') };
}
export function shortcutLabel(shortcut: string, mac = false): string {
  const labels: Record<string, string> = { commandorcontrol: mac ? 'Cmd' : 'Ctrl', commandorctrl: mac ? 'Cmd' : 'Ctrl', cmdorcontrol: mac ? 'Cmd' : 'Ctrl', cmdorctrl: mac ? 'Cmd' : 'Ctrl', control: 'Ctrl', ctrl: 'Ctrl', alt: mac ? 'Option' : 'Alt', option: mac ? 'Option' : 'Alt', shift: 'Shift', super: mac ? 'Cmd' : 'Win', command: mac ? 'Cmd' : 'Win', cmd: mac ? 'Cmd' : 'Win', arrowup: 'Up', arrowdown: 'Down', arrowleft: 'Left', arrowright: 'Right', pageup: 'Page Up', pagedown: 'Page Down', backquote: '`', backslash: '\\', bracketleft: '[', bracketright: ']', comma: ',', equal: '=', minus: '-', period: '.', quote: "'", semicolon: ';', slash: '/' };
  return shortcut.split('+').map(token => { const key = token.trim(); return labels[key.toLowerCase()] ?? (/^Key[A-Z]$|^Digit[0-9]$/.test(key) ? key.replace(/^(Key|Digit)/, '') : key); }).join(' + ');
}
