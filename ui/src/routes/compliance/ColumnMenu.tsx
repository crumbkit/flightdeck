// A column header's options (artboard 68): a button that opens a menu to
// take the column off the page or open the repository's page. The menu takes
// the focus when it opens, moves between its items with the arrow keys, and
// closes on Escape, which gives the focus back to the button, or on a click
// outside it.
//
// The menu is drawn with fixed positioning, placed from its header cell's
// box, so the matrix's scroller neither clips it nor scrolls to show it: the
// scroller keeps scrolling sideways inside its card while the menu is open
// (artboard 73). The menu follows the header when the matrix or the page
// scrolls or the window resizes, stays inside the window's sides, and opens
// above the header when the window has no room for it below.
import { type KeyboardEvent, useEffect, useLayoutEffect, useRef, useState } from "react";

/** The menu's width, which site.css's .cs-menu also sets. */
const MENU_WIDTH = 260;
/** How far below the top of its header cell the menu starts. */
const MENU_DROP = 28;
/** The gap between the menu and its header cell when the menu opens above it. */
const MENU_RISE = 6;
/** The least space kept between the menu and the window's edges. */
const MENU_MARGIN = 8;

/**
 * Where a menu `height` tall goes for a header cell drawn at `cell`, in a
 * window `width` by `tall`: below the cell, or above it when only that fits.
 */
function menuPlace(
  cell: DOMRect,
  height: number,
  width: number,
  tall: number,
): { top: number; left: number } {
  const right = Math.min(cell.right, width - MENU_MARGIN);
  const left = Math.max(MENU_MARGIN, right - MENU_WIDTH);
  const below = cell.top + MENU_DROP;
  const above = cell.top - MENU_RISE - height;
  const fitsBelow = below + height <= tall - MENU_MARGIN;
  return { top: !fitsBelow && above >= MENU_MARGIN ? above : below, left };
}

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
  const [place, setPlace] = useState<{ top: number; left: number } | null>(null);
  // The menu is placed before it is painted, and again whenever its header moves.
  useLayoutEffect(() => {
    if (!open) return;
    const follow = () => {
      const cell = box.current?.parentElement;
      if (cell == null) return;
      const height = menu.current?.offsetHeight ?? 0;
      setPlace(
        menuPlace(cell.getBoundingClientRect(), height, window.innerWidth, window.innerHeight),
      );
    };
    follow();
    window.addEventListener("scroll", follow, true);
    window.addEventListener("resize", follow);
    return () => {
      window.removeEventListener("scroll", follow, true);
      window.removeEventListener("resize", follow);
    };
  }, [open]);
  // The menu takes the focus once, when it opens, without scrolling the matrix.
  useEffect(() => {
    if (open)
      menu.current?.querySelector<HTMLElement>("[role=menuitem]")?.focus({ preventScroll: true });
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
          style={place ?? undefined}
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
