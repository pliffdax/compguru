import { useEffect, useRef } from "react";

/**
 * What a value is now. An answer of the core comes later than the page that
 * asked for it, and must not bring back what was there at that time.
 */
export function useNow<T>(value: T) {
  const now = useRef(value);
  useEffect(() => {
    now.current = value;
  });
  return now;
}
