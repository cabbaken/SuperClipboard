import { describe, expect, it } from 'vitest';
import { recordShortcut, shortcutLabel } from '../src/domain/shortcut';
const key = (values: Partial<KeyboardEvent> = {}) => ({ code: 'KeyJ', key: 'j', ctrlKey: true, altKey: false, shiftKey: false, metaKey: false, repeat: false, isComposing: false, getModifierState: () => false, ...values });

describe('recorded global shortcuts', () => {
  it('uses the physical key when keyboard layout or Shift changes the character', () => {
    expect(recordShortcut(key({ key: 'Ж', altKey: true, shiftKey: true })).shortcut).toBe('Control+Alt+Shift+KeyJ');
    expect(recordShortcut(key({ key: '+', code: 'Equal', shiftKey: true })).shortcut).toBe('Control+Shift+Equal');
  });
  it('records digits, function keys, numpad keys, and Windows/Command modifiers', () => {
    expect(recordShortcut(key({ code: 'Digit1', key: '1', ctrlKey: false, metaKey: true })).shortcut).toBe('Super+Digit1');
    expect(recordShortcut(key({ code: 'F24', key: 'F24', altKey: true })).shortcut).toBe('Control+Alt+F24');
    expect(recordShortcut(key({ code: 'NumpadAdd', key: '+' })).shortcut).toBe('Control+NumpadAdd');
  });
  it('waits for a non-modifier key and ignores repeat and IME events', () => {
    expect(recordShortcut(key({ key: 'Control', code: 'ControlLeft' }))).toEqual({});
    expect(recordShortcut(key({ repeat: true }))).toEqual({});
    expect(recordShortcut(key({ isComposing: true }))).toEqual({});
  });
  it('rejects ordinary typing, unsupported keys, and AltGr combinations', () => {
    expect(recordShortcut(key({ ctrlKey: false })).error).toContain('Include');
    expect(recordShortcut(key({ ctrlKey: false, shiftKey: true })).error).toContain('Include');
    expect(recordShortcut(key({ code: 'IntlBackslash' })).error).toContain('Choose');
    expect(recordShortcut(key({ code: 'F25' })).error).toContain('Choose');
    expect(recordShortcut(key({ getModifierState: name => name === 'AltGraph' })).error).toContain('AltGr');
  });
  it('shows platform-specific modifier labels and readable physical key names', () => {
    expect(shortcutLabel('CommandOrControl+Shift+Space')).toBe('Ctrl + Shift + Space');
    expect(shortcutLabel('CommandOrControl+Shift+Space', true)).toBe('Cmd + Shift + Space');
    expect(shortcutLabel('Super+Alt+Digit1')).toBe('Win + Alt + 1');
    expect(shortcutLabel('Super+Alt+KeyJ', true)).toBe('Cmd + Option + J');
    expect(shortcutLabel('Control+Equal')).toBe('Ctrl + =');
  });
});
