/**
 * What a wheel and two fingers do to a sheet: they move it, and with Ctrl or a
 * pinch they enlarge it at the pointer. Gives what ends it.
 */
export function wheeled(
  node: HTMLElement | null,
  zoomAt: (by: number, x: number, y: number) => void,
  pan: (dx: number, dy: number) => void,
) {
  if (!node) return;
  const wheel = (e: WheelEvent) => {
    e.preventDefault();
    const at = node.getBoundingClientRect();
    const line = e.deltaMode ? 16 : 1;
    const [dx, dy] = [e.deltaX * line, e.deltaY * line];
    if (e.ctrlKey || e.metaKey)
      zoomAt(
        Math.exp(-Math.max(-60, Math.min(60, dy)) / 90),
        e.clientX - at.x,
        e.clientY - at.y,
      );
    else if (e.shiftKey && !dx) pan(dy, 0);
    else pan(dx, dy);
  };
  // WebKit has its own events for two fingers on a trackpad.
  let last = 1;
  const pinch = (e: Event) => {
    e.preventDefault();
    const { scale, clientX, clientY } = e as Event & {
      scale: number;
      clientX: number;
      clientY: number;
    };
    const at = node.getBoundingClientRect();
    if (e.type === "gesturechange")
      zoomAt(scale / last, clientX - at.x, clientY - at.y);
    last = e.type === "gesturestart" ? 1 : scale;
  };
  const own = ["gesturestart", "gesturechange"];
  node.addEventListener("wheel", wheel, { passive: false });
  for (const name of own) node.addEventListener(name, pinch);
  return () => {
    node.removeEventListener("wheel", wheel);
    for (const name of own) node.removeEventListener(name, pinch);
  };
}
