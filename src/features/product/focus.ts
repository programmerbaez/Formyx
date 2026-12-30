import { useEffect, useRef, type RefObject } from 'react';

const FOCUSABLE_SELECTOR = [
  'a[href]',
  'area[href]',
  'button:not([disabled])',
  'input:not([disabled]):not([type="hidden"])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  'summary',
  '[contenteditable="true"]',
  '[tabindex]:not([tabindex="-1"])',
].join(',');

export function focusableElements(root: HTMLElement): HTMLElement[] {
  return Array.from(root.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter(
    (element) =>
      !element.hasAttribute('hidden') &&
      element.getAttribute('aria-hidden') !== 'true' &&
      (element.offsetParent !== null || element === document.activeElement),
  );
}

export function nextFocusIndex(currentIndex: number, length: number, shiftKey: boolean): number {
  if (length <= 0) return -1;
  if (shiftKey) return currentIndex <= 0 ? length - 1 : currentIndex - 1;
  return currentIndex < 0 || currentIndex >= length - 1 ? 0 : currentIndex + 1;
}

export function trapTabKey(root: HTMLElement, event: KeyboardEvent) {
  const items = focusableElements(root);
  if (!items.length) {
    event.preventDefault();
    root.focus();
    return;
  }
  const currentIndex = items.indexOf(document.activeElement as HTMLElement);
  const edge = currentIndex === -1 || (event.shiftKey ? currentIndex === 0 : currentIndex === items.length - 1);
  if (!edge) return;
  event.preventDefault();
  items[nextFocusIndex(currentIndex, items.length, event.shiftKey)]?.focus();
}

export function useDialogFocus<T extends HTMLElement>(
  active: boolean,
  containerRef: RefObject<T>,
  onClose: () => void,
  initialFocusSelector?: string,
) {
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;

  useEffect(() => {
    if (!active) return;
    const container = containerRef.current;
    if (!container) return;
    const previous = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const target =
      container.querySelector<HTMLElement>('[data-autofocus]') ??
      (initialFocusSelector ? container.querySelector<HTMLElement>(initialFocusSelector) : null) ??
      focusableElements(container)[0] ??
      container;
    target.focus();

    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        onCloseRef.current();
        return;
      }
      if (event.key === 'Tab') trapTabKey(container, event);
    };
    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('keydown', onKeyDown);
      if (previous?.isConnected) previous.focus();
    };
  }, [active, containerRef, initialFocusSelector]);
}
