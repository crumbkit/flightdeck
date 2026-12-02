// A column header's options (artboard 68): a button that opens a menu to
// take the column off the page or open the repository's page. The menu takes
// the focus when it opens, moves between its items with the arrow keys, and
// closes on Escape, which gives the focus back to the button, or on a click
// outside it.
import { type KeyboardEvent, useEffect, useRef } from "react";

/** The options of the column of `name`, open when `open` is true. */
export function ColumnMenu({
  name,
  href,
  open,
  setOpen,
  onRemove,
}: {
  readonly name: string;
  readonly href: string;
  readonly open: boolean;
  readonly setOpen: (open: boolean) => void;
  readonly onRemove: () => void;
}) {
  const box = useRef<HTMLSpanElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLSpanElement>(null);
  // The menu takes the focus once, when it opens.
  useEffect(() => {
    if (open) menu.current?.querySelector<HTMLElement>("[role=menuitem]")?.focus();
  }, [open]);
  useEffect(() => {
    if (!open) return;
    const outside = (event: MouseEvent) => {
      const target = event.target;
      if (box.current !== null && target instanceof Node && !box.current.contains(target)) {
        setOpen(false);
      }
    };
    window.addEventListener("mousedown", outside);
    return () => window.removeEventListener("mousedown", outside);
  }, [open, setOpen]);
  const onKeyDown = (event: KeyboardEvent<HTMLSpanElement>) => {
    const items = [...(menu.current?.querySelectorAll<HTMLElement>("[role=menuitem]") ?? [])];
    const active = window.document.activeElement;
    const at = active instanceof HTMLElement ? items.indexOf(active) : -1;
    if (event.key === "Escape") {
      event.preventDefault();
      setOpen(false);
      trigger.current?.focus();
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      items[(at + step + items.length) % items.length]?.focus();
    } else if (event.key === "Tab") {
      setOpen(false);
    }
  };
  return (
    <span ref={box}>
      <button
        ref={trigger}
        type="button"
        className="cs-x"
        aria-label={`Options for ${name}`}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        ×
      </button>
      {open ? (
        <span
          ref={menu}
          className="cs-menu"
          role="menu"
          aria-label={`Options for ${name}`}
          tabIndex={-1}
          onKeyDown={onKeyDown}
        >
          <span className="cs-cap cs-mono">{name}</span>
          <button
            type="button"
            role="menuitem"
            tabIndex={-1}
            onClick={() => {
              setOpen(false);
              onRemove();
            }}
          >
            Remove from this page
          </button>
          <a role="menuitem" tabIndex={-1} href={href}>
            Open its page
          </a>
        </span>
      ) : null}
    </span>
  );
}
