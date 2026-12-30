import { Symbol } from "../lib/Symbol";

/**
 * A name with a line above it. Whoever hears the page or takes a copy of the
 * text gets the sign instead of the line.
 */
export const Inverse = ({ name }: { name: string }) => (
  <>
    <span className="unseen">¬</span>
    <span className="not">
      <Symbol name={name} />
    </span>
  </>
);
